use std::path::{Path, PathBuf};

use crate::Result;

/// Bố cục thư mục dữ liệu của launcher (mặc định `%APPDATA%\LunaClient`).
///
/// ```text
/// LunaClient/
///   settings.json, accounts.json
///   versions/ libraries/ assets/   ← file game dùng chung giữa các instance
///   runtimes/<component>/          ← Java do Mojang phát hành
///   natives/<version>/             ← DLL giải nén cho bản cũ
///   instances/<id>/minecraft/      ← thư mục game riêng (mods, saves, servers.dat…)
///   cache/ logs/ quarantine/
/// ```
#[derive(Debug, Clone)]
pub struct Paths {
    pub root: PathBuf,
}

impl Paths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn default_root() -> PathBuf {
        directories::BaseDirs::new()
            .map(|d| d.data_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
            .join("LunaClient")
    }

    pub async fn ensure_dirs(&self) -> Result<()> {
        for d in [
            self.versions_dir(),
            self.libraries_dir(),
            self.assets_dir(),
            self.runtimes_dir(),
            self.instances_dir(),
            self.cache_dir(),
            self.logs_dir(),
            self.quarantine_dir(),
        ] {
            tokio::fs::create_dir_all(d).await?;
        }
        Ok(())
    }

    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }
    pub fn accounts_file(&self) -> PathBuf {
        self.root.join("accounts.json")
    }
    pub fn versions_dir(&self) -> PathBuf {
        self.root.join("versions")
    }
    pub fn version_dir(&self, id: &str) -> PathBuf {
        self.versions_dir().join(id)
    }
    pub fn version_json(&self, id: &str) -> PathBuf {
        self.version_dir(id).join(format!("{id}.json"))
    }
    pub fn version_jar(&self, id: &str) -> PathBuf {
        self.version_dir(id).join(format!("{id}.jar"))
    }
    pub fn libraries_dir(&self) -> PathBuf {
        self.root.join("libraries")
    }
    pub fn assets_dir(&self) -> PathBuf {
        self.root.join("assets")
    }
    pub fn runtimes_dir(&self) -> PathBuf {
        self.root.join("runtimes")
    }
    pub fn natives_dir(&self, version_id: &str) -> PathBuf {
        self.root.join("natives").join(version_id)
    }
    pub fn instances_dir(&self) -> PathBuf {
        self.root.join("instances")
    }
    pub fn instance_dir(&self, id: &str) -> PathBuf {
        self.instances_dir().join(id)
    }
    pub fn game_dir(&self, instance_id: &str) -> PathBuf {
        self.instance_dir(instance_id).join("minecraft")
    }
    pub fn cache_dir(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn quarantine_dir(&self) -> PathBuf {
        self.root.join("quarantine")
    }

    /// Dữ liệu Horizon (game viết lại bằng Rust): bản build, tài nguyên đã chuẩn bị, server jar, trạng thái.
    ///
    /// ```text
    /// horizon/
    ///   state.json              ← bản đang dùng / bản trước / bản đã chạy được
    ///   builds/<phiên bản>/     ← nguyên thư mục giải nén (horizon-client, horizon-prepare, research-lock.json, exporters/)
    ///   prepared/<phiên bản>/   ← tài nguyên horizon-prepare tạo ra, dùng chung mọi instance của bản build đó
    ///   versions/<bản game>/    ← version JSON Mojang đúng bản Horizon đã ghim (research-lock.json)
    ///   server/<bản game>/      ← server.jar của Mojang (chỉ cần cho lần chuẩn bị đầu)
    ///   downloads/              ← file đang tải dở
    /// ```
    pub fn horizon_dir(&self) -> PathBuf {
        self.root.join("horizon")
    }
    pub fn horizon_state_file(&self) -> PathBuf {
        self.horizon_dir().join("state.json")
    }
    pub fn horizon_builds_dir(&self) -> PathBuf {
        self.horizon_dir().join("builds")
    }
    pub fn horizon_build_dir(&self, version: &str) -> PathBuf {
        self.horizon_builds_dir().join(version)
    }
    pub fn horizon_prepared_root(&self) -> PathBuf {
        self.horizon_dir().join("prepared")
    }
    pub fn horizon_prepared_dir(&self, version: &str) -> PathBuf {
        self.horizon_prepared_root().join(version)
    }
    /// Version JSON đã ghim của Horizon (khác file dùng chung `versions/<id>/<id>.json` của launcher).
    pub fn horizon_version_json(&self, minecraft: &str) -> PathBuf {
        self.horizon_dir().join("versions").join(minecraft).join(format!("{minecraft}.json"))
    }
    pub fn horizon_server_jar(&self, minecraft: &str) -> PathBuf {
        self.horizon_dir().join("server").join(minecraft).join("server.jar")
    }
    pub fn horizon_downloads_dir(&self) -> PathBuf {
        self.horizon_dir().join("downloads")
    }
}

pub async fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let tmp = path.with_extension("tmp-luna");
    tokio::fs::write(&tmp, data).await?;
    tokio::fs::rename(&tmp, path).await?;
    Ok(())
}
