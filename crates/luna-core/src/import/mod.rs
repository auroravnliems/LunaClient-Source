//! Mang mod + cài đặt từ launcher/client khác sang LunaClient.
//!
//! Luồng dùng:
//! 1. [`detect`] liệt kê các launcher/client có trên máy và instance + mod của chúng (chỉ đọc, không đổi gì).
//! 2. Người chơi chọn instance nào cần mang sang; [`run`] tạo instance LunaClient mới cho từng mục rồi chép
//!    mod (`mods/*.jar`, kể cả `.jar.disabled`), `config/`, `options.txt`, `resourcepacks/`, `shaderpacks/`, `servers.dat`
//!    và tuỳ chọn `saves/`.
//!
//! Bảo mật: file tài khoản/token của launcher nguồn không bao giờ được chép (xem `copy::is_sensitive`). Mod gian lận
//! (`anticheat`), mod sai loader và mod trùng bị bỏ lại kèm lý do. Mod vẫn được quét mã độc như mọi mod khác ở bước
//! chuẩn bị trước khi chơi nên import không quét lại.
//!
//! `servers.dat` của người chơi được chép nguyên; server cài sẵn của launcher do `servers::sync_servers_dat` ghim lên đầu
//! mỗi lần chơi và giữ nguyên các server người chơi tự thêm (đã đối chiếu mã).

mod copy;
mod infer;
mod sources;

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::{
    Error, Result,
    instances::{self, Instance, Loader},
    paths::Paths,
};
use sources::{Candidate, Scope, Source};

/// Các đường dẫn gốc dùng để tìm launcher khác. Tách ra để test được bằng thư mục giả.
#[derive(Debug, Clone)]
pub struct Env {
    pub home: PathBuf,
    /// `%APPDATA%` (Windows) hoặc `~/.local/share` (Linux).
    pub roaming: PathBuf,
    pub local: PathBuf,
    /// Thư mục dữ liệu của chính launcher này (LunaClient/TachyonClient) — không bao giờ coi là nguồn.
    pub own_roots: Vec<PathBuf>,
}

impl Env {
    pub fn system() -> Self {
        let dirs = directories::BaseDirs::new();
        let home = dirs.as_ref().map(|d| d.home_dir().to_path_buf()).unwrap_or_default();
        let roaming = dirs.as_ref().map(|d| d.data_dir().to_path_buf()).unwrap_or_else(|| home.clone());
        let local = dirs.as_ref().map(|d| d.data_local_dir().to_path_buf()).unwrap_or_else(|| roaming.clone());
        let own_roots = vec![Paths::default_root(), roaming.join("LunaClient"), roaming.join("TachyonClient")];
        Self { home, roaming, local, own_roots }
    }

    fn with_own(mut self, root: &Path) -> Self {
        self.own_roots.push(root.to_path_buf());
        self
    }

    /// `.minecraft` của launcher chính thức (nơi các client như Lunar, Feather để options.txt).
    fn dot_minecraft(&self) -> Option<PathBuf> {
        [self.roaming.join(".minecraft"), self.home.join(".minecraft")].into_iter().find(|p| p.is_dir())
    }

    fn is_own(&self, p: &Path) -> bool {
        let p = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        self.own_roots.iter().any(|r| {
            let r = std::fs::canonicalize(r).unwrap_or_else(|_| r.clone());
            p.starts_with(r)
        })
    }
}

// ------------------------------------------------------------------ kiểu dữ liệu gửi lên giao diện

/// Bản Minecraft của instance được biết từ đâu.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum VersionOrigin {
    /// Launcher nguồn ghi rõ.
    Metadata,
    /// Suy ra từ điều kiện phiên bản trong các mod.
    Mods,
    /// Chưa rõ — người chơi chọn.
    Unknown,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SettingsInfo {
    pub options: bool,
    pub servers: bool,
    /// `config/` có file.
    pub config: bool,
    pub resource_packs: u32,
    pub shader_packs: u32,
}

impl SettingsInfo {
    pub fn any(&self) -> bool {
        self.options || self.servers || self.config || self.resource_packs > 0 || self.shader_packs > 0
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedInstance {
    /// Định danh ổn định (nguồn + băm đường dẫn) để `run` tìm lại; giao diện không cần biết đường dẫn.
    pub id: String,
    pub name: String,
    pub game_version: Option<String>,
    pub version_origin: VersionOrigin,
    pub loader: Loader,
    pub mod_count: u32,
    pub disabled_mod_count: u32,
    pub settings: SettingsInfo,
    pub save_count: u32,
    /// Dung lượng mod + cài đặt (không tính thế giới).
    pub size: u64,
    pub saves_size: u64,
    pub note: Option<String>,
    /// Có lý do thì không mang sang được (vd. không nhận ra loader).
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedSource {
    pub id: String,
    pub name: String,
    pub instances: Vec<DetectedInstance>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportItem {
    pub id: String,
    /// Ghi đè tên instance mới.
    #[serde(default)]
    pub name: Option<String>,
    /// Bắt buộc khi nguồn chưa rõ bản Minecraft; có thì ghi đè bản đã suy ra.
    #[serde(default)]
    pub game_version: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRequest {
    pub items: Vec<ImportItem>,
    /// Chép cả `saves/` (nặng nên mặc định tắt).
    #[serde(default)]
    pub copy_saves: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Skipped {
    pub file: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportedInstance {
    pub name: String,
    pub source: String,
    /// `None` khi lỗi trước khi tạo được instance.
    pub instance: Option<Instance>,
    pub mods_copied: u32,
    /// Số file cài đặt đã chép (tính cả file trong config/, resourcepacks/, shaderpacks/).
    pub settings_copied: u32,
    pub worlds_copied: u32,
    pub skipped: Vec<Skipped>,
    /// Số mục bỏ qua nhưng không liệt kê hết (danh sách bị cắt cho gọn).
    pub skipped_more: u32,
    pub notes: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub instances: Vec<ImportedInstance>,
}

/// Tiến độ nhập gửi lên giao diện.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgress {
    /// Instance thứ mấy (từ 1) / tổng số.
    pub index: u32,
    pub total: u32,
    pub name: String,
    /// `instance`, `check` (kiểm tra mod), `mods`, `settings`, `saves`.
    pub stage: String,
    pub done: u64,
    pub of: u64,
}

pub type ProgressFn = Arc<dyn Fn(ImportProgress) + Send + Sync>;

pub fn no_progress() -> ProgressFn {
    Arc::new(|_| {})
}

pub(crate) struct Reporter {
    cb: ProgressFn,
    index: u32,
    total: u32,
    name: String,
}

impl Reporter {
    pub(crate) fn emit(&self, stage: &str, done: u64, of: u64) {
        (self.cb)(ImportProgress {
            index: self.index,
            total: self.total,
            name: self.name.clone(),
            stage: stage.into(),
            done,
            of,
        });
    }
}

// ------------------------------------------------------------------ phát hiện

#[derive(Debug, Clone)]
pub(crate) struct ModFile {
    pub path: PathBuf,
    pub name: String,
    pub enabled: bool,
    pub size: u64,
}

/// Kết quả phát hiện kèm đường dẫn (nội bộ — không gửi lên giao diện).
pub(crate) struct Found {
    source_name: String,
    inst: DetectedInstance,
    cand: Candidate,
    mods: Vec<ModFile>,
}

/// Mod trong các thư mục `mods` (jar và jar.disabled), bỏ mod của chính LunaClient, trùng tên giữ bản đầu.
fn list_mods(dirs: &[PathBuf]) -> Vec<ModFile> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for d in dirs {
        let mut files: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().collect();
        files.sort_by_key(|e| e.file_name());
        for e in files {
            let name = e.file_name().to_string_lossy().into_owned();
            let lower = name.to_ascii_lowercase();
            let enabled = lower.ends_with(".jar");
            if !(enabled || lower.ends_with(".jar.disabled")) || lower.starts_with("lunaclient") {
                continue;
            }
            let Ok(md) = e.metadata() else { continue };
            if !md.is_file() || !seen.insert(lower) {
                continue;
            }
            out.push(ModFile { path: e.path(), name, enabled, size: md.len() });
        }
    }
    out
}

/// Tổng dung lượng + số file (bỏ symlink và file nhạy cảm); dừng sau `cap` mục để thư mục khổng lồ không treo giao diện.
fn tree_size(root: &Path, cap: usize) -> (u64, usize) {
    let (mut bytes, mut files) = (0u64, 0usize);
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() && !copy::is_sensitive(&e.file_name().to_string_lossy()) {
                files += 1;
                bytes += e.metadata().map(|m| m.len()).unwrap_or(0);
                if files >= cap {
                    return (bytes, files);
                }
            }
        }
    }
    (bytes, files)
}

fn count_entries(dir: &Path) -> u32 {
    std::fs::read_dir(dir).into_iter().flatten().flatten().count() as u32
}

fn short_id(source: &str, key: &Path) -> String {
    let digest = Sha1::digest(key.to_string_lossy().to_ascii_lowercase().as_bytes());
    format!("{source}:{}", &hex::encode(digest)[..10])
}

/// Số jar tối đa đọc để suy ra loader/phiên bản (đủ để có đa số, không đọc cả modpack 500 mod).
const INFER_SAMPLE: usize = 80;

fn finish(source_id: &str, source_name: &str, c: Candidate) -> Option<Found> {
    let mods = list_mods(&c.mods_dirs);
    let mut settings = SettingsInfo::default();
    let mut size: u64 = mods.iter().map(|m| m.size).sum();
    let (mut save_count, mut saves_size) = (0, 0);
    if let Some(game) = &c.game_dir {
        let file = |n: &str| game.join(n);
        settings.options = copy::SETTING_FILES[..3].iter().any(|n| file(n).is_file());
        settings.servers = file("servers.dat").is_file();
        let dirs = if c.scope == Scope::Full { copy::FULL_DIRS } else { copy::BASIC_DIRS };
        for n in copy::SETTING_FILES {
            size += std::fs::metadata(file(n)).map(|m| if m.is_file() { m.len() } else { 0 }).unwrap_or(0);
        }
        for d in dirs {
            let (bytes, files) = tree_size(&file(d), 200_000);
            size += bytes;
            match *d {
                "config" => settings.config = files > 0,
                "resourcepacks" => settings.resource_packs = count_entries(&file(d)),
                _ => settings.shader_packs = count_entries(&file(d)),
            }
        }
        if c.scope == Scope::Full {
            let saves = file("saves");
            save_count =
                std::fs::read_dir(&saves).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).count() as u32;
            saves_size = if save_count > 0 { tree_size(&saves, 500_000).0 } else { 0 };
        }
    }
    if mods.is_empty() && !settings.any() && save_count == 0 {
        return None;
    }

    // Loader + bản Minecraft: metadata của launcher nguồn trước, thiếu thì suy từ mod.
    let needs_infer = !mods.is_empty() && (c.mc.is_none() || matches!(c.loader, None | Some(Loader::Vanilla)));
    let inferred = if needs_infer {
        let mut sample: Vec<&ModFile> = mods.iter().filter(|m| m.enabled).collect();
        sample.extend(mods.iter().filter(|m| !m.enabled));
        let infos: Vec<_> = sample.iter().take(INFER_SAMPLE).filter_map(|m| infer::inspect_jar(&m.path)).collect();
        infer::infer(&infos)
    } else {
        infer::Inferred::default()
    };
    let mut blocked = None;
    let loader = match c.loader {
        Some(l) if l != Loader::Vanilla => l,
        _ if mods.is_empty() => Loader::Vanilla,
        _ => inferred.loader.unwrap_or_else(|| {
            blocked = Some("Không nhận ra loader (Fabric/Forge/NeoForge/Quilt) của các mod này".to_owned());
            Loader::Vanilla
        }),
    };
    if c.quiet && blocked.is_some() {
        return None;
    }
    let (game_version, version_origin) = match (&c.mc, &inferred.mc) {
        (Some(v), _) => (Some(v.clone()), VersionOrigin::Metadata),
        (None, Some(v)) => (Some(v.clone()), VersionOrigin::Mods),
        _ => (None, VersionOrigin::Unknown),
    };
    let key = c.key().unwrap_or_else(|| PathBuf::from(&c.name));
    let inst = DetectedInstance {
        id: short_id(source_id, &key),
        name: c.name.clone(),
        game_version,
        version_origin,
        loader,
        mod_count: mods.iter().filter(|m| m.enabled).count() as u32,
        disabled_mod_count: mods.iter().filter(|m| !m.enabled).count() as u32,
        settings,
        save_count,
        size,
        saves_size,
        note: c.note.clone(),
        blocked,
    };
    Some(Found { source_name: source_name.to_owned(), inst, cand: c, mods })
}

/// Tìm mọi instance (chạy đồng bộ, gọi trong luồng riêng).
pub(crate) fn discover(env: &Env) -> Vec<Found> {
    let mut all: Vec<Source> = Vec::new();
    all.extend(sources::minecraft_family(env));
    all.extend(sources::mmc_family(env));
    all.extend(sources::curseforge(env));
    all.extend(sources::modrinth(env));
    all.extend(sources::atlauncher(env));
    all.extend(sources::gdlauncher(env));
    all.extend(sources::technic(env));
    all.extend(sources::lunar(env));
    all.extend(sources::feather(env));
    all.extend(sources::labymod(env));
    all.extend(sources::generic_clients(env));

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for src in all {
        for c in src.candidates {
            if c.game_dir.iter().chain(c.mods_dirs.iter()).any(|p| env.is_own(p)) {
                continue;
            }
            // Hai nguồn trỏ cùng một thư mục (vd. `.minecraft` dùng chung) chỉ tính một lần.
            if let Some(k) = c.key()
                && !seen.insert(k)
            {
                continue;
            }
            out.extend(finish(src.id, &src.name, c));
        }
    }
    out
}

fn group(found: Vec<Found>) -> Vec<DetectedSource> {
    let mut sources: Vec<DetectedSource> = Vec::new();
    for f in found {
        let id = f.inst.id.split(':').next().unwrap_or_default().to_owned();
        match sources.iter_mut().find(|s| s.id == id) {
            Some(s) => s.instances.push(f.inst),
            None => sources.push(DetectedSource { id, name: f.source_name, instances: vec![f.inst] }),
        }
    }
    sources
}

/// Liệt kê launcher/client khác trên máy và instance + mod của chúng. Chỉ đọc.
pub async fn detect(env: Env) -> Result<Vec<DetectedSource>> {
    tokio::task::spawn_blocking(move || group(discover(&env)))
        .await
        .map_err(|e| Error::msg(format!("Lỗi khi dò launcher khác: {e}")))
}

// ------------------------------------------------------------------ nhập

fn unique_name(existing: &[Instance], wanted: &str) -> String {
    let taken: HashSet<String> = existing.iter().map(|i| i.name.to_lowercase()).collect();
    let base = wanted.trim();
    if !taken.contains(&base.to_lowercase()) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base} ({n})"))
        .find(|c| !taken.contains(&c.to_lowercase()))
        .unwrap_or_else(|| base.to_owned())
}

fn valid_version(v: &str) -> bool {
    !v.is_empty() && v.len() <= 40 && v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

/// Số mục bỏ qua tối đa giữ lại trong báo cáo.
const SKIPPED_KEEP: usize = 100;

/// Tạo instance mới cho từng mục đã chọn rồi chép mod + cài đặt sang. Không đổi gì ở launcher nguồn.
pub async fn run(paths: &Paths, env: &Env, req: ImportRequest, progress: ProgressFn) -> Result<ImportReport> {
    let env = env.clone().with_own(&paths.root);
    let found: Vec<Found> = {
        let env = env.clone();
        tokio::task::spawn_blocking(move || discover(&env)).await.map_err(|e| Error::msg(e.to_string()))?
    };
    let total = req.items.len() as u32;
    let mut report = ImportReport::default();
    for (i, item) in req.items.iter().enumerate() {
        let name = item.name.clone().unwrap_or_default();
        let rep = Reporter { cb: progress.clone(), index: i as u32 + 1, total, name };
        report.instances.push(import_one(paths, &found, item, req.copy_saves, rep).await);
    }
    Ok(report)
}

async fn import_one(
    paths: &Paths,
    found: &[Found],
    item: &ImportItem,
    copy_saves: bool,
    mut rep: Reporter,
) -> ImportedInstance {
    let Some(f) = found.iter().find(|f| f.inst.id == item.id) else {
        return ImportedInstance {
            name: rep.name.clone(),
            error: Some("Không tìm thấy mục này nữa (đã bị xoá hoặc đổi chỗ?). Hãy dò lại.".into()),
            ..Default::default()
        };
    };
    let wanted = item.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&f.inst.name).to_owned();
    let mut out = ImportedInstance { name: wanted.clone(), source: f.source_name.clone(), ..Default::default() };
    rep.name = wanted.clone();

    if let Some(b) = &f.inst.blocked {
        out.error = Some(b.clone());
        return out;
    }
    let Some(mc) = item
        .game_version
        .clone()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .or_else(|| f.inst.game_version.clone())
    else {
        out.error = Some("Chưa chọn bản Minecraft cho mục này".into());
        return out;
    };
    if !valid_version(&mc) {
        out.error = Some(format!("Bản Minecraft không hợp lệ: {mc}"));
        return out;
    }

    rep.emit("instance", 0, 1);
    let existing = instances::list(paths).await;
    let name = unique_name(&existing, &wanted);
    out.name = name.clone();
    // Loader để trống phiên bản: launcher chọn bản mới nhất hợp với Minecraft ở lần chơi đầu.
    let mut inst = match instances::create(paths, &name, &mc, f.inst.loader, None).await {
        Ok(i) => i,
        Err(e) => {
            out.error = Some(e.to_string());
            return out;
        }
    };
    let game = paths.game_dir(&inst.id);
    let loader = f.inst.loader;

    // Lập kế hoạch (đọc đĩa nhiều → luồng riêng).
    let plan = {
        let mods = f.mods.clone();
        let cand = f.cand.clone();
        let (game, mc) = (game.clone(), mc.clone());
        let rep = Reporter { cb: rep.cb.clone(), index: rep.index, total: rep.total, name: rep.name.clone() };
        tokio::task::spawn_blocking(move || {
            let (mut jobs, mut skipped) = (Vec::new(), Vec::new());
            copy::plan_mods(&mods, &game.join("mods"), loader, &mc, &rep, &mut jobs, &mut skipped);
            if let Some(src) = &cand.game_dir {
                let dirs = if cand.scope == Scope::Full { copy::FULL_DIRS } else { copy::BASIC_DIRS };
                copy::plan_settings(src, &game, dirs, &mut jobs, &mut skipped);
                if copy_saves && cand.scope == Scope::Full && src.join("saves").is_dir() {
                    copy::plan_tree(
                        &src.join("saves"),
                        &game.join("saves"),
                        copy::Stage::Saves,
                        true,
                        &mut jobs,
                        &mut skipped,
                    );
                }
            }
            (jobs, skipped)
        })
        .await
    };
    let (jobs, mut skipped) = match plan {
        Ok(p) => p,
        Err(e) => {
            let _ = instances::delete(paths, &inst.id).await;
            out.error = Some(format!("Lỗi khi lập kế hoạch chép: {e}"));
            return out;
        }
    };
    let worlds: HashSet<&str> = jobs.iter().filter_map(|j| j.world.as_deref()).collect();
    let planned_worlds = worlds.len() as u32;

    let outcome = copy::execute(&jobs, &rep, &mut skipped).await;
    out.mods_copied = outcome.mods;
    out.settings_copied = outcome.settings;
    out.worlds_copied = planned_worlds.saturating_sub(outcome.failed_worlds.len() as u32);
    if !outcome.failed_worlds.is_empty() {
        out.notes.push(format!("{} thế giới chép chưa đủ file (xem danh sách bỏ qua)", outcome.failed_worlds.len()));
    }
    if loader != Loader::Vanilla {
        out.notes.push("Bản loader sẽ được chọn (mới nhất hợp với Minecraft) ở lần chơi đầu".into());
    }
    if f.inst.version_origin == VersionOrigin::Mods && item.game_version.is_none() {
        out.notes.push("Bản Minecraft được suy ra từ các mod — hãy kiểm tra nếu game báo lỗi mod".into());
    }
    if skipped.len() > SKIPPED_KEEP {
        out.skipped_more = (skipped.len() - SKIPPED_KEEP) as u32;
        skipped.truncate(SKIPPED_KEEP);
    }
    out.skipped = skipped;

    inst.presets_installed = true;
    if let Err(e) = instances::save(paths, &inst).await {
        out.error = Some(e.to_string());
    }
    out.instance = Some(inst);
    out
}

#[cfg(test)]
mod tests;
