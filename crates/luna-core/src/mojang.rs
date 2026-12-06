//! Danh sách phiên bản và file version JSON của Mojang (kể cả profile của loader dùng `inheritsFrom`).

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::{
    Error, Result,
    download::{self, Task},
    maven::Coord,
    paths::{Paths, write_atomic},
    rules::Rule,
};

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: Latest,
    pub versions: Vec<ManifestEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub release_time: String,
    #[serde(default)]
    pub sha1: Option<String>,
}

impl VersionManifest {
    pub fn find(&self, id: &str) -> Option<&ManifestEntry> {
        self.versions.iter().find(|v| v.id == id)
    }
}

/// Lấy manifest mới; lỗi mạng thì dùng bản lưu ở `cache/`.
pub async fn fetch_manifest(http: &reqwest::Client, paths: &Paths) -> Result<VersionManifest> {
    let cache = paths.cache_dir().join("version_manifest_v2.json");
    match crate::http::get_json::<serde_json::Value>(http, MANIFEST_URL).await {
        Ok(v) => {
            let bytes = serde_json::to_vec(&v)?;
            write_atomic(&cache, &bytes).await?;
            Ok(serde_json::from_value(v)?)
        }
        Err(e) => {
            log::warn!("Không lấy được danh sách phiên bản, dùng bản lưu: {e}");
            let bytes = tokio::fs::read(&cache)
                .await
                .map_err(|_| Error::msg(format!("Không lấy được danh sách phiên bản Minecraft ({e}).")))?;
            Ok(serde_json::from_slice(&bytes)?)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inherits_from: Option<String>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_class: Option<String>,
    /// Cách truyền tham số kiểu cũ (trước 1.13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minecraft_arguments: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Arguments>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assets: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<VersionDownloads>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub java_version: Option<JavaVersion>,
    /// Cấu hình log4j do Mojang vá (chống lỗ hổng Log4Shell ở bản cũ).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logging: Option<serde_json::Value>,
    /// Phiên bản vanilla cung cấp file client jar (điền khi gộp chuỗi `inheritsFrom`).
    #[serde(skip)]
    pub jar_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Ruled { rules: Vec<Rule>, value: ArgValue },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArgValue {
    One(String),
    Many(Vec<String>),
}

impl ArgValue {
    pub fn values(&self) -> Vec<String> {
        match self {
            ArgValue::One(s) => vec![s.clone()],
            ArgValue::Many(v) => v.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionDownloads {
    #[serde(default)]
    pub client: Option<Artifact>,
    /// Server jar (Horizon cần nó ở lần chuẩn bị tài nguyên đầu tiên).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<Artifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    pub component: String,
    pub major_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Artifact {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Library {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<LibraryDownloads>,
    /// Gốc Maven (kiểu Fabric/Quilt: chỉ có `name` + `url`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<Rule>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extract: Option<Extract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LibraryDownloads {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<Artifact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// Gộp profile con (loader) vào bản cha (vanilla): thư viện của con đứng trước và thắng khi trùng.
pub fn merge(child: VersionJson, parent: VersionJson) -> VersionJson {
    let mut out = parent;
    out.jar_id = out.jar_id.take().or_else(|| Some(out.id.clone()));
    out.id = child.id;
    out.inherits_from = None;
    if child.kind.is_some() {
        out.kind = child.kind;
    }
    if child.main_class.is_some() {
        out.main_class = child.main_class;
    }
    if child.minecraft_arguments.is_some() {
        out.minecraft_arguments = child.minecraft_arguments;
    }
    if let Some(ca) = child.arguments {
        let pa = out.arguments.get_or_insert_with(Arguments::default);
        pa.game.extend(ca.game);
        pa.jvm.extend(ca.jvm);
    }
    if child.asset_index.is_some() {
        out.asset_index = child.asset_index;
    }
    if child.assets.is_some() {
        out.assets = child.assets;
    }
    if child.java_version.is_some() {
        out.java_version = child.java_version;
    }
    let mut seen = HashSet::new();
    let mut libs = Vec::with_capacity(child.libraries.len() + out.libraries.len());
    for lib in child.libraries.into_iter().chain(std::mem::take(&mut out.libraries)) {
        let key = Coord::parse(&lib.name).map(|c| c.dedupe_key()).unwrap_or_else(|| lib.name.clone());
        // Thư viện có `natives` (kiểu cũ) dùng chung toạ độ với bản không natives → giữ cả hai.
        let key = if lib.natives.is_some() { format!("{key}#natives") } else { key };
        if seen.insert(key) {
            libs.push(lib);
        }
    }
    out.libraries = libs;
    out
}

/// Đảm bảo có file JSON của một phiên bản vanilla trên đĩa.
pub async fn ensure_vanilla_json(
    http: &reqwest::Client,
    paths: &Paths,
    manifest: Option<&VersionManifest>,
    id: &str,
) -> Result<()> {
    let path = paths.version_json(id);
    let entry = manifest.and_then(|m| m.find(id));
    let up_to_date = match (tokio::fs::metadata(&path).await, entry.and_then(|e| e.sha1.as_ref())) {
        (Err(_), _) => false,
        (Ok(_), Some(sha)) => download::file_sha1(&path).await.is_ok_and(|h| h.eq_ignore_ascii_case(sha)),
        (Ok(_), None) => true,
    };
    if up_to_date {
        return Ok(());
    }
    let entry = entry.ok_or_else(|| {
        Error::msg(format!("Không tìm thấy phiên bản {id} trong danh sách của Mojang (hãy kiểm tra mạng)."))
    })?;
    download::download_one(http, &Task { url: entry.url.clone(), path, sha1: entry.sha1.clone(), size: None }).await
}

pub async fn read_version_json(paths: &Paths, id: &str) -> Result<VersionJson> {
    let path = paths.version_json(id);
    let bytes = tokio::fs::read(&path).await.map_err(|e| Error::msg(format!("Thiếu file phiên bản {id}: {e}")))?;
    Ok(serde_json::from_slice(&bytes)?)
}

/// Đọc phiên bản và gộp toàn bộ chuỗi `inheritsFrom` (tải bản vanilla cha nếu thiếu).
pub async fn resolve_version(
    http: &reqwest::Client,
    paths: &Paths,
    manifest: Option<&VersionManifest>,
    id: &str,
) -> Result<VersionJson> {
    let mut chain = vec![read_version_json(paths, id).await?];
    while let Some(parent_id) = chain.last().and_then(|v| v.inherits_from.clone()) {
        if chain.len() > 8 {
            return Err(Error::msg("Chuỗi inheritsFrom quá dài (file phiên bản bị lỗi?)"));
        }
        ensure_vanilla_json(http, paths, manifest, &parent_id).await?;
        chain.push(read_version_json(paths, &parent_id).await?);
    }
    let mut merged = chain.pop().expect("chain không rỗng");
    merged.jar_id = Some(merged.id.clone());
    while let Some(child) = chain.pop() {
        merged = merge(child, merged);
    }
    Ok(merged)
}
