//! Lõi launcher dùng chung cho LunaClient và TachyonClient.
//!
//! Crate này không phụ thuộc giao diện: mọi thao tác (tải game, Java, loader,
//! tài khoản, mod, quét mod độc hại, server cài sẵn) đều nằm ở đây để app Tauri
//! chỉ việc gọi lại và chuyển tiến độ lên giao diện.

pub mod anticheat;
pub mod assets;
pub mod auth;
pub mod brand;
pub mod content;
pub mod cosmetic_preview;
pub mod cosmetics;
pub mod discord;
pub mod download;
pub mod error;
pub mod horizon;
pub mod http;
pub mod import;
pub mod ingame;
pub mod install;
pub mod instances;
pub mod java;
pub mod launch;
pub mod libraries;
pub mod loaders;
pub mod luna_account;
pub mod maven;
pub mod modguard;
pub mod mojang;
pub mod news;
pub mod paths;
pub mod rules;
pub mod scanner;
pub mod servers;
pub mod settings;

use std::sync::Arc;

use tokio::sync::{Mutex, RwLock};

pub use error::{Error, Result};

use crate::{auth::store::AccountStore, brand::BrandConfig, mojang::VersionManifest, paths::Paths, settings::Settings};

/// Tên + phiên bản launcher, truyền vào game qua `${launcher_name}` và dùng làm User-Agent.
pub const LAUNCHER_NAME: &str = "LunaClient";
pub const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Trạng thái dùng chung của launcher. Bọc trong `Arc` để chia cho các tác vụ nền.
pub struct Core {
    pub paths: Paths,
    pub http: reqwest::Client,
    pub brand: BrandConfig,
    pub settings: RwLock<Settings>,
    pub accounts: Mutex<AccountStore>,
    manifest: Mutex<Option<VersionManifest>>,
}

impl Core {
    /// Khởi tạo lõi: tạo thư mục dữ liệu, đọc cài đặt và tài khoản đã lưu.
    pub async fn new(paths: Paths, brand: BrandConfig) -> Result<Arc<Self>> {
        paths.ensure_dirs().await?;
        auth::secret::set_key_dir(&paths.root);
        // Chế độ Arcana đã gỡ (28/11/2026): xoá bộ ảnh riêng từng tải về máy chủ client (nếu còn).
        let legacy_arcana = paths.root.join("arcana");
        if tokio::fs::metadata(&legacy_arcana).await.is_ok() {
            match tokio::fs::remove_dir_all(&legacy_arcana).await {
                Ok(()) => log::info!("Đã xoá bộ ảnh Arcana cũ ở {}", legacy_arcana.display()),
                Err(e) => log::warn!("Không xoá được bộ ảnh Arcana cũ ({}): {e}", legacy_arcana.display()),
            }
        }
        let settings = Settings::load(&paths.settings_file()).await;
        let accounts = AccountStore::load(&paths.accounts_file()).await;
        Ok(Arc::new(Self {
            http: http::client()?,
            paths,
            brand,
            settings: RwLock::new(settings),
            accounts: Mutex::new(accounts),
            manifest: Mutex::new(None),
        }))
    }

    /// Danh sách phiên bản Minecraft. Lấy từ Mojang một lần mỗi lần mở launcher;
    /// khi mất mạng thì dùng bản đã lưu lần trước.
    pub async fn version_manifest(&self) -> Result<VersionManifest> {
        let mut guard = self.manifest.lock().await;
        if let Some(m) = guard.as_ref() {
            return Ok(m.clone());
        }
        let m = mojang::fetch_manifest(&self.http, &self.paths).await?;
        *guard = Some(m.clone());
        Ok(m)
    }

    pub async fn save_settings(&self) -> Result<()> {
        let s = self.settings.read().await.clone();
        s.save(&self.paths.settings_file()).await
    }

    /// Khoá API CurseForge: ưu tiên khoá người dùng nhập trong Cài đặt,
    /// sau đó tới khoá nhúng lúc build (biến môi trường `LUNA_CURSEFORGE_KEY`).
    /// Cách gọi CurseForge: khoá riêng (nếu có) hoặc proxy của launcher.
    pub async fn curseforge(&self) -> Option<content::curseforge::Access> {
        if let Some(key) = self.curseforge_key().await {
            return Some(content::curseforge::Access::direct(key));
        }
        let proxy = self.brand.curseforge_proxy.trim();
        (!proxy.is_empty()).then(|| content::curseforge::Access::proxy(proxy))
    }

    /// CurseForge dùng được không (khoá riêng, hoặc proxy đã có khoá). Giao diện ẩn nguồn CurseForge khi `false`.
    pub async fn curseforge_available(&self) -> bool {
        if self.curseforge_key().await.is_some() {
            return true;
        }
        let proxy = self.brand.curseforge_proxy.trim();
        !proxy.is_empty() && content::curseforge::proxy_ready(&self.http, proxy).await
    }

    pub async fn curseforge_key(&self) -> Option<String> {
        let from_settings = self.settings.read().await.curseforge_key.clone();
        from_settings
            .filter(|k| !k.trim().is_empty())
            .or_else(|| option_env!("LUNA_CURSEFORGE_KEY").map(str::to_owned))
            .filter(|k| !k.trim().is_empty())
    }
}
