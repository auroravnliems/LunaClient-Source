//! Mod loader: Fabric, Quilt, Forge, NeoForge.

pub mod fabric;
pub mod forge;

use serde::Serialize;

use crate::{Result, instances::Loader};

#[derive(Debug, Clone, Serialize)]
pub struct LoaderVersion {
    pub version: String,
    pub stable: bool,
}

/// Danh sách phiên bản loader cho một bản Minecraft, mới nhất trước.
pub async fn versions(http: &reqwest::Client, loader: Loader, game: &str) -> Result<Vec<LoaderVersion>> {
    match loader {
        Loader::Vanilla | Loader::Horizon => Ok(Vec::new()),
        Loader::Fabric => fabric::versions(http, fabric::Flavor::Fabric, game).await,
        Loader::Quilt => fabric::versions(http, fabric::Flavor::Quilt, game).await,
        Loader::Forge => forge::versions(http, forge::Flavor::Forge, game).await,
        Loader::NeoForge => forge::versions(http, forge::Flavor::NeoForge, game).await,
    }
}

/// Chọn bản loader mặc định: bản ổn định mới nhất, không có thì bản mới nhất.
pub fn pick_default(list: &[LoaderVersion]) -> Option<String> {
    list.iter().find(|v| v.stable).or_else(|| list.first()).map(|v| v.version.clone())
}
