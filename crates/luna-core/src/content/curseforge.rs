//! CurseForge API. Người chơi không cần khoá: launcher gọi qua proxy của chủ launcher
//! (`brand.curseforgeProxy`, khoá nằm trên VPS). Khoá riêng (biến build `LUNA_CURSEFORGE_KEY` hoặc settings.json)
//! nếu có thì gọi thẳng api.curseforge.com.
//!
//! Tác giả có thể tắt "cho phép launcher bên thứ ba tải" (`allowModDistribution = false`);
//! khi đó API không trả link tải và launcher phải mở trang web để người chơi tự tải.

use serde_json::Value;

use super::{ContentKind, ProjectHit, ResolvedFile, SearchQuery, SearchResult, Source};
use crate::{Error, Result, instances::Instance};

const API: &str = "https://api.curseforge.com/v1";
const MINECRAFT: u32 = 432;

/// Cách gọi API: thẳng (có khoá) hoặc qua proxy (không khoá).
#[derive(Debug, Clone)]
pub struct Access {
    base: String,
    key: Option<String>,
}

impl Access {
    pub fn direct(key: String) -> Self {
        Self { base: API.to_owned(), key: Some(key) }
    }

    /// `root` = gốc proxy, ví dụ `https://luna-badge.asgmc.net/cf`.
    pub fn proxy(root: &str) -> Self {
        Self { base: format!("{}/v1", root.trim_end_matches('/')), key: None }
    }
}

pub fn unavailable() -> Error {
    Error::msg("CurseForge tạm thời chưa dùng được. Hãy tìm mod trên Modrinth.")
}

/// Proxy đã có khoá chưa (`<gốc>/status`), chờ tối đa 5 giây.
pub async fn proxy_ready(http: &reqwest::Client, root: &str) -> bool {
    let url = format!("{}/status", root.trim_end_matches('/'));
    let res = http.get(url).timeout(std::time::Duration::from_secs(5)).send().await;
    match res {
        Ok(r) if r.status().is_success() => {
            r.json::<Value>().await.is_ok_and(|v| v["configured"].as_bool().unwrap_or(false))
        }
        _ => false,
    }
}

fn class_id(kind: ContentKind) -> u32 {
    match kind {
        ContentKind::Mod => 6,
        ContentKind::ResourcePack => 12,
        ContentKind::Shader => 6552,
    }
}

async fn get(http: &reqwest::Client, cf: &Access, path: &str, query: &[(&str, String)]) -> Result<Value> {
    let mut req = http.get(format!("{}{path}", cf.base)).query(query);
    if let Some(key) = &cf.key {
        req = req.header("x-api-key", key);
    }
    let res = req.send().await?;
    match res.status().as_u16() {
        401 | 403 => Err(Error::msg("Khoá API CurseForge không hợp lệ")),
        503 => Err(unavailable()),
        429 => Err(Error::msg("Tìm kiếm CurseForge quá nhanh, đợi một chút rồi thử lại")),
        404 => Err(Error::msg("Không tìm thấy trên CurseForge")),
        _ => Ok(res.error_for_status()?.json().await?),
    }
}

pub async fn search(http: &reqwest::Client, cf: &Access, q: &SearchQuery, inst: &Instance) -> Result<SearchResult> {
    let mut query = vec![
        ("gameId", MINECRAFT.to_string()),
        ("classId", class_id(q.kind).to_string()),
        ("gameVersion", inst.game_version.clone()),
        ("searchFilter", q.query.trim().to_owned()),
        // 2 = độ phổ biến, 6 = lượt tải.
        ("sortField", if q.sort.as_deref() == Some("downloads") { "6" } else { "2" }.to_owned()),
        ("sortOrder", "desc".to_owned()),
        ("index", q.offset.to_string()),
        ("pageSize", q.limit.clamp(1, 50).to_string()),
    ];
    if q.kind == ContentKind::Mod
        && let Some(t) = inst.loader.curseforge()
    {
        query.push(("modLoaderType", t.to_string()));
    }
    let res = get(http, cf, "/mods/search", &query).await?;
    let hits = res["data"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|m| ProjectHit {
            source: Source::CurseForge,
            id: m["id"].as_u64().unwrap_or_default().to_string(),
            slug: m["slug"].as_str().unwrap_or_default().to_owned(),
            title: m["name"].as_str().unwrap_or_default().to_owned(),
            description: m["summary"].as_str().unwrap_or_default().to_owned(),
            author: m["authors"][0]["name"].as_str().unwrap_or_default().to_owned(),
            icon_url: m["logo"]["thumbnailUrl"].as_str().map(str::to_owned),
            downloads: m["downloadCount"].as_f64().unwrap_or(0.0) as u64,
            categories: m["categories"]
                .as_array()
                .map(|a| a.iter().filter_map(|c| c["name"].as_str().map(str::to_owned)).collect())
                .unwrap_or_default(),
            page_url: m["links"]["websiteUrl"].as_str().unwrap_or_default().to_owned(),
        })
        .collect();
    Ok(SearchResult { hits, total: res["pagination"]["totalCount"].as_u64().unwrap_or(0) })
}

pub async fn resolve(
    http: &reqwest::Client,
    cf: &Access,
    kind: ContentKind,
    project: &str,
    inst: &Instance,
) -> Result<ResolvedFile> {
    let mut query = vec![("gameVersion", inst.game_version.clone()), ("pageSize", "30".to_owned())];
    if kind == ContentKind::Mod
        && let Some(t) = inst.loader.curseforge()
    {
        query.push(("modLoaderType", t.to_string()));
    }
    let mut res = get(http, cf, &format!("/mods/{project}/files"), &query).await?;
    let mut files = res["data"].as_array().cloned().unwrap_or_default();
    if files.is_empty() && kind != ContentKind::Mod {
        res = get(http, cf, &format!("/mods/{project}/files"), &[("pageSize", "30".to_owned())]).await?;
        files = res["data"].as_array().cloned().unwrap_or_default();
    }
    files.sort_by(|a, b| b["fileDate"].as_str().cmp(&a["fileDate"].as_str()));
    // releaseType: 1 = release, 2 = beta, 3 = alpha.
    let file = files.iter().find(|f| f["releaseType"] == 1).or_else(|| files.first()).ok_or_else(|| {
        Error::msg(format!("Chưa có bản cho Minecraft {} ({})", inst.game_version, inst.loader.label()))
    })?;

    let url = match file["downloadUrl"].as_str() {
        Some(u) if !u.is_empty() => u.to_owned(),
        _ => {
            let page = project_page(http, cf, project).await.unwrap_or_default();
            return Err(Error::msg(format!(
                "Tác giả không cho phép launcher tải trực tiếp. Hãy tải thủ công tại: {page}"
            )));
        }
    };
    let sha1 = file["hashes"]
        .as_array()
        .and_then(|h| h.iter().find(|x| x["algo"] == 1))
        .and_then(|x| x["value"].as_str())
        .map(str::to_owned);
    let required_deps = file["dependencies"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|d| d["relationType"] == 3)
        .filter_map(|d| d["modId"].as_u64().map(|id| id.to_string()))
        .collect();
    Ok(ResolvedFile {
        source: Source::CurseForge,
        project_id: project.to_owned(),
        version: file["displayName"].as_str().unwrap_or_default().to_owned(),
        filename: file["fileName"].as_str().unwrap_or_default().to_owned(),
        url,
        sha1,
        size: file["fileLength"].as_u64(),
        required_deps,
    })
}

async fn project_page(http: &reqwest::Client, cf: &Access, project: &str) -> Result<String> {
    let m = get(http, cf, &format!("/mods/{project}"), &[]).await?;
    Ok(m["data"]["links"]["websiteUrl"].as_str().unwrap_or_default().to_owned())
}

pub async fn project_info(http: &reqwest::Client, cf: &Access, project: &str) -> Result<(String, Option<String>)> {
    let m = get(http, cf, &format!("/mods/{project}"), &[]).await?;
    Ok((
        m["data"]["name"].as_str().unwrap_or(project).to_owned(),
        m["data"]["logo"]["thumbnailUrl"].as_str().map(str::to_owned),
    ))
}
