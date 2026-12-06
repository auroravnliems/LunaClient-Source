//! Nội dung cài vào instance: mod, resource pack, shader — tìm/cài từ Modrinth và CurseForge.

pub mod curseforge;
pub mod fo;
pub mod modrinth;
pub mod mrpack;

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    Core, Error, Result,
    download::{self, Task},
    instances::{self, Instance},
    paths::write_atomic,
    scanner::{self, ScanReport, Verdict},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Modrinth,
    CurseForge,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum ContentKind {
    Mod,
    ResourcePack,
    Shader,
}

/// Horizon chạy mod riêng (`.hmod`, xem `horizon::mods`), không nạp mod Java: chặn tìm/cài mod từ Modrinth/CurseForge
/// cho instance Horizon. Resource pack và shader (định dạng `shaders/`) vẫn dùng được.
fn guard_horizon_content(inst: &Instance, kind: ContentKind) -> Result<()> {
    if inst.loader == crate::instances::Loader::Horizon && kind == ContentKind::Mod {
        return Err(Error::msg(
            "Horizon dùng mod riêng (.hmod, danh mục ở playhorizon.dev/mods), không chạy mod Java (.jar) của Fabric/Forge.",
        ));
    }
    Ok(())
}

impl ContentKind {
    pub fn folder(self) -> &'static str {
        match self {
            ContentKind::Mod => "mods",
            ContentKind::ResourcePack => "resourcepacks",
            ContentKind::Shader => "shaderpacks",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    pub source: Source,
    pub kind: ContentKind,
    #[serde(default)]
    pub query: String,
    pub instance_id: String,
    #[serde(default)]
    pub offset: u32,
    #[serde(default = "default_limit")]
    pub limit: u32,
    /// `relevance` (mặc định) hoặc `downloads`.
    #[serde(default)]
    pub sort: Option<String>,
}

fn default_limit() -> u32 {
    20
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectHit {
    pub source: Source,
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub author: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub categories: Vec<String>,
    pub page_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub hits: Vec<ProjectHit>,
    pub total: u64,
}

/// File cụ thể sẽ tải cho một project, đã chọn đúng bản game/loader.
#[derive(Debug, Clone)]
pub struct ResolvedFile {
    pub source: Source,
    pub project_id: String,
    pub version: String,
    pub filename: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub required_deps: Vec<String>,
}

/// Thông tin lưu kèm file đã cài (`instances/<id>/content.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentMeta {
    pub source: Source,
    pub project_id: String,
    pub title: String,
    pub version: String,
    #[serde(default)]
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledItem {
    pub filename: String,
    pub enabled: bool,
    pub size: u64,
    pub meta: Option<ContentMeta>,
    /// Chỉ có ở mod của instance Horizon: loại mod, id, vì sao không chạy…
    #[serde(skip_serializing_if = "Option::is_none")]
    pub horizon: Option<crate::horizon::mods::HorizonMod>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallReport {
    pub installed: Vec<String>,
    /// File bị chặn vì quét thấy nguy hiểm (đã chuyển vào thư mục cách ly).
    pub blocked: Vec<ScanReport>,
    /// File có dấu hiệu đáng ngờ nhưng vẫn cài, giao diện nên hiện cảnh báo.
    pub warnings: Vec<ScanReport>,
    pub errors: Vec<String>,
}

type MetaIndex = HashMap<String, ContentMeta>;

fn meta_key(kind: ContentKind, filename: &str) -> String {
    format!("{}/{}", kind.folder(), filename.trim_end_matches(".disabled"))
}

/// Tên file an toàn: không có thư mục, không thoát ra ngoài.
pub fn safe_filename(name: &str) -> Result<String> {
    let base = Path::new(name).file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if base.is_empty() || base.starts_with('.') || base.contains(['/', '\\', ':']) {
        return Err(Error::msg(format!("Tên file không hợp lệ: {name}")));
    }
    Ok(base.to_owned())
}

/// Chống gian lận ngay lúc cài/nhập (lần chơi tới launcher cũng quét lại toàn bộ thư mục mods).
async fn refuse_cheat(path: &Path, filename: &str) -> Result<()> {
    let p = path.to_path_buf();
    let verdict = tokio::task::spawn_blocking(move || crate::anticheat::inspect_jar(&p))
        .await
        .map_err(|e| Error::msg(e.to_string()))?;
    if let Ok(Some(reason)) = verdict {
        return Err(Error::msg(format!("Không cài {filename}: {reason}. Mod / client gian lận bị chặn.")));
    }
    Ok(())
}

impl Core {
    fn meta_path(&self, instance_id: &str) -> PathBuf {
        self.paths.instance_dir(instance_id).join("content.json")
    }

    async fn read_meta(&self, instance_id: &str) -> MetaIndex {
        match tokio::fs::read(self.meta_path(instance_id)).await {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_default(),
            Err(_) => MetaIndex::new(),
        }
    }

    async fn write_meta(&self, instance_id: &str, meta: &MetaIndex) -> Result<()> {
        write_atomic(&self.meta_path(instance_id), &serde_json::to_vec_pretty(meta)?).await
    }

    pub async fn search_content(&self, q: &SearchQuery) -> Result<SearchResult> {
        let inst = instances::get(&self.paths, &q.instance_id).await?;
        guard_horizon_content(&inst, q.kind)?;
        match q.source {
            Source::Modrinth => modrinth::search(&self.http, q, &inst).await,
            Source::CurseForge => {
                let cf = self.curseforge().await.ok_or_else(curseforge::unavailable)?;
                curseforge::search(&self.http, &cf, q, &inst).await
            }
        }
    }

    async fn resolve(&self, source: Source, kind: ContentKind, project: &str, inst: &Instance) -> Result<ResolvedFile> {
        match source {
            Source::Modrinth => modrinth::resolve(&self.http, kind, project, inst).await,
            Source::CurseForge => {
                let cf = self.curseforge().await.ok_or_else(curseforge::unavailable)?;
                curseforge::resolve(&self.http, &cf, kind, project, inst).await
            }
        }
    }

    async fn project_info(&self, source: Source, project: &str) -> (String, Option<String>) {
        let info = match source {
            Source::Modrinth => modrinth::project_info(&self.http, project).await,
            Source::CurseForge => match self.curseforge().await {
                Some(cf) => curseforge::project_info(&self.http, &cf, project).await,
                None => Err(curseforge::unavailable()),
            },
        };
        info.unwrap_or_else(|_| (project.to_owned(), None))
    }

    /// Cài một project (và mod phụ thuộc bắt buộc), quét từng file trước khi đưa vào instance.
    pub async fn install_content(
        &self,
        instance_id: &str,
        source: Source,
        kind: ContentKind,
        project: &str,
    ) -> Result<InstallReport> {
        let inst = instances::get(&self.paths, instance_id).await?;
        guard_horizon_content(&inst, kind)?;
        let scan = self.settings.read().await.scan_mods;
        let mut meta = self.read_meta(instance_id).await;
        let mut report = InstallReport::default();
        let mut queue = vec![(project.to_owned(), true)];
        let mut visited = HashSet::new();

        while let Some((pid, is_root)) = queue.pop() {
            if !visited.insert(pid.clone()) || visited.len() > 40 {
                continue;
            }
            // Mod phụ thuộc đã có sẵn thì bỏ qua.
            if !is_root && meta.values().any(|m| m.project_id == pid && m.source == source) {
                continue;
            }
            let file = match self.resolve(source, kind, &pid, &inst).await {
                Ok(f) => f,
                Err(e) if is_root => return Err(e),
                Err(e) => {
                    report.errors.push(format!("Mod phụ thuộc {pid}: {e}"));
                    continue;
                }
            };
            if kind == ContentKind::Mod {
                queue.extend(file.required_deps.iter().map(|d| (d.clone(), false)));
            }
            let (title, icon_url) = self.project_info(source, &pid).await;
            match self.place_file(&inst, kind, &file, scan).await {
                Ok(PlaceOutcome::Installed(filename, warn)) => {
                    // Gỡ bản cũ của cùng project để không bị trùng mod.
                    let old: Vec<String> = meta
                        .iter()
                        .filter(|(k, m)| {
                            m.project_id == file.project_id
                                && k.starts_with(kind.folder())
                                && **k != meta_key(kind, &filename)
                        })
                        .map(|(k, _)| k.clone())
                        .collect();
                    for k in old {
                        let name = k.split_once('/').map(|x| x.1).unwrap_or(&k).to_owned();
                        let dir = self.paths.game_dir(&inst.id).join(kind.folder());
                        let _ = tokio::fs::remove_file(dir.join(&name)).await;
                        let _ = tokio::fs::remove_file(dir.join(format!("{name}.disabled"))).await;
                        meta.remove(&k);
                    }
                    meta.insert(
                        meta_key(kind, &filename),
                        ContentMeta {
                            source,
                            project_id: file.project_id.clone(),
                            title: title.clone(),
                            version: file.version.clone(),
                            icon_url,
                        },
                    );
                    if let Some(w) = warn {
                        report.warnings.push(w);
                    }
                    report.installed.push(title);
                }
                Ok(PlaceOutcome::Blocked(r)) => report.blocked.push(r),
                Err(e) if is_root => {
                    self.write_meta(instance_id, &meta).await?;
                    return Err(e);
                }
                Err(e) => report.errors.push(format!("{title}: {e}")),
            }
        }
        self.write_meta(instance_id, &meta).await?;
        Ok(report)
    }

    async fn place_file(
        &self,
        inst: &Instance,
        kind: ContentKind,
        file: &ResolvedFile,
        scan: bool,
    ) -> Result<PlaceOutcome> {
        let filename = safe_filename(&file.filename)?;
        let staging = self.paths.cache_dir().join("downloads").join(&filename);
        let _ = tokio::fs::remove_file(&staging).await;
        download::download_one(
            &self.http,
            &Task { url: file.url.clone(), path: staging.clone(), sha1: file.sha1.clone(), size: file.size },
        )
        .await?;
        if kind == ContentKind::Mod
            && let Err(e) = refuse_cheat(&staging, &filename).await
        {
            let _ = tokio::fs::remove_file(&staging).await;
            return Err(e);
        }

        let mut warning = None;
        if scan {
            let mut r = scanner::scan_file(&staging).await?;
            r.verified_source = Some(match file.source {
                Source::Modrinth => "Modrinth".into(),
                Source::CurseForge => "CurseForge".into(),
            });
            scanner::finalize(&mut r);
            match r.verdict {
                Verdict::Dangerous => {
                    let q = self.paths.quarantine_dir().join(&filename);
                    tokio::fs::rename(&staging, &q).await?;
                    return Ok(PlaceOutcome::Blocked(r));
                }
                Verdict::Suspicious => warning = Some(r),
                Verdict::Safe => {}
            }
        }
        let dest_dir = self.paths.game_dir(&inst.id).join(kind.folder());
        tokio::fs::create_dir_all(&dest_dir).await?;
        let dest = dest_dir.join(&filename);
        tokio::fs::rename(&staging, &dest).await.or_else(|_| std::fs::copy(&staging, &dest).map(|_| ()))?;
        let _ = tokio::fs::remove_file(&staging).await;
        Ok(PlaceOutcome::Installed(filename, warning))
    }

    /// Instance Horizon + loại Mod → đi nhánh `horizon::mods` (thư mục, bật/tắt, định dạng khác hẳn mod Java).
    async fn horizon_mods_dir(&self, instance_id: &str, kind: ContentKind) -> Result<Option<PathBuf>> {
        instances::validate_id(instance_id)?;
        if kind != ContentKind::Mod {
            return Ok(None);
        }
        let inst = instances::get(&self.paths, instance_id).await?;
        Ok((inst.loader == crate::instances::Loader::Horizon).then(|| self.paths.game_dir(instance_id)))
    }

    pub async fn list_installed(&self, instance_id: &str, kind: ContentKind) -> Result<Vec<InstalledItem>> {
        instances::validate_id(instance_id)?;
        if let Some(game) = self.horizon_mods_dir(instance_id, kind).await? {
            return Ok(crate::horizon::mods::list(&game)
                .await?
                .into_iter()
                .map(|l| InstalledItem {
                    filename: l.filename,
                    enabled: l.enabled,
                    size: l.size,
                    meta: None,
                    horizon: Some(l.info),
                })
                .collect());
        }
        let meta = self.read_meta(instance_id).await;
        let dir = self.paths.game_dir(instance_id).join(kind.folder());
        let mut out = Vec::new();
        let Ok(mut rd) = tokio::fs::read_dir(&dir).await else { return Ok(out) };
        while let Ok(Some(e)) = rd.next_entry().await {
            let name = e.file_name().to_string_lossy().into_owned();
            let md = match e.metadata().await {
                Ok(m) => m,
                Err(_) => continue,
            };
            // Shader dạng thư mục vẫn hợp lệ; mod thì chỉ nhận file jar.
            let valid = match kind {
                ContentKind::Mod => md.is_file() && (name.ends_with(".jar") || name.ends_with(".jar.disabled")),
                _ => name.ends_with(".zip") || name.ends_with(".zip.disabled") || md.is_dir(),
            };
            if !valid {
                continue;
            }
            out.push(InstalledItem {
                enabled: !name.ends_with(".disabled"),
                size: md.len(),
                meta: meta.get(&meta_key(kind, &name)).cloned(),
                filename: name,
                horizon: None,
            });
        }
        out.sort_by_key(|i| {
            i.meta.as_ref().map(|m| m.title.to_lowercase()).unwrap_or_else(|| i.filename.to_lowercase())
        });
        Ok(out)
    }

    /// Bật/tắt bằng cách thêm/bỏ đuôi `.disabled` (cách các launcher khác cũng dùng).
    pub async fn toggle_content(
        &self,
        instance_id: &str,
        kind: ContentKind,
        filename: &str,
        enabled: bool,
    ) -> Result<()> {
        instances::validate_id(instance_id)?;
        let filename = safe_filename(filename)?;
        if let Some(game) = self.horizon_mods_dir(instance_id, kind).await? {
            return crate::horizon::mods::toggle(&game, &filename, enabled).await;
        }
        let dir = self.paths.game_dir(instance_id).join(kind.folder());
        let base = filename.trim_end_matches(".disabled");
        let (from, to) = if enabled {
            (format!("{base}.disabled"), base.to_owned())
        } else {
            (base.to_owned(), format!("{base}.disabled"))
        };
        if tokio::fs::metadata(dir.join(&from)).await.is_ok() {
            tokio::fs::rename(dir.join(from), dir.join(to)).await?;
        }
        Ok(())
    }

    pub async fn remove_content(&self, instance_id: &str, kind: ContentKind, filename: &str) -> Result<()> {
        instances::validate_id(instance_id)?;
        let filename = safe_filename(filename)?;
        if let Some(game) = self.horizon_mods_dir(instance_id, kind).await? {
            return crate::horizon::mods::remove(&game, &filename).await;
        }
        let path = self.paths.game_dir(instance_id).join(kind.folder()).join(&filename);
        let md = tokio::fs::metadata(&path).await?;
        if md.is_dir() {
            tokio::fs::remove_dir_all(&path).await?;
        } else {
            tokio::fs::remove_file(&path).await?;
        }
        let mut meta = self.read_meta(instance_id).await;
        meta.remove(&meta_key(kind, &filename));
        self.write_meta(instance_id, &meta).await
    }

    /// Thêm file người dùng tự chọn (kéo thả hoặc chọn từ máy), vẫn quét như file tải về.
    pub async fn import_local(&self, instance_id: &str, kind: ContentKind, src: &Path) -> Result<InstallReport> {
        instances::validate_id(instance_id)?;
        let filename = safe_filename(&src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())?;
        if let Some(game) = self.horizon_mods_dir(instance_id, kind).await? {
            // Mod Horizon là zip tài nguyên/mã nguồn, không phải jar: bộ quét jar/chống gian lận không áp dụng.
            // Mod native chạy với quyền của người chơi — giao diện cảnh báo khi thêm.
            let m = crate::horizon::mods::import(&game, src, &filename).await?;
            let mut report = InstallReport::default();
            report.installed.push(if m.name.is_empty() { filename } else { m.name });
            return Ok(report);
        }
        let expected = match kind {
            ContentKind::Mod => ".jar",
            _ => ".zip",
        };
        if !filename.to_ascii_lowercase().ends_with(expected) {
            return Err(Error::msg(format!("{filename}: chỉ nhận file {expected}")));
        }
        if kind == ContentKind::Mod {
            refuse_cheat(src, &filename).await?;
        }
        let mut report = InstallReport::default();
        if self.settings.read().await.scan_mods {
            let mut r = scanner::scan_file(src).await?;
            let sha = download::file_sha1(src).await?;
            if modrinth::identify(&self.http, std::slice::from_ref(&sha)).await.is_ok_and(|k| k.contains(&sha)) {
                r.verified_source = Some("Modrinth".into());
            }
            scanner::finalize(&mut r);
            match r.verdict {
                Verdict::Dangerous => {
                    tokio::fs::copy(src, self.paths.quarantine_dir().join(&filename)).await?;
                    report.blocked.push(r);
                    return Ok(report);
                }
                Verdict::Suspicious => report.warnings.push(r),
                Verdict::Safe => {}
            }
        }
        let dir = self.paths.game_dir(instance_id).join(kind.folder());
        tokio::fs::create_dir_all(&dir).await?;
        tokio::fs::copy(src, dir.join(&filename)).await?;
        report.installed.push(filename);
        Ok(report)
    }

    /// Quét lại toàn bộ mod của instance (gọi trước mỗi lần chơi nếu bật trong Cài đặt).
    pub async fn scan_instance(&self, instance_id: &str) -> Result<Vec<ScanReport>> {
        // Bộ quét chỉ hiểu jar Java; mod Horizon (.hmod) không quét.
        if self.horizon_mods_dir(instance_id, ContentKind::Mod).await?.is_some() {
            return Ok(Vec::new());
        }
        let items = self.list_installed(instance_id, ContentKind::Mod).await?;
        let dir = self.paths.game_dir(instance_id).join("mods");
        let mut reports = Vec::new();
        let mut hashes = Vec::new();
        for item in items.iter().filter(|i| i.enabled) {
            let path = dir.join(&item.filename);
            let mut r = scanner::scan_file(&path).await?;
            hashes.push(download::file_sha1(&path).await.unwrap_or_default());
            if let Some(m) = &item.meta {
                r.verified_source = Some(format!("{:?}", m.source));
            }
            reports.push(r);
        }
        // File không rõ nguồn: hỏi Modrinth xem có khớp bản phát hành nào không.
        if let Ok(known) = modrinth::identify(&self.http, &hashes).await {
            for (r, h) in reports.iter_mut().zip(&hashes) {
                if r.verified_source.is_none() && known.contains(h) {
                    r.verified_source = Some("Modrinth".into());
                }
            }
        }
        for r in &mut reports {
            scanner::finalize(r);
        }
        Ok(reports)
    }

    /// Cài gói nội dung mặc định (tối ưu FPS, shader…) theo `presetContent` trong branding.
    pub async fn install_presets(&self, instance_id: &str) -> Result<InstallReport> {
        let mut inst = instances::get(&self.paths, instance_id).await?;
        let preset = &self.brand.preset_content;
        let mods: &[String] = match inst.loader {
            crate::instances::Loader::Fabric => &preset.fabric,
            crate::instances::Loader::Quilt => &preset.quilt,
            crate::instances::Loader::Forge => &preset.forge,
            crate::instances::Loader::NeoForge => &preset.neoforge,
            crate::instances::Loader::Vanilla | crate::instances::Loader::Horizon => &[],
        };
        let mut total = InstallReport::default();
        let mut jobs: Vec<(ContentKind, &String)> = mods.iter().map(|m| (ContentKind::Mod, m)).collect();
        if mods.iter().any(|m| m == "iris") {
            jobs.extend(preset.shaders.iter().map(|s| (ContentKind::Shader, s)));
        }
        jobs.extend(preset.resourcepacks.iter().map(|r| (ContentKind::ResourcePack, r)));
        for (kind, slug) in jobs {
            match self.install_content(instance_id, Source::Modrinth, kind, slug).await {
                Ok(r) => {
                    total.installed.extend(r.installed);
                    total.blocked.extend(r.blocked);
                    total.warnings.extend(r.warnings);
                    total.errors.extend(r.errors);
                }
                // Một số mod chưa có cho bản game này — bỏ qua, không làm hỏng việc tạo instance.
                Err(e) => total.errors.push(format!("{slug}: {e}")),
            }
        }
        inst.presets_installed = true;
        instances::save(&self.paths, &inst).await?;
        Ok(total)
    }
}

enum PlaceOutcome {
    Installed(String, Option<ScanReport>),
    Blocked(ScanReport),
}
