//! Modrinth API v2 (không cần khoá). https://docs.modrinth.com/api/

use std::collections::HashSet;

use serde_json::{Value, json};

use super::{ContentKind, ProjectHit, ResolvedFile, SearchQuery, SearchResult, Source};
use crate::{Error, Result, instances::Instance};

const API: &str = "https://api.modrinth.com/v2";

fn project_type(kind: ContentKind) -> &'static str {
    match kind {
        ContentKind::Mod => "mod",
        ContentKind::ResourcePack => "resourcepack",
        ContentKind::Shader => "shader",
    }
}

/// Bộ lọc loader: mod theo loader của instance, shader theo Iris (Fabric/Quilt/NeoForge).
fn loader_filter(kind: ContentKind, inst: &Instance) -> Option<Vec<&'static str>> {
    match kind {
        ContentKind::Mod => inst.loader.modrinth().map(|l| {
            // Mod Fabric chạy được trên Quilt.
            if l == "quilt" { vec!["quilt", "fabric"] } else { vec![l] }
        }),
        ContentKind::Shader => inst.loader.modrinth().filter(|l| *l != "forge").map(|_| vec!["iris"]),
        ContentKind::ResourcePack => None,
    }
}

pub async fn search(http: &reqwest::Client, q: &SearchQuery, inst: &Instance) -> Result<SearchResult> {
    let mut facets =
        vec![vec![format!("project_type:{}", project_type(q.kind))], vec![format!("versions:{}", inst.game_version)]];
    if let Some(loaders) = loader_filter(q.kind, inst) {
        facets.push(loaders.iter().map(|l| format!("categories:{l}")).collect());
    }
    let index = match q.sort.as_deref() {
        Some("downloads") => "downloads",
        _ if q.query.trim().is_empty() => "downloads",
        _ => "relevance",
    };
    let res: Value = http
        .get(format!("{API}/search"))
        .query(&[
            ("query", q.query.trim().to_owned()),
            ("facets", serde_json::to_string(&facets)?),
            ("index", index.to_owned()),
            ("offset", q.offset.to_string()),
            ("limit", q.limit.clamp(1, 50).to_string()),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let hits = res["hits"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|h| {
            let slug = h["slug"].as_str().unwrap_or_default().to_owned();
            ProjectHit {
                source: Source::Modrinth,
                id: h["project_id"].as_str().unwrap_or_default().to_owned(),
                page_url: format!("https://modrinth.com/{}/{slug}", h["project_type"].as_str().unwrap_or("mod")),
                slug,
                title: h["title"].as_str().unwrap_or_default().to_owned(),
                description: h["description"].as_str().unwrap_or_default().to_owned(),
                author: h["author"].as_str().unwrap_or_default().to_owned(),
                icon_url: h["icon_url"].as_str().filter(|s| !s.is_empty()).map(str::to_owned),
                downloads: h["downloads"].as_u64().unwrap_or(0),
                categories: h["categories"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|c| c.as_str().map(str::to_owned)).collect())
                    .unwrap_or_default(),
            }
        })
        .collect();
    Ok(SearchResult { hits, total: res["total_hits"].as_u64().unwrap_or(0) })
}

async fn versions(
    http: &reqwest::Client,
    project: &str,
    loaders: Option<&[&str]>,
    game: Option<&str>,
) -> Result<Vec<Value>> {
    let mut query = Vec::new();
    if let Some(l) = loaders {
        query.push(("loaders", serde_json::to_string(l)?));
    }
    if let Some(g) = game {
        query.push(("game_versions", json!([g]).to_string()));
    }
    let res = http.get(format!("{API}/project/{project}/version")).query(&query).send().await?;
    if res.status().as_u16() == 404 {
        return Err(Error::msg(format!("Không tìm thấy project {project} trên Modrinth")));
    }
    Ok(res.error_for_status()?.json().await?)
}

pub async fn resolve(
    http: &reqwest::Client,
    kind: ContentKind,
    project: &str,
    inst: &Instance,
) -> Result<ResolvedFile> {
    let loaders = loader_filter(kind, inst);
    let mut list = versions(http, project, loaders.as_deref(), Some(&inst.game_version)).await?;
    // Resource pack/shader thường vẫn chạy trên bản game mới hơn: lấy bản mới nhất nếu không khớp.
    if list.is_empty() && kind != ContentKind::Mod {
        list = versions(http, project, loaders.as_deref(), None).await?;
    }
    // Ưu tiên bản release, sau đó beta/alpha.
    let v = list.iter().find(|v| v["version_type"] == "release").or_else(|| list.first()).ok_or_else(|| {
        Error::msg(format!("{project} chưa có bản cho Minecraft {} ({})", inst.game_version, inst.loader.label()))
    })?;
    let files = v["files"].as_array().map(|a| a.as_slice()).unwrap_or_default();
    let file = files
        .iter()
        .find(|f| f["primary"].as_bool().unwrap_or(false))
        .or_else(|| files.first())
        .ok_or_else(|| Error::msg("Phiên bản này không có file"))?;
    let required_deps = v["dependencies"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|d| d["dependency_type"] == "required")
        .filter_map(|d| d["project_id"].as_str().map(str::to_owned))
        .collect();
    Ok(ResolvedFile {
        source: Source::Modrinth,
        project_id: v["project_id"].as_str().unwrap_or(project).to_owned(),
        version: v["version_number"].as_str().unwrap_or_default().to_owned(),
        filename: file["filename"].as_str().unwrap_or_default().to_owned(),
        url: file["url"].as_str().unwrap_or_default().to_owned(),
        sha1: file["hashes"]["sha1"].as_str().map(str::to_owned),
        size: file["size"].as_u64(),
        required_deps,
    })
}

pub async fn project_info(http: &reqwest::Client, project: &str) -> Result<(String, Option<String>)> {
    let p: Value = crate::http::get_json(http, &format!("{API}/project/{project}")).await?;
    Ok((
        p["title"].as_str().unwrap_or(project).to_owned(),
        p["icon_url"].as_str().filter(|s| !s.is_empty()).map(str::to_owned),
    ))
}

/// Trả về tập SHA-1 khớp một bản phát hành trên Modrinth.
pub async fn identify(http: &reqwest::Client, sha1s: &[String]) -> Result<HashSet<String>> {
    let hashes: Vec<&String> = sha1s.iter().filter(|h| !h.is_empty()).collect();
    if hashes.is_empty() {
        return Ok(HashSet::new());
    }
    let res: Value = http
        .post(format!("{API}/version_files"))
        .json(&json!({ "hashes": hashes, "algorithm": "sha1" }))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(res.as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default())
}
