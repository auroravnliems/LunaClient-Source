//! Tài khoản LunaClient phía launcher (tuỳ chọn): đăng nhập Discord qua dịch vụ huy hiệu, gắn tài khoản Minecraft.
//! Máy chủ: `services/badge-api/src/account.rs` (đọc đầu tệp đó để hiểu luồng). Không đăng nhập vẫn chơi bình thường.
//!
//! Token phiên lưu ở `luna-account.json`, mã hoá bằng `auth::secret` (DPAPI trên Windows) như token Microsoft.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    Core, Error, Result,
    auth::AccountKind,
    auth::secret,
    paths::write_atomic,
};

const JOIN: &str = "https://sessionserver.mojang.com/session/minecraft/join";
/// Chờ người chơi bấm Đồng ý trên Discord tối đa 5 phút.
const LOGIN_WAIT: Duration = Duration::from_secs(300);
const POLL_EVERY: Duration = Duration::from_secs(2);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LinkedMc {
    pub uuid: String,
    pub name: String,
}

/// Tài khoản LunaClient như máy chủ trả về (`AccountView` của badge-api).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LunaAccount {
    pub id: i64,
    pub discord_id: String,
    pub name: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub plus: bool,
    #[serde(default)]
    pub plus_until: Option<i64>,
    #[serde(default)]
    pub links: Vec<LinkedMc>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LunaAccountState {
    /// Bản launcher có dịch vụ tài khoản (badge_api trong brands.json) và máy chủ đã bật đăng nhập Discord.
    pub available: bool,
    pub account: Option<LunaAccount>,
    /// Tài khoản Minecraft đang chọn đã gắn vào tài khoản LunaClient chưa (None = chưa đăng nhập / không phải Microsoft).
    pub current_linked: Option<bool>,
    /// Tài khoản Minecraft đang chọn là Microsoft (mới gắn được — offline không chứng minh được quyền sở hữu).
    pub current_is_microsoft: bool,
}

/// Vé đăng nhập: launcher mở `url`, rồi chờ bằng `id` + `verifier` (verifier không bao giờ rời máy).
#[derive(Clone, Debug)]
pub struct LoginTicket {
    pub id: String,
    pub url: String,
    verifier: String,
}

#[derive(Serialize, Deserialize, Default)]
struct Saved {
    token: Option<String>,
    account: Option<LunaAccount>,
}

#[derive(Deserialize)]
struct StartRes {
    id: String,
    url: String,
}

#[derive(Deserialize)]
struct PollRes {
    token: String,
    account: LunaAccount,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Challenge {
    server_id: String,
}

pub fn norm_uuid(s: &str) -> String {
    s.chars().filter(|c| *c != '-').collect::<String>().to_ascii_lowercase()
}

fn random_verifier() -> String {
    format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

impl Core {
    fn account_api(&self) -> Option<String> {
        let base = self.brand.ingame.badge_api.trim().trim_end_matches('/');
        (!base.is_empty()).then(|| format!("{base}/v1/account"))
    }

    fn account_file(&self) -> std::path::PathBuf {
        self.paths.root.join("luna-account.json")
    }

    async fn load_saved(&self) -> Saved {
        match tokio::fs::read(self.account_file()).await {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_default(),
            Err(_) => Saved::default(),
        }
    }

    async fn store_saved(&self, token: Option<&str>, account: Option<&LunaAccount>) -> Result<()> {
        let saved = Saved { token: token.map(secret::seal).transpose()?, account: account.cloned() };
        write_atomic(&self.account_file(), &serde_json::to_vec_pretty(&saved)?).await
    }

    /// Token phiên tài khoản LunaClient (None = chưa đăng nhập) — cosmetics.rs dùng chung.
    pub(crate) async fn luna_token(&self) -> Option<String> {
        self.load_saved().await.token.and_then(|t| secret::open(&t).ok())
    }

    /// (uuid, kind) của tài khoản Minecraft đang chọn.
    async fn selected_mc(&self) -> Option<(String, AccountKind)> {
        let store = self.accounts.lock().await;
        let id = store.selected.clone()?;
        let acc = store.accounts.iter().find(|a| a.id == id)?;
        Some((norm_uuid(&acc.id), acc.kind))
    }

    /// Trạng thái tài khoản LunaClient. `refresh` = hỏi máy chủ (lúc mở launcher / sau khi đổi); không thì dùng bản lưu.
    pub async fn luna_account_state(&self, refresh: bool) -> LunaAccountState {
        let mut available = self.account_api().is_some();
        let saved = self.load_saved().await;
        let mut account = saved.account.clone();
        if let (true, Some(api), Some(token)) = (refresh, self.account_api(), saved.token.and_then(|t| secret::open(&t).ok())) {
            match self.http.get(format!("{api}/me")).bearer_auth(&token).send().await {
                Ok(r) if r.status().is_success() => {
                    if let Ok(a) = r.json::<LunaAccount>().await {
                        let _ = self.store_saved(Some(&token), Some(&a)).await;
                        account = Some(a);
                    }
                }
                // Phiên hết hạn / bị đăng xuất ở máy khác: xoá token, coi như chưa đăng nhập.
                Ok(r) if r.status() == reqwest::StatusCode::UNAUTHORIZED => {
                    let _ = tokio::fs::remove_file(self.account_file()).await;
                    account = None;
                }
                // Mất mạng / máy chủ lỗi: giữ bản lưu.
                _ => {}
            }
        }
        if account.is_none()
            && let Some(api) = self.account_api()
        {
            // Chưa đăng nhập: chỉ hiện nút khi máy chủ đã bật Discord.
            available = match self.http.get(format!("{api}/status")).send().await {
                Ok(r) if r.status().is_success() => {
                    r.json::<serde_json::Value>().await.ok().and_then(|v| v["discord"].as_bool()).unwrap_or(false)
                }
                _ => false,
            };
        }
        let selected = self.selected_mc().await;
        let current_is_microsoft = selected.as_ref().is_some_and(|(_, k)| *k == AccountKind::Microsoft);
        let current_linked = match (&account, &selected) {
            (Some(a), Some((uuid, AccountKind::Microsoft))) => Some(a.links.iter().any(|l| norm_uuid(&l.uuid) == *uuid)),
            _ => None,
        };
        LunaAccountState { available, account, current_linked, current_is_microsoft }
    }

    /// Bước 1 đăng nhập: xin vé + đường dẫn Discord (launcher tự mở trình duyệt).
    pub async fn luna_login_start(&self) -> Result<LoginTicket> {
        let api = self.account_api().ok_or_else(|| Error::msg("Bản launcher này chưa có dịch vụ tài khoản"))?;
        let verifier = random_verifier();
        let hash = hex::encode(Sha256::digest(verifier.as_bytes()));
        let res = self.http.post(format!("{api}/login/start")).json(&serde_json::json!({ "verifierHash": hash })).send().await?;
        match res.status().as_u16() {
            200 => {}
            503 => return Err(Error::msg("Máy chủ chưa bật đăng nhập Discord, thử lại sau")),
            429 => return Err(Error::msg("Thử lại sau một phút (giới hạn số lần)")),
            s => return Err(Error::msg(format!("Dịch vụ tài khoản lỗi ({s})"))),
        }
        let r: StartRes = res.json().await?;
        Ok(LoginTicket { id: r.id, url: r.url, verifier })
    }

    /// Bước 2: chờ người chơi đồng ý trên Discord (hỏi lại mỗi 2 giây, tối đa 5 phút). `cancelled()` = true thì dừng.
    pub async fn luna_login_wait(&self, ticket: &LoginTicket, cancelled: impl Fn() -> bool) -> Result<LunaAccount> {
        let api = self.account_api().ok_or_else(|| Error::msg("Bản launcher này chưa có dịch vụ tài khoản"))?;
        let deadline = tokio::time::Instant::now() + LOGIN_WAIT;
        loop {
            if cancelled() {
                return Err(Error::msg("Đã huỷ đăng nhập"));
            }
            if tokio::time::Instant::now() > deadline {
                return Err(Error::msg("Hết thời gian chờ Discord (5 phút), hãy thử lại"));
            }
            tokio::time::sleep(POLL_EVERY).await;
            let res = self
                .http
                .post(format!("{api}/login/poll"))
                .json(&serde_json::json!({ "id": ticket.id, "verifier": ticket.verifier }))
                .send()
                .await;
            let Ok(res) = res else { continue }; // mạng chập chờn: hỏi lại
            match res.status().as_u16() {
                202 | 429 => continue,
                200 => {
                    let r: PollRes = res.json().await?;
                    self.store_saved(Some(&r.token), Some(&r.account)).await?;
                    return Ok(r.account);
                }
                401 => {
                    let reason = res.text().await.unwrap_or_default();
                    return Err(Error::msg(if reason == "denied" {
                        "Bạn đã huỷ trên Discord"
                    } else {
                        "Discord không xác nhận được, hãy thử lại"
                    }));
                }
                410 => return Err(Error::msg("Phiên đăng nhập đã hết hạn, hãy thử lại")),
                s => return Err(Error::msg(format!("Dịch vụ tài khoản lỗi ({s})"))),
            }
        }
    }

    pub async fn luna_logout(&self) -> Result<()> {
        if let (Some(api), Some(token)) = (self.account_api(), self.luna_token().await) {
            let _ = self.http.post(format!("{api}/logout")).bearer_auth(token).send().await;
        }
        match tokio::fs::remove_file(self.account_file()).await {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// Gắn tài khoản Minecraft Microsoft đang chọn: chứng minh quyền sở hữu qua Mojang (`join` → máy chủ hỏi `hasJoined`).
    pub async fn luna_link_current(&self) -> Result<LunaAccount> {
        let api = self.account_api().ok_or_else(|| Error::msg("Bản launcher này chưa có dịch vụ tài khoản"))?;
        let token = self.luna_token().await.ok_or_else(|| Error::msg("Hãy đăng nhập tài khoản LunaClient trước"))?;
        let (uuid, kind) = self.selected_mc().await.ok_or_else(|| Error::msg("Hãy chọn một tài khoản Minecraft"))?;
        if kind != AccountKind::Microsoft {
            return Err(Error::msg("Chỉ gắn được tài khoản Microsoft (tài khoản offline không chứng minh được là của bạn)"));
        }
        let auth = self.launch_auth().await?;
        if norm_uuid(&auth.uuid) != uuid {
            return Err(Error::msg("Tài khoản đã đổi trong lúc gắn, thử lại"));
        }
        let res = self
            .http
            .post(format!("{api}/link/challenge"))
            .bearer_auth(&token)
            .json(&serde_json::json!({ "uuid": uuid }))
            .send()
            .await?;
        match res.status().as_u16() {
            200 => {}
            401 => return Err(Error::msg("Phiên LunaClient đã hết hạn, hãy đăng nhập lại")),
            429 => return Err(Error::msg("Thử lại sau một phút (giới hạn số lần)")),
            s => return Err(Error::msg(format!("Dịch vụ tài khoản lỗi ({s})"))),
        }
        let challenge: Challenge = res.json().await?;
        let join = self
            .http
            .post(JOIN)
            .json(&serde_json::json!({
                "accessToken": auth.access_token,
                "selectedProfile": uuid,
                "serverId": challenge.server_id,
            }))
            .send()
            .await?;
        if !join.status().is_success() {
            return Err(Error::msg(format!(
                "Mojang từ chối xác minh ({}). Đăng nhập lại tài khoản Microsoft rồi thử lại",
                join.status().as_u16()
            )));
        }
        let res = self
            .http
            .post(format!("{api}/link"))
            .bearer_auth(&token)
            .json(&serde_json::json!({ "name": auth.name, "serverId": challenge.server_id }))
            .send()
            .await?;
        match res.status().as_u16() {
            200 => {}
            409 => return Err(Error::msg("Tài khoản LunaClient đã gắn tối đa 10 tài khoản Minecraft")),
            401 | 403 => return Err(Error::msg("Xác minh tài khoản Minecraft không thành công, thử lại")),
            s => return Err(Error::msg(format!("Dịch vụ tài khoản lỗi ({s})"))),
        }
        let account: LunaAccount = res.json().await?;
        self.store_saved(Some(&token), Some(&account)).await?;
        Ok(account)
    }

    pub async fn luna_unlink(&self, uuid: &str) -> Result<LunaAccount> {
        let api = self.account_api().ok_or_else(|| Error::msg("Bản launcher này chưa có dịch vụ tài khoản"))?;
        let token = self.luna_token().await.ok_or_else(|| Error::msg("Hãy đăng nhập tài khoản LunaClient trước"))?;
        let res = self
            .http
            .post(format!("{api}/unlink"))
            .bearer_auth(&token)
            .json(&serde_json::json!({ "uuid": norm_uuid(uuid) }))
            .send()
            .await?;
        if !res.status().is_success() {
            return Err(Error::msg(format!("Dịch vụ tài khoản lỗi ({})", res.status().as_u16())));
        }
        let account: LunaAccount = res.json().await?;
        self.store_saved(Some(&token), Some(&account)).await?;
        Ok(account)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifier_is_64_hex_and_unique() {
        let a = random_verifier();
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, random_verifier());
    }

    #[test]
    fn parses_server_account_view() {
        let a: LunaAccount = serde_json::from_str(
            r#"{"id":3,"discordId":"42","name":"Luna","avatarUrl":null,"plus":true,"plusUntil":1900000000,
                "links":[{"uuid":"b50ad385829d3141a2167e7d7539ba7f","name":"Steve"}]}"#,
        )
        .unwrap();
        assert!(a.plus);
        assert_eq!(a.links[0].name, "Steve");
        assert_eq!(norm_uuid("B50AD385-829D-3141-A216-7E7D7539BA7F"), "b50ad385829d3141a2167e7d7539ba7f");
    }
}
