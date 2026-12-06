//! Tải asset (âm thanh, ngôn ngữ, texture gốc) theo asset index của phiên bản.

use std::{collections::HashMap, path::PathBuf};

use serde::Deserialize;

use crate::{
    Error, Result,
    download::{self, ProgressFn, Task},
    mojang::VersionJson,
    paths::Paths,
};

pub const RESOURCES_URL: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Deserialize)]
struct AssetIndex {
    objects: HashMap<String, AssetObject>,
    #[serde(default, rename = "virtual")]
    is_virtual: bool,
    #[serde(default)]
    map_to_resources: bool,
}

#[derive(Debug, Deserialize)]
struct AssetObject {
    hash: String,
    size: u64,
}

#[derive(Debug, Clone)]
pub struct PreparedAssets {
    pub root: PathBuf,
    pub index_name: String,
    /// Thư mục truyền cho `${game_assets}` (bản rất cũ dùng asset "ảo").
    pub game_assets: PathBuf,
}

fn object_path(paths: &Paths, hash: &str) -> PathBuf {
    paths.assets_dir().join("objects").join(&hash[..2]).join(hash)
}

pub async fn prepare(
    http: &reqwest::Client,
    paths: &Paths,
    version: &VersionJson,
    game_dir: &std::path::Path,
    progress: &ProgressFn,
) -> Result<PreparedAssets> {
    let index_ref = version.asset_index.as_ref().ok_or_else(|| Error::msg("Phiên bản không có asset index"))?;
    let index_path = paths.assets_dir().join("indexes").join(format!("{}.json", index_ref.id));
    download::download_all(
        http,
        vec![Task {
            url: index_ref.url.clone(),
            path: index_path.clone(),
            sha1: index_ref.sha1.clone(),
            size: index_ref.size,
        }],
        "assets",
        1,
        &download::no_progress(),
    )
    .await?;
    let index: AssetIndex = serde_json::from_slice(&tokio::fs::read(&index_path).await?)?;

    let tasks: Vec<Task> = index
        .objects
        .values()
        .filter(|o| o.hash.len() >= 2)
        .map(|o| Task {
            url: format!("{RESOURCES_URL}/{}/{}", &o.hash[..2], o.hash),
            path: object_path(paths, &o.hash),
            sha1: Some(o.hash.clone()),
            size: Some(o.size),
        })
        .collect();
    download::download_all(http, tasks, "assets", download::DEFAULT_CONCURRENCY, progress).await?;

    let mut game_assets = paths.assets_dir();
    if index.is_virtual || index.map_to_resources {
        let target_root = if index.map_to_resources {
            game_dir.join("resources")
        } else {
            paths.assets_dir().join("virtual").join(&index_ref.id)
        };
        for (name, obj) in &index.objects {
            let target = target_root.join(name);
            if tokio::fs::metadata(&target).await.is_ok_and(|m| m.len() == obj.size) {
                continue;
            }
            if let Some(p) = target.parent() {
                tokio::fs::create_dir_all(p).await?;
            }
            tokio::fs::copy(object_path(paths, &obj.hash), &target).await?;
        }
        if index.is_virtual {
            game_assets = target_root;
        }
    }

    Ok(PreparedAssets { root: paths.assets_dir(), index_name: index_ref.id.clone(), game_assets })
}
