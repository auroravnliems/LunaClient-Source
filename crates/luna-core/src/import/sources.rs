//! Tìm instance của từng launcher/client khác. Chỉ đọc các đường dẫn cố định đã biết (cộng thêm `gameDir`
//! ghi trong file cấu hình của chúng) — không quét rộng ổ đĩa. Mỗi hàm trả về danh sách [`Source`].
//!
//! Mức độ chắc chắn về cấu trúc thư mục (ghi rõ để người sau biết chỗ nào cần thử trên máy thật):
//! - Đã đối chiếu với dữ liệu thật trên máy phát triển: `.minecraft` + `launcher_profiles.json`, ATLauncher
//!   (`instance.json`), CurseForge (`minecraftinstance.json`), thư mục mod của Lunar Client (`profiles/<bản>/mods/fabric-<bản>`).
//! - Theo tài liệu / trí nhớ, CHƯA thử trên máy thật: Prism/PolyMC/MultiMC (`mmc-pack.json`), Modrinth App, GDLauncher
//!   (Next và Carbon — Carbon đoán nhiều nhất), Feather, LabyMod, Technic, Badlion/Dawn/Fast/Salwyrr (chỉ dò thư mục `mods`).

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{
    Env,
    infer::{self, VersionHint, read_json},
};
use crate::instances::Loader;

/// Phạm vi cài đặt được chép.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    /// Thư mục game riêng của instance: options, servers.dat, config/, resourcepacks/, shaderpacks/ (+ saves/).
    Full,
    /// Client chỉ cho mod, dùng chung `.minecraft`: options, servers.dat, resourcepacks/, shaderpacks/ (không config/, không saves/).
    Basic,
}

#[derive(Debug, Clone)]
pub(super) struct Candidate {
    pub name: String,
    pub mods_dirs: Vec<PathBuf>,
    pub game_dir: Option<PathBuf>,
    pub scope: Scope,
    /// Bản Minecraft đã biết từ metadata của launcher nguồn.
    pub mc: Option<String>,
    /// `None` = chưa biết, `Some(Vanilla)` = chắc chắn không có loader.
    pub loader: Option<Loader>,
    pub note: Option<String>,
    /// Không nhận ra loader của mod thì bỏ hẳn thay vì hiện mục bị khoá (dùng cho nguồn dò thư mục mơ hồ).
    pub quiet: bool,
}

impl Candidate {
    fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            mods_dirs: Vec::new(),
            game_dir: None,
            scope: Scope::Full,
            mc: None,
            loader: None,
            note: None,
            quiet: false,
        }
    }

    fn hint(mut self, h: VersionHint) -> Self {
        self.mc = h.mc;
        self.loader = h.loader;
        self
    }

    /// Khoá nhận diện: thư mục mod (hoặc thư mục game) — hai nguồn trỏ cùng chỗ thì chỉ giữ một.
    pub(super) fn key(&self) -> Option<PathBuf> {
        self.mods_dirs
            .first()
            .or(self.game_dir.as_ref())
            .map(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()))
    }
}

pub(super) struct Source {
    pub id: &'static str,
    pub name: String,
    pub candidates: Vec<Candidate>,
}

// ------------------------------------------------------------------ tiện ích

fn subdirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> =
        std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort();
    v
}

fn folder_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn str_at(v: &Value, pointer: &str) -> Option<String> {
    v.pointer(pointer).and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}

/// Dòng `key=value` đầu tiên của file kiểu INI.
fn ini_get(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').to_owned()).filter(|v| !v.is_empty())
    })
}

fn has_jars(dir: &Path) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
        let n = e.file_name().to_string_lossy().to_ascii_lowercase();
        n.ends_with(".jar") || n.ends_with(".jar.disabled")
    })
}

fn loader_hint(mc: Option<String>, loader_text: Option<&str>) -> VersionHint {
    VersionHint { mc, loader: Some(loader_text.and_then(infer::loader_in).unwrap_or(Loader::Vanilla)) }
}

fn candidate_in(dir: &Path, name: String, hint: VersionHint) -> Candidate {
    let mut c = Candidate::new(name).hint(hint);
    c.mods_dirs = vec![dir.join("mods")];
    c.game_dir = Some(dir.to_path_buf());
    c
}

// ------------------------------------------------------------------ .minecraft và họ hàng

struct Profile {
    name: String,
    game_dir: Option<PathBuf>,
    version_id: Option<String>,
    last_used: String,
}

/// Chỉ đọc 4 trường cần thiết của hồ sơ; không đụng tới phần tài khoản (có trong file của vài launcher cũ).
fn read_profiles(root: &Path) -> Vec<Profile> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        if !name.ends_with("profiles.json") || name.contains("account") {
            continue;
        }
        let Some(v) = read_json(&e.path()) else { continue };
        let Some(map) = v.get("profiles").and_then(|p| p.as_object()) else { continue };
        for p in map.values() {
            out.push(Profile {
                name: str_at(p, "/name").unwrap_or_default(),
                game_dir: str_at(p, "/gameDir").map(|d| root.join(d)),
                version_id: str_at(p, "/lastVersionId"),
                last_used: str_at(p, "/lastUsed").unwrap_or_default(),
            });
        }
    }
    out
}

fn looks_like_game_root(root: &Path) -> bool {
    root.is_dir()
        && (["mods", "versions", "saves", "resourcepacks"].iter().any(|d| root.join(d).is_dir())
            || root.join("options.txt").is_file()
            || !read_profiles(root).is_empty())
}

/// Quét một thư mục kiểu `.minecraft`: mỗi `gameDir` khác nhau trong hồ sơ là một instance, thư mục gốc là một instance.
fn scan_game_root(root: &Path, default_name: &str) -> Vec<Candidate> {
    let mut groups: Vec<(PathBuf, Vec<Profile>)> = vec![(root.to_path_buf(), Vec::new())];
    for p in read_profiles(root) {
        let dir = p.game_dir.clone().unwrap_or_else(|| root.to_path_buf());
        match groups.iter_mut().find(|(d, _)| *d == dir) {
            Some((_, v)) => v.push(p),
            None => groups.push((dir, vec![p])),
        }
    }
    let mut out = Vec::new();
    for (dir, mut profs) in groups {
        if !dir.is_dir() {
            continue;
        }
        // Hồ sơ dùng gần nhất trước; ưu tiên hồ sơ có loader, không thì hồ sơ có bản Minecraft.
        profs.sort_by(|a, b| b.last_used.cmp(&a.last_used));
        let mut best: Option<VersionHint> = None;
        let mut fallback: Option<VersionHint> = None;
        for id in profs.iter().filter_map(|p| p.version_id.as_deref()).filter(|id| !id.starts_with("latest-")) {
            let h = infer::from_version_id(root, id);
            if h.loader.is_some() {
                best = Some(h);
                break;
            }
            if fallback.is_none() && h.mc.is_some() {
                fallback = Some(VersionHint { mc: h.mc, loader: Some(Loader::Vanilla) });
            }
        }
        let name = if dir == root {
            default_name.to_owned()
        } else {
            profs.iter().map(|p| p.name.clone()).find(|n| !n.is_empty()).unwrap_or_else(|| folder_name(&dir))
        };
        let mut c = candidate_in(&dir, name, best.or(fallback).unwrap_or_default());
        if dir != root {
            c.note = Some("Hồ sơ có thư mục game riêng".into());
        }
        out.push(c);
    }
    out
}

/// Tên launcher theo file đặc trưng nằm ngay trong `.minecraft`; không chắc thì "Minecraft (.minecraft)".
fn dot_minecraft_label(root: &Path) -> String {
    let mut names = Vec::new();
    let has = |f: &str| root.join(f).is_file();
    if has("TlauncherProfiles.json") || has("tlauncher_profiles.json") {
        names.push("TLauncher");
    }
    if has("legacy_launcher_profiles.json") || has("legacylauncher_profiles.json") {
        names.push("Legacy Launcher");
    }
    if has("sklauncher_profiles.json") || root.join("sklauncher").is_dir() {
        names.push("SKLauncher");
    }
    if names.is_empty() { "Minecraft (.minecraft)".into() } else { format!("{} (.minecraft)", names.join(" / ")) }
}

pub(super) fn minecraft_family(env: &Env) -> Vec<Source> {
    // (thư mục, id nguồn, tên nguồn, tên instance mặc định)
    let mut roots: Vec<(PathBuf, &'static str, String, &str)> = Vec::new();
    for base in [env.roaming.join(".minecraft"), env.home.join(".minecraft")] {
        if base.is_dir() {
            let label = dot_minecraft_label(&base);
            roots.push((base, "minecraft", label, "Minecraft"));
        }
    }
    let tl = env.roaming.join(".tlauncher");
    roots.push((
        tl.join("legacy").join("Minecraft").join("game"),
        "legacylauncher",
        "Legacy Launcher".into(),
        "Legacy Launcher",
    ));
    roots.push((tl, "tlauncher", "TLauncher".into(), "TLauncher"));
    for d in [".legacylauncher", "legacy_launcher"] {
        roots.push((env.roaming.join(d), "legacylauncher", "Legacy Launcher".into(), "Legacy Launcher"));
    }
    for d in [".sklauncher", "sklauncher"] {
        roots.push((env.roaming.join(d), "sklauncher", "SKLauncher".into(), "SKLauncher"));
    }
    roots
        .into_iter()
        .filter(|(root, ..)| looks_like_game_root(root))
        .map(|(root, id, name, default_name)| Source { id, name, candidates: scan_game_root(&root, default_name) })
        .collect()
}

// ------------------------------------------------------------------ Prism / PolyMC / MultiMC

fn mmc_candidate(dir: &Path) -> Option<Candidate> {
    let game = [".minecraft", "minecraft"].iter().map(|d| dir.join(d)).find(|d| d.is_dir())?;
    let cfg = std::fs::read_to_string(dir.join("instance.cfg")).unwrap_or_default();
    let name = ini_get(&cfg, "name").unwrap_or_else(|| folder_name(dir));
    let mut hint = VersionHint::default();
    if let Some(v) = read_json(&dir.join("mmc-pack.json")) {
        let mut mc = None;
        let mut loader = None;
        for c in v.get("components").and_then(|c| c.as_array()).into_iter().flatten() {
            let version = str_at(c, "/version");
            match c.get("uid").and_then(|u| u.as_str()).unwrap_or_default() {
                "net.minecraft" => mc = version,
                "net.fabricmc.fabric-loader" => loader = Some(Loader::Fabric),
                "org.quiltmc.quilt-loader" => loader = Some(Loader::Quilt),
                "net.minecraftforge" => loader = Some(Loader::Forge),
                "net.neoforged" => loader = Some(Loader::NeoForge),
                _ => {}
            }
        }
        if mc.is_some() {
            hint = VersionHint { mc, loader: Some(loader.unwrap_or(Loader::Vanilla)) };
        }
    }
    let mut c = Candidate::new(name).hint(hint);
    c.mods_dirs = vec![game.join("mods")];
    c.game_dir = Some(game);
    Some(c)
}

pub(super) fn mmc_family(env: &Env) -> Vec<Source> {
    let defs: [(&'static str, &str, PathBuf, &str); 4] = [
        ("prism", "Prism Launcher", env.roaming.join("PrismLauncher"), "prismlauncher.cfg"),
        (
            "prism",
            "Prism Launcher",
            env.home
                .join(".var")
                .join("app")
                .join("org.prismlauncher.PrismLauncher")
                .join("data")
                .join("PrismLauncher"),
            "prismlauncher.cfg",
        ),
        ("polymc", "PolyMC", env.roaming.join("PolyMC"), "polymc.cfg"),
        ("multimc", "MultiMC", env.roaming.join("MultiMC"), "multimc.cfg"),
    ];
    let mut out = Vec::new();
    for (id, name, root, cfg) in defs {
        if !root.is_dir() {
            continue;
        }
        // Người dùng có thể đổi thư mục instance trong cài đặt launcher.
        let instances = std::fs::read_to_string(root.join(cfg))
            .ok()
            .and_then(|t| ini_get(&t, "InstanceDir"))
            .map(|d| root.join(d))
            .unwrap_or_else(|| root.join("instances"));
        let candidates: Vec<Candidate> = subdirs(&instances)
            .into_iter()
            .filter(|d| !folder_name(d).starts_with(['_', '.']))
            .filter(|d| d.join("instance.cfg").is_file() || d.join("mmc-pack.json").is_file())
            .filter_map(|d| mmc_candidate(&d))
            .collect();
        out.push(Source { id, name: name.into(), candidates });
    }
    out
}

// ------------------------------------------------------------------ CurseForge, Modrinth, ATLauncher, GDLauncher, Technic

pub(super) fn curseforge(env: &Env) -> Vec<Source> {
    let dir = env.home.join("curseforge").join("minecraft").join("Instances");
    let candidates = subdirs(&dir)
        .into_iter()
        .filter_map(|d| {
            let v = read_json(&d.join("minecraftinstance.json"))?;
            let mc = str_at(&v, "/baseModLoader/minecraftVersion").or_else(|| str_at(&v, "/gameVersion"));
            let hint = loader_hint(mc, str_at(&v, "/baseModLoader/name").as_deref());
            Some(candidate_in(&d, str_at(&v, "/name").unwrap_or_else(|| folder_name(&d)), hint))
        })
        .collect();
    vec![Source { id: "curseforge", name: "CurseForge".into(), candidates }]
}

pub(super) fn modrinth(env: &Env) -> Vec<Source> {
    let mut candidates = Vec::new();
    for root in ["ModrinthApp", "com.modrinth.theseus"] {
        for d in subdirs(&env.roaming.join(root).join("profiles")) {
            // Metadata nằm trong sqlite (không đọc); `profile.json` chỉ có ở bản cũ.
            let meta = read_json(&d.join("profile.json"));
            let pick = |a: &str, b: &str| meta.as_ref().and_then(|m| str_at(m, a).or_else(|| str_at(m, b)));
            let mc = pick("/metadata/game_version", "/game_version");
            let hint = if mc.is_some() {
                loader_hint(mc, pick("/metadata/loader", "/loader").as_deref())
            } else {
                VersionHint::default()
            };
            let name = pick("/metadata/name", "/name").unwrap_or_else(|| folder_name(&d));
            candidates.push(candidate_in(&d, name, hint));
        }
    }
    vec![Source { id: "modrinth", name: "Modrinth App".into(), candidates }]
}

pub(super) fn atlauncher(env: &Env) -> Vec<Source> {
    let candidates = subdirs(&env.roaming.join("ATLauncher").join("instances"))
        .into_iter()
        .filter_map(|d| {
            let v = read_json(&d.join("instance.json"))?;
            let loader_type = str_at(&v, "/launcher/loaderVersion/type");
            let hint = loader_hint(str_at(&v, "/id"), loader_type.as_deref());
            Some(candidate_in(&d, str_at(&v, "/launcher/name").unwrap_or_else(|| folder_name(&d)), hint))
        })
        .collect();
    vec![Source { id: "atlauncher", name: "ATLauncher".into(), candidates }]
}

pub(super) fn gdlauncher(env: &Env) -> Vec<Source> {
    let mut candidates = Vec::new();
    // GDLauncher Next: instances/<tên>/config.json, thư mục game là chính thư mục instance.
    for d in subdirs(&env.roaming.join("gdlauncher_next").join("instances")) {
        let Some(v) = read_json(&d.join("config.json")) else { continue };
        let hint = loader_hint(str_at(&v, "/loader/mcVersion"), str_at(&v, "/loader/loaderType").as_deref());
        candidates.push(candidate_in(&d, folder_name(&d), hint));
    }
    // GDLauncher Carbon: cấu trúc đoán theo tài liệu, thư mục game có thể là `instance/`.
    for d in subdirs(&env.roaming.join("gdlauncher_carbon").join("data").join("instances")) {
        let meta = read_json(&d.join("instance.json")).or_else(|| read_json(&d.join("config.json")));
        let game = if d.join("instance").is_dir() { d.join("instance") } else { d.clone() };
        let mc = meta.as_ref().and_then(|m| str_at(m, "/game_configuration/version/release"));
        let loader = meta.as_ref().and_then(|m| str_at(m, "/game_configuration/version/modloaders/0/type_"));
        let hint = if mc.is_some() { loader_hint(mc, loader.as_deref()) } else { VersionHint::default() };
        let name = meta.as_ref().and_then(|m| str_at(m, "/name")).unwrap_or_else(|| folder_name(&d));
        candidates.push(candidate_in(&game, name, hint));
    }
    vec![Source { id: "gdlauncher", name: "GDLauncher".into(), candidates }]
}

pub(super) fn technic(env: &Env) -> Vec<Source> {
    let candidates = subdirs(&env.roaming.join(".technic").join("modpacks"))
        .into_iter()
        .map(|d| candidate_in(&d, folder_name(&d), VersionHint::default()))
        .collect();
    vec![Source { id: "technic", name: "Technic Launcher".into(), candidates }]
}

// ------------------------------------------------------------------ client chỉ cho mod (dùng chung .minecraft)

fn basic(mut c: Candidate, env: &Env) -> Candidate {
    c.scope = Scope::Basic;
    c.game_dir = env.dot_minecraft();
    c
}

/// Lunar Client: `~/.lunarclient/profiles/<nhóm>/mods/fabric-<bản>/*.jar` (cũng thử `profiles/lunar/<nhóm>/…`).
/// Cài đặt game của Lunar nằm ở `.minecraft` (options.txt).
pub(super) fn lunar(env: &Env) -> Vec<Source> {
    let profiles = env.home.join(".lunarclient").join("profiles");
    let mut mod_roots = Vec::new();
    for p1 in subdirs(&profiles) {
        mod_roots.push(p1.join("mods"));
        for p2 in subdirs(&p1) {
            if !matches!(folder_name(&p2).as_str(), "mods" | "logs" | "notes") {
                mod_roots.push(p2.join("mods"));
            }
        }
    }
    let mut candidates = Vec::new();
    for root in mod_roots {
        for d in subdirs(&root) {
            let Some(mc) =
                folder_name(&d).strip_prefix("fabric-").filter(|v| infer::is_mc_version(v)).map(str::to_owned)
            else {
                continue;
            };
            let mut c =
                Candidate::new(format!("Lunar {mc}")).hint(VersionHint { mc: Some(mc), loader: Some(Loader::Fabric) });
            c.mods_dirs = vec![d];
            c.note = Some("Gồm cả mod do gói mod của chính launcher nguồn tải về".into());
            candidates.push(basic(c, env));
        }
    }
    vec![Source { id: "lunar", name: "Lunar Client".into(), candidates }]
}

/// Feather Client: `.feather/user-mods/<thư mục theo phiên bản>/*.jar`.
pub(super) fn feather(env: &Env) -> Vec<Source> {
    let mut candidates = Vec::new();
    for base in [env.roaming.join(".feather"), env.home.join(".feather")] {
        let um = base.join("user-mods");
        for d in subdirs(&um) {
            let hint = infer::parse_version_id(&folder_name(&d));
            let mut c = Candidate::new(format!("Feather {}", folder_name(&d))).hint(hint);
            c.mods_dirs = vec![d];
            c.quiet = true;
            candidates.push(basic(c, env));
        }
        if has_jars(&um) {
            let mut c = Candidate::new("Feather");
            c.mods_dirs = vec![um];
            c.quiet = true;
            candidates.push(basic(c, env));
        }
    }
    vec![Source { id: "feather", name: "Feather Client".into(), candidates }]
}

/// LabyMod 4: `.minecraft/labymod-neo/fabric/<bản>/mods/` (mod Fabric bên thứ ba).
pub(super) fn labymod(env: &Env) -> Vec<Source> {
    let Some(mc_dir) = env.dot_minecraft() else { return Vec::new() };
    let mut candidates = Vec::new();
    for d in subdirs(&mc_dir.join("labymod-neo").join("fabric")) {
        let mods = d.join("mods");
        if !mods.is_dir() {
            continue;
        }
        let ver = folder_name(&d);
        let mc = infer::is_mc_version(&ver).then(|| ver.clone());
        let mut c = Candidate::new(format!("LabyMod {ver}")).hint(VersionHint { mc, loader: Some(Loader::Fabric) });
        c.mods_dirs = vec![mods];
        candidates.push(basic(c, env));
    }
    vec![Source { id: "labymod", name: "LabyMod".into(), candidates }]
}

/// Thư mục `mods` (có jar) trong `root`, sâu tối đa 3 cấp, bỏ qua thư mục bộ nhớ đệm. Cấu trúc các client này chưa chắc.
fn find_mods_dirs(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0u8)];
    while let Some((d, depth)) = stack.pop() {
        if depth > 0 && folder_name(&d).eq_ignore_ascii_case("mods") {
            if has_jars(&d) {
                out.push(d);
            }
            continue;
        }
        if depth >= 3 {
            continue;
        }
        for s in subdirs(&d) {
            let n = folder_name(&s).to_ascii_lowercase();
            if !matches!(
                n.as_str(),
                "cache"
                    | "code cache"
                    | "gpucache"
                    | "logs"
                    | "crash-reports"
                    | "assets"
                    | "libraries"
                    | "runtime"
                    | "jre"
            ) {
                stack.push((s, depth + 1));
            }
        }
    }
    out.sort();
    out
}

/// Badlion, Dawn, Fast Client, Salwyrr…: chưa rõ cấu trúc, chỉ liệt kê nếu có thư mục `mods` chứa jar.
pub(super) fn generic_clients(env: &Env) -> Vec<Source> {
    let defs: [(&'static str, &str, Vec<PathBuf>); 4] = [
        (
            "badlion",
            "Badlion Client",
            vec![env.roaming.join("Badlion Client"), env.roaming.join(".badlion"), env.home.join(".badlion")],
        ),
        ("dawn", "Dawn Client", vec![env.roaming.join(".dawn"), env.home.join(".dawn")]),
        ("fastclient", "Fast Client", vec![env.roaming.join(".fastclient"), env.roaming.join("FastClient")]),
        ("salwyrr", "Salwyrr Client", vec![env.roaming.join(".salwyrr"), env.home.join(".salwyrr")]),
    ];
    let mut out = Vec::new();
    for (id, name, roots) in defs {
        let mut candidates = Vec::new();
        for root in roots.iter().filter(|r| r.is_dir()) {
            for mods in find_mods_dirs(root) {
                let parent = mods.parent().map(folder_name).unwrap_or_default();
                let hint = infer::parse_version_id(&parent);
                let label =
                    if mods.parent() == Some(root.as_path()) { name.to_owned() } else { format!("{name} {parent}") };
                let mut c = Candidate::new(label).hint(hint);
                c.mods_dirs = vec![mods];
                c.quiet = true;
                candidates.push(basic(c, env));
            }
        }
        out.push(Source { id, name: name.into(), candidates });
    }
    out
}
