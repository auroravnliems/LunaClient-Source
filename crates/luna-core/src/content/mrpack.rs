//! Modpack chuẩn Modrinth (`.mrpack`) — hiện dùng để cài Fabulously Optimized (`content::fo`).
//!
//! Gói chỉ chứa link tải chính chủ + mã băm của mod; file thật tải lúc cài và phải khớp SHA-1.
//! Config và mod riêng nằm trong `overrides/` (`client-overrides/` ghi đè thêm cho máy khách).

use std::{
    collections::HashMap,
    io::{Cursor, Read},
    path::{Component, Path, PathBuf},
};

use serde::Deserialize;

use super::{ContentKind, ContentMeta, InstallReport, Source, meta_key};
use crate::{
    Core, Error, Result,
    download::{self, ProgressFn, Task},
    instances::{Instance, Loader},
};

/// Chỉ tải từ các nguồn chuẩn mrpack cho phép.
const ALLOWED_HOSTS: &[&str] = &["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];

/// Thư mục trong instance mà file của gói được phép ghi vào.
const ALLOWED_ROOTS: &[&str] = &["mods", "resourcepacks", "shaderpacks", "config"];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Index {
    name: String,
    files: Vec<IndexFile>,
    dependencies: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexFile {
    path: String,
    hashes: HashMap<String, String>,
    #[serde(default)]
    env: Option<Env>,
    downloads: Vec<String>,
    #[serde(default)]
    file_size: Option<u64>,
    #[serde(default, rename = "x-luna-title")]
    title: Option<String>,
    #[serde(default, rename = "x-luna-version")]
    version: Option<String>,
    #[serde(default, rename = "x-luna-icon")]
    icon: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Env {
    client: String,
}

fn open(bytes: &[u8]) -> Result<(Index, zip::ZipArchive<Cursor<&[u8]>>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut raw = String::new();
    zip.by_name("modrinth.index.json")
        .map_err(|_| Error::msg("File .mrpack thiếu modrinth.index.json"))?
        .read_to_string(&mut raw)?;
    let index = serde_json::from_str(&raw).map_err(|e| Error::msg(format!("modrinth.index.json lỗi: {e}")))?;
    Ok((index, zip))
}

/// Loader + phiên bản loader mà gói yêu cầu.
fn loader_of(index: &Index) -> (Loader, Option<String>) {
    for (key, loader) in [
        ("fabric-loader", Loader::Fabric),
        ("quilt-loader", Loader::Quilt),
        ("neoforge", Loader::NeoForge),
        ("forge", Loader::Forge),
    ] {
        if let Some(v) = index.dependencies.get(key) {
            return (loader, Some(v.clone()));
        }
    }
    (Loader::Vanilla, None)
}

/// Thông tin cần biết trước khi cài: file sẽ tải (để lần cập nhật sau gỡ đúng) + Fabric Loader gói yêu cầu.
pub struct PackIndex {
    pub files: Vec<String>,
    pub loader_version: Option<String>,
}

pub fn read_index(bytes: &[u8]) -> Result<PackIndex> {
    let (index, _) = open(bytes)?;
    Ok(PackIndex {
        files: index
            .files
            .iter()
            .filter(|f| !f.env.as_ref().is_some_and(|e| e.client == "unsupported"))
            .map(|f| f.path.clone())
            .collect(),
        loader_version: loader_of(&index).1,
    })
}

/// Đường dẫn tương đối an toàn bên trong instance (không tuyệt đối, không `..`).
pub(super) fn safe_relative(path: &str) -> Option<PathBuf> {
    let p = Path::new(path);
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(s) => out.push(s),
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn allowed_url(url: &str) -> bool {
    reqwest::Url::parse(url)
        .is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| ALLOWED_HOSTS.contains(&h)))
}

/// `https://cdn.modrinth.com/data/<project>/versions/…` → project id.
fn modrinth_project(url: &str) -> Option<String> {
    url.split("/data/").nth(1)?.split('/').next().map(str::to_owned)
}

impl Core {
    pub(super) async fn install_mrpack(&self, inst: &Instance, bytes: &[u8], progress: &ProgressFn) -> Result<InstallReport> {
        let (index, mut zip) = open(bytes)?;
        let want = index.dependencies.get("minecraft").map(String::as_str).unwrap_or_default();
        let (loader, _) = loader_of(&index);
        if want != inst.game_version || loader != inst.loader {
            return Err(Error::msg(format!(
                "Gói {} dành cho Minecraft {want} ({}), instance là {} ({})",
                index.name,
                loader.label(),
                inst.game_version,
                inst.loader.label()
            )));
        }
        let game = self.paths.game_dir(&inst.id);
        let mut report = InstallReport::default();
        let mut meta = self.read_meta(&inst.id).await;
        let mut tasks = Vec::new();

        for f in &index.files {
            if f.env.as_ref().is_some_and(|e| e.client == "unsupported") {
                continue;
            }
            let Some(rel) = safe_relative(&f.path)
                .filter(|r| r.iter().next().and_then(|c| c.to_str()).is_some_and(|c| ALLOWED_ROOTS.contains(&c)))
            else {
                report.errors.push(format!("Bỏ qua đường dẫn không hợp lệ: {}", f.path));
                continue;
            };
            let Some(url) = f.downloads.iter().find(|u| allowed_url(u)) else {
                report.errors.push(format!("{}: không có link tải từ nguồn cho phép", f.path));
                continue;
            };
            let Some(sha1) = f.hashes.get("sha1") else {
                report.errors.push(format!("{}: thiếu SHA-1", f.path));
                continue;
            };
            tasks.push(Task { url: url.clone(), path: game.join(&rel), sha1: Some(sha1.clone()), size: f.file_size });

            let kind = match rel.iter().next().and_then(|c| c.to_str()) {
                Some("mods") => Some(ContentKind::Mod),
                Some("shaderpacks") => Some(ContentKind::Shader),
                Some("resourcepacks") => Some(ContentKind::ResourcePack),
                _ => None,
            };
            let name = rel.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if let (Some(kind), Some(project_id)) = (kind, modrinth_project(url)) {
                let title = f.title.clone().unwrap_or_else(|| name.clone());
                meta.insert(
                    meta_key(kind, &name),
                    ContentMeta {
                        source: Source::Modrinth,
                        project_id,
                        title: title.clone(),
                        version: f.version.clone().unwrap_or_default(),
                        icon_url: f.icon.clone(),
                    },
                );
                report.installed.push(title);
            }
        }

        download::download_all(&self.http, tasks, "modpack", 8, progress).await?;

        // overrides trước, client-overrides ghi đè sau (đúng thứ tự chuẩn mrpack).
        for prefix in ["overrides/", "client-overrides/"] {
            for i in 0..zip.len() {
                let mut entry = zip.by_index(i)?;
                let Ok(name) = entry.name().map(|n| n.into_owned()) else { continue };
                let Some(rel) = name.strip_prefix(prefix).and_then(safe_relative) else { continue };
                if entry.is_dir() {
                    continue;
                }
                let dest = game.join(&rel);
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut buf = Vec::with_capacity(entry.size() as usize);
                entry.read_to_end(&mut buf)?;
                std::fs::write(&dest, buf)?;
                if rel.starts_with("mods") {
                    report.installed.push(rel.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                }
            }
        }
        self.write_meta(&inst.id, &meta).await?;
        log::info!("Đã cài gói {} vào {} ({} mục)", index.name, inst.id, report.installed.len());
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_escaping_paths() {
        assert!(safe_relative("../evil.jar").is_none());
        assert!(safe_relative("mods/../../evil.jar").is_none());
        assert!(safe_relative("/etc/passwd").is_none());
        #[cfg(windows)]
        assert!(safe_relative("C:\\Windows\\x.dll").is_none());
        assert_eq!(safe_relative("mods/a.jar"), Some(PathBuf::from("mods").join("a.jar")));
        assert!(!allowed_url("http://cdn.modrinth.com/x"));
        assert!(!allowed_url("https://evil.com/cdn.modrinth.com/x"));
        assert!(allowed_url("https://cdn.modrinth.com/data/AANobbMI/versions/x/sodium.jar"));
    }
}
