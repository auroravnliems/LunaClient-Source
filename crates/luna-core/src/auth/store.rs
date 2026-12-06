//! Lưu tài khoản (`accounts.json`, token đã mã hoá) và các thao tác tài khoản cấp cao.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

use serde::{Deserialize, Serialize};

use super::{
    AccountKind, AccountView, LaunchAuth, SkinModel,
    microsoft::{self, DeviceCode},
    offline, secret,
};
use crate::{Core, Error, Result, paths::write_atomic};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredAccount {
    pub id: String,
    pub name: String,
    pub kind: AccountKind,
    #[serde(default)]
    pub skin_model: SkinModel,
    #[serde(default)]
    pub skin_url: Option<String>,
    /// `MsSecret` dạng JSON đã mã hoá (chỉ tài khoản Microsoft).
    #[serde(default)]
    pub secret: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MsSecret {
    refresh_token: String,
    mc_token: String,
    mc_expires_at: i64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AccountStore {
    pub accounts: Vec<StoredAccount>,
    pub selected: Option<String>,
    /// Đã từng đăng nhập thành công một tài khoản có bản quyền trên máy này.
    pub premium_verified: bool,
    #[serde(skip)]
    path: PathBuf,
}

impl AccountStore {
    pub async fn load(path: &Path) -> Self {
        let mut s: Self = match tokio::fs::read(path).await {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_default(),
            Err(_) => Self::default(),
        };
        s.path = path.to_path_buf();
        s
    }

    pub async fn save(&self) -> Result<()> {
        write_atomic(&self.path, &serde_json::to_vec_pretty(self)?).await?;
        // Linux/macOS: chỉ chủ tài khoản đọc được danh sách tài khoản.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = tokio::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(0o600)).await;
        }
        Ok(())
    }

    pub fn views(&self) -> Vec<AccountView> {
        self.accounts
            .iter()
            .map(|a| AccountView {
                id: a.id.clone(),
                name: a.name.clone(),
                kind: a.kind,
                skin_model: a.skin_model,
                skin_url: a.skin_url.clone(),
                selected: self.selected.as_deref() == Some(a.id.as_str()),
            })
            .collect()
    }

    fn upsert(&mut self, acc: StoredAccount) {
        self.selected = Some(acc.id.clone());
        match self.accounts.iter_mut().find(|a| a.id == acc.id) {
            Some(existing) => *existing = acc,
            None => self.accounts.push(acc),
        }
    }

    fn get_mut(&mut self, id: &str) -> Result<&mut StoredAccount> {
        self.accounts.iter_mut().find(|a| a.id == id).ok_or_else(|| Error::msg("Không tìm thấy tài khoản"))
    }
}

fn seal_secret(s: &MsSecret) -> Result<String> {
    secret::seal(&serde_json::to_string(s)?)
}

fn open_secret(acc: &StoredAccount) -> Result<MsSecret> {
    let sealed = acc.secret.as_deref().ok_or_else(|| Error::Auth("Thiếu token, hãy đăng nhập lại".into()))?;
    Ok(serde_json::from_str(&secret::open(sealed)?)?)
}

impl Core {
    fn ms_client_id(&self) -> &str {
        &self.brand.microsoft_client_id
    }

    pub async fn account_views(&self) -> Vec<AccountView> {
        self.accounts.lock().await.views()
    }

    /// Chỉ đòi xác minh bản quyền khi bản build có bật đăng nhập Microsoft —
    /// chưa có Client ID thì không ai xác minh được, chặn offline sẽ khiến launcher không dùng được.
    pub async fn offline_allowed(&self) -> bool {
        !self.brand.offline_requires_premium
            || self.brand.microsoft_client_id.trim().is_empty()
            || cfg!(debug_assertions)
            || self.accounts.lock().await.premium_verified
    }

    pub async fn add_offline_account(&self, name: &str, model: SkinModel) -> Result<AccountView> {
        let name = name.trim();
        offline::validate_name(name)?;
        if !self.offline_allowed().await {
            return Err(Error::msg(
                "Cần đăng nhập tài khoản Microsoft có bản quyền ít nhất một lần trước khi dùng chế độ offline.",
            ));
        }
        let mut store = self.accounts.lock().await;
        let acc = StoredAccount {
            id: offline::offline_uuid(name),
            name: name.to_owned(),
            kind: AccountKind::Offline,
            skin_model: model,
            skin_url: None,
            secret: None,
        };
        let id = acc.id.clone();
        store.upsert(acc);
        store.save().await?;
        Ok(store.views().into_iter().find(|v| v.id == id).expect("vừa thêm"))
    }

    pub async fn microsoft_begin(&self) -> Result<DeviceCode> {
        microsoft::start_device_code(&self.http, self.ms_client_id()).await
    }

    pub async fn microsoft_finish(&self, code: &DeviceCode, cancel: Arc<AtomicBool>) -> Result<AccountView> {
        let tokens = microsoft::poll_device_code(&self.http, self.ms_client_id(), code, cancel).await?;
        let session = microsoft::minecraft_login(&self.http, self.ms_client_id(), &tokens.access_token).await?;
        let skin = session.profile.active_skin();
        let acc = StoredAccount {
            id: session.profile.id.replace('-', ""),
            name: session.profile.name.clone(),
            kind: AccountKind::Microsoft,
            skin_model: if skin.is_some_and(|s| s.variant.eq_ignore_ascii_case("slim")) {
                SkinModel::Slim
            } else {
                SkinModel::Classic
            },
            skin_url: skin.map(|s| s.url.clone()),
            secret: Some(seal_secret(&MsSecret {
                refresh_token: tokens.refresh_token,
                mc_token: session.access_token,
                mc_expires_at: session.expires_at,
            })?),
        };
        let id = acc.id.clone();
        let mut store = self.accounts.lock().await;
        store.premium_verified = true;
        store.upsert(acc);
        store.save().await?;
        Ok(store.views().into_iter().find(|v| v.id == id).expect("vừa thêm"))
    }

    pub async fn select_account(&self, id: &str) -> Result<()> {
        let mut store = self.accounts.lock().await;
        store.get_mut(id)?;
        store.selected = Some(id.to_owned());
        store.save().await
    }

    pub async fn remove_account(&self, id: &str) -> Result<()> {
        let mut store = self.accounts.lock().await;
        store.accounts.retain(|a| a.id != id);
        if store.selected.as_deref() == Some(id) {
            store.selected = store.accounts.first().map(|a| a.id.clone());
        }
        store.save().await
    }

    /// Token Minecraft còn hạn ít nhất 10 phút; hết thì làm mới cả chuỗi từ refresh token.
    async fn fresh_mc_token(&self, id: &str) -> Result<(String, StoredAccount)> {
        let acc = {
            let store = self.accounts.lock().await;
            store.accounts.iter().find(|a| a.id == id).cloned().ok_or_else(|| Error::msg("Không tìm thấy tài khoản"))?
        };
        let sec = open_secret(&acc)?;
        if sec.mc_expires_at - chrono::Utc::now().timestamp() > 600 {
            return Ok((sec.mc_token, acc));
        }
        let renewed = async {
            let tokens = microsoft::refresh(&self.http, self.ms_client_id(), &sec.refresh_token).await?;
            let session = microsoft::minecraft_login(&self.http, self.ms_client_id(), &tokens.access_token).await?;
            Ok::<_, Error>((tokens, session))
        }
        .await;
        let (tokens, session) = match renewed {
            Ok(v) => v,
            // Mất mạng: vẫn cho vào game bằng token cũ (chơi đơn bình thường; server online sẽ báo phiên hết hạn).
            // Lỗi đăng nhập thật (refresh token bị thu hồi…) thì báo để người chơi đăng nhập lại.
            Err(Error::Http(e)) => {
                log::warn!("Không làm mới được phiên Microsoft của {} (mạng): {e} — dùng token cũ", acc.name);
                return Ok((sec.mc_token, acc));
            }
            Err(e) => return Err(e),
        };
        let mut store = self.accounts.lock().await;
        let stored = store.get_mut(id)?;
        stored.name = session.profile.name.clone();
        stored.skin_url = session.profile.active_skin().map(|s| s.url.clone());
        stored.secret = Some(seal_secret(&MsSecret {
            refresh_token: tokens.refresh_token,
            mc_token: session.access_token.clone(),
            mc_expires_at: session.expires_at,
        })?);
        let updated = stored.clone();
        store.save().await?;
        Ok((session.access_token, updated))
    }

    /// Thông tin đăng nhập cho lần chạy game với tài khoản đang chọn.
    pub async fn launch_auth(&self) -> Result<LaunchAuth> {
        let selected = {
            let store = self.accounts.lock().await;
            let id = store.selected.clone().ok_or_else(|| Error::msg("Hãy thêm hoặc chọn một tài khoản trước"))?;
            store.accounts.iter().find(|a| a.id == id).cloned().ok_or_else(|| Error::msg("Tài khoản đã bị xoá"))?
        };
        match selected.kind {
            AccountKind::Offline => Ok(LaunchAuth {
                name: selected.name.clone(),
                uuid: selected.id.clone(),
                access_token: selected.id.clone(),
                xuid: "0".into(),
                user_type: "legacy",
            }),
            AccountKind::Microsoft => {
                let (token, acc) = self.fresh_mc_token(&selected.id).await?;
                let xuid = microsoft::xuid_from_token(&token);
                Ok(LaunchAuth { name: acc.name, uuid: acc.id, access_token: token, xuid, user_type: "msa" })
            }
        }
    }

    /// Đổi kiểu dáng nam/nữ. Tài khoản Microsoft đổi luôn trên máy chủ Mojang.
    pub async fn set_skin_model(&self, id: &str, model: SkinModel) -> Result<()> {
        let kind_and_url = {
            let store = self.accounts.lock().await;
            let a = store.accounts.iter().find(|a| a.id == id).ok_or_else(|| Error::msg("Không tìm thấy tài khoản"))?;
            (a.kind, a.skin_url.clone())
        };
        if let (AccountKind::Microsoft, Some(url)) = kind_and_url {
            let (token, _) = self.fresh_mc_token(id).await?;
            microsoft::set_skin_variant(&self.http, &token, &url, model.api_name()).await?;
        }
        let mut store = self.accounts.lock().await;
        store.get_mut(id)?.skin_model = model;
        store.save().await
    }

    /// Tải skin PNG mới lên tài khoản Microsoft (64×64 hoặc 64×32).
    pub async fn upload_skin(&self, id: &str, png: Vec<u8>, model: SkinModel) -> Result<()> {
        if png.len() < 24 || &png[..8] != b"\x89PNG\r\n\x1a\n" {
            return Err(Error::msg("File skin phải là ảnh PNG"));
        }
        let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
        let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
        if w != 64 || (h != 64 && h != 32) {
            return Err(Error::msg(format!("Skin phải có kích thước 64×64 hoặc 64×32 (ảnh này {w}×{h})")));
        }
        let (token, _) = self.fresh_mc_token(id).await?;
        microsoft::upload_skin(&self.http, &token, png, model.api_name()).await?;
        let profile = microsoft::fetch_profile(&self.http, &token).await?;
        let mut store = self.accounts.lock().await;
        let acc = store.get_mut(id)?;
        acc.skin_model = model;
        acc.skin_url = profile.active_skin().map(|s| s.url.clone());
        store.save().await
    }
}
