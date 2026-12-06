//! Instance = một bản cài game riêng (phiên bản + loader + thư mục mods/saves riêng).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    Error, Result,
    paths::{Paths, write_atomic},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    Vanilla,
    Fabric,
    Quilt,
    Forge,
    NeoForge,
    /// Horizon: Minecraft Java 26.3 viết lại bằng Rust (không phải JVM, không dùng mod Java).
    Horizon,
}

impl Loader {
    /// Tên loader theo Modrinth (`None` với vanilla).
    pub fn modrinth(self) -> Option<&'static str> {
        match self {
            Loader::Vanilla | Loader::Horizon => None,
            Loader::Fabric => Some("fabric"),
            Loader::Quilt => Some("quilt"),
            Loader::Forge => Some("forge"),
            Loader::NeoForge => Some("neoforge"),
        }
    }

    /// `modLoaderType` của CurseForge.
    pub fn curseforge(self) -> Option<u32> {
        match self {
            Loader::Vanilla | Loader::Horizon => None,
            Loader::Forge => Some(1),
            Loader::Fabric => Some(4),
            Loader::Quilt => Some(5),
            Loader::NeoForge => Some(6),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Loader::Vanilla => "Vanilla",
            Loader::Fabric => "Fabric",
            Loader::Quilt => "Quilt",
            Loader::Forge => "Forge",
            Loader::NeoForge => "NeoForge",
            Loader::Horizon => "Horizon",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub game_version: String,
    pub loader: Loader,
    #[serde(default)]
    pub loader_version: Option<String>,
    /// Id file version JSON đã cài (ví dụ `fabric-loader-0.16.9-1.21.1`); trống nghĩa là chưa cài loader.
    #[serde(default)]
    pub version_id: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub last_played: Option<DateTime<Utc>>,
    #[serde(default)]
    pub play_time_secs: u64,
    #[serde(default)]
    pub memory_mb: Option<u32>,
    #[serde(default)]
    pub java_path: Option<String>,
    #[serde(default)]
    pub jvm_args: Option<String>,
    /// Đã cài gói nội dung cài sẵn chưa (chỉ cài một lần).
    #[serde(default)]
    pub presets_installed: bool,
    /// Gói sẽ cài ở lần bấm Chơi tới (`"fo"` = Fabulously Optimized); cài xong thì về `None`.
    #[serde(default)]
    pub modpack: Option<String>,
    /// Fabulously Optimized đang cài — có thì mỗi lần chơi kiểm tra bản mới (`content::fo`).
    #[serde(default)]
    pub fo: Option<crate::content::fo::FoInstalled>,
    /// Chỉ cho instance Horizon: bật chế độ thử nghiệm vào server cũ hơn 26.3 (`HORIZON_OLDER_SERVERS=1`). Mặc định tắt.
    #[serde(default)]
    pub horizon_older_servers: bool,
}

/// Id chỉ gồm chữ thường, số, `-`, `_` để không thể thoát ra ngoài thư mục instances.
pub fn validate_id(id: &str) -> Result<()> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if ok { Ok(()) } else { Err(Error::msg(format!("Id instance không hợp lệ: {id}"))) }
}

fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
        if s.len() >= 32 {
            break;
        }
    }
    let s = s.trim_end_matches('-').to_owned();
    if s.is_empty() { "instance".into() } else { s }
}

pub async fn list(paths: &Paths) -> Vec<Instance> {
    let mut out = Vec::new();
    let Ok(mut rd) = tokio::fs::read_dir(paths.instances_dir()).await else { return out };
    while let Ok(Some(entry)) = rd.next_entry().await {
        let file = entry.path().join("instance.json");
        let Ok(bytes) = tokio::fs::read(&file).await else { continue };
        match serde_json::from_slice::<Instance>(&bytes) {
            Ok(i) => out.push(i),
            Err(e) => log::warn!("Bỏ qua {}: {e}", file.display()),
        }
    }
    out.sort_by(|a, b| b.last_played.cmp(&a.last_played).then(b.created_at.cmp(&a.created_at)));
    out
}

pub async fn get(paths: &Paths, id: &str) -> Result<Instance> {
    validate_id(id)?;
    let bytes = tokio::fs::read(paths.instance_dir(id).join("instance.json"))
        .await
        .map_err(|_| Error::msg(format!("Không tìm thấy instance {id}")))?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub async fn save(paths: &Paths, inst: &Instance) -> Result<()> {
    validate_id(&inst.id)?;
    write_atomic(&paths.instance_dir(&inst.id).join("instance.json"), &serde_json::to_vec_pretty(inst)?).await
}

pub async fn create(
    paths: &Paths,
    name: &str,
    game_version: &str,
    loader: Loader,
    loader_version: Option<String>,
) -> Result<Instance> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::msg("Tên instance không được để trống"));
    }
    let suffix = &uuid::Uuid::new_v4().simple().to_string()[..6];
    let inst = Instance {
        id: format!("{}-{suffix}", slug(name)),
        name: name.to_owned(),
        game_version: game_version.to_owned(),
        loader,
        loader_version,
        version_id: None,
        created_at: Utc::now(),
        last_played: None,
        play_time_secs: 0,
        memory_mb: None,
        java_path: None,
        jvm_args: None,
        presets_installed: false,
        modpack: None,
        fo: None,
        horizon_older_servers: false,
    };
    let game = paths.game_dir(&inst.id);
    // Horizon đọc mod riêng (.hmod) ở `horizon-mods/`, không có thư mục `mods/` của Java.
    let subs: &[&str] =
        if loader == Loader::Horizon { &["horizon-mods", "resourcepacks", "shaderpacks", "saves"] } else { &["mods", "resourcepacks", "shaderpacks", "saves"] };
    for sub in subs {
        tokio::fs::create_dir_all(game.join(sub)).await?;
    }
    save(paths, &inst).await?;
    Ok(inst)
}

pub async fn delete(paths: &Paths, id: &str) -> Result<()> {
    validate_id(id)?;
    let dir = paths.instance_dir(id);
    if tokio::fs::metadata(dir.join("instance.json")).await.is_err() {
        return Err(Error::msg("Thư mục này không phải instance của launcher"));
    }
    tokio::fs::remove_dir_all(dir).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_and_validation() {
        assert_eq!(slug("Sinh Tồn 1.21!"), "sinh-t-n-1-21");
        assert_eq!(slug("!!!"), "instance");
        assert!(validate_id("sinh-ton-ab12cd").is_ok());
        assert!(validate_id("../etc").is_err());
        assert!(validate_id("A").is_err());
    }
}
