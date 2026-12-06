//! Fabric và Quilt: lấy profile JSON từ meta server rồi lưu như một phiên bản `inheritsFrom` vanilla.

use serde_json::Value;

use super::LoaderVersion;
use crate::{Error, Result, paths::Paths, paths::write_atomic};

#[derive(Debug, Clone, Copy)]
pub enum Flavor {
    Fabric,
    Quilt,
}

impl Flavor {
    fn meta(self) -> &'static str {
        match self {
            Flavor::Fabric => "https://meta.fabricmc.net/v2",
            Flavor::Quilt => "https://meta.quiltmc.org/v3",
        }
    }
}

pub async fn versions(http: &reqwest::Client, flavor: Flavor, game: &str) -> Result<Vec<LoaderVersion>> {
    let url = format!("{}/versions/loader/{game}", flavor.meta());
    let list: Vec<Value> = crate::http::get_json(http, &url).await?;
    Ok(list
        .iter()
        .filter_map(|e| {
            let l = &e["loader"];
            let version = l["version"].as_str()?.to_owned();
            // Quilt không có cờ `stable`; bản beta ghi rõ trong số phiên bản.
            let stable = l["stable"].as_bool().unwrap_or(!version.contains("beta"));
            Some(LoaderVersion { version, stable })
        })
        .collect())
}

pub async fn install(
    http: &reqwest::Client,
    paths: &Paths,
    flavor: Flavor,
    game: &str,
    loader: &str,
) -> Result<String> {
    let url = format!("{}/versions/loader/{game}/{loader}/profile/json", flavor.meta());
    let profile: Value = crate::http::get_json(http, &url)
        .await
        .map_err(|e| Error::msg(format!("Không lấy được loader {loader} cho Minecraft {game}: {e}")))?;
    let id = profile["id"].as_str().ok_or_else(|| Error::msg("Profile loader không có id"))?.to_owned();
    write_atomic(&paths.version_json(&id), &serde_json::to_vec_pretty(&profile)?).await?;
    Ok(id)
}
