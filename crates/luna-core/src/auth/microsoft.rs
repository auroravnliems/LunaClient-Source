//! Đăng nhập Microsoft bằng mã thiết bị (device code) → Xbox Live → XSTS → Minecraft.
//!
//! Hai loại Client ID, tự nhận theo dạng chuỗi (xem HANDOFF.md, mục "Đăng nhập Microsoft"):
//! - GUID (`04949106-…`): ứng dụng Azure riêng, cần Mojang duyệt quyền Minecraft API → endpoint `login.microsoftonline.com`.
//! - 16 ký tự hex (`00000000441cc96b`): Client ID dùng chung của Microsoft (Live) đã có quyền sẵn → endpoint `login.live.com`.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Error, Result};

const DEVICE_CODE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const LIVE_DEVICE_CODE_URL: &str = "https://login.live.com/oauth20_connect.srf";
const LIVE_TOKEN_URL: &str = "https://login.live.com/oauth20_token.srf";
const XBL_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
pub const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
const SCOPE: &str = "XboxLive.signin offline_access";
const LIVE_SCOPE: &str = "service::user.auth.xboxlive.com::MBI_SSL";

/// Client ID kiểu Live (16 ký tự hex) thay vì GUID của Azure.
pub fn is_live_client(client_id: &str) -> bool {
    let id = client_id.trim();
    id.len() == 16 && id.chars().all(|c| c.is_ascii_hexdigit())
}

struct Endpoints {
    device_code: &'static str,
    token: &'static str,
    scope: &'static str,
}

fn endpoints(client_id: &str) -> Endpoints {
    if is_live_client(client_id) {
        Endpoints { device_code: LIVE_DEVICE_CODE_URL, token: LIVE_TOKEN_URL, scope: LIVE_SCOPE }
    } else {
        Endpoints { device_code: DEVICE_CODE_URL, token: TOKEN_URL, scope: SCOPE }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCode {
    pub user_code: String,
    #[serde(skip_serializing)]
    pub device_code: String,
    pub verification_uri: String,
    /// Trang đăng nhập đã điền sẵn mã: người chơi chỉ cần chọn tài khoản.
    pub login_url: String,
    /// Mã QR (SVG) của `login_url` để đăng nhập bằng điện thoại.
    pub qr_svg: String,
    pub expires_in: u64,
    pub interval: u64,
}

/// `microsoft.com/link` chuyển sang `login.live.com/oauth20_remoteconnect.srf` và giữ tham số `otc` (mã điền sẵn).
fn prefilled_login_url(verification_uri: &str, user_code: &str) -> String {
    if verification_uri.contains("microsoft.com/link") && !verification_uri.contains('?') {
        format!("{verification_uri}?otc={user_code}")
    } else {
        verification_uri.to_owned()
    }
}

fn qr_svg(text: &str) -> String {
    use qrcode::render::svg;
    qrcode::QrCode::new(text.as_bytes())
        .map(|qr| {
            qr.render::<svg::Color>()
                .quiet_zone(true)
                .dark_color(svg::Color("#000000"))
                .light_color(svg::Color("#ffffff"))
                .build()
        })
        .unwrap_or_default()
}

#[derive(Debug, Clone)]
pub struct MsTokens {
    pub access_token: String,
    pub refresh_token: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub skins: Vec<ProfileSkin>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProfileSkin {
    pub state: String,
    pub url: String,
    #[serde(default)]
    pub variant: String,
}

impl Profile {
    pub fn active_skin(&self) -> Option<&ProfileSkin> {
        self.skins.iter().find(|s| s.state == "ACTIVE")
    }
}

#[derive(Debug, Clone)]
pub struct McSession {
    pub access_token: String,
    pub expires_at: i64,
    pub profile: Profile,
}

fn require_client_id(client_id: &str) -> Result<()> {
    if client_id.trim().is_empty() {
        return Err(Error::Auth(
            "Launcher chưa được cấu hình Client ID Microsoft (microsoftClientId trong branding/brands.json).".into(),
        ));
    }
    Ok(())
}

pub async fn start_device_code(http: &reqwest::Client, client_id: &str) -> Result<DeviceCode> {
    require_client_id(client_id)?;
    let ep = endpoints(client_id);
    let mut form = vec![("client_id", client_id), ("scope", ep.scope)];
    if is_live_client(client_id) {
        form.push(("response_type", "device_code"));
    }
    let res: Value = http.post(ep.device_code).form(&form).send().await?.json().await?;
    if let Some(err) = res["error_description"].as_str() {
        return Err(Error::Auth(azure_hint(err)));
    }
    let user_code = res["user_code"].as_str().unwrap_or_default().to_owned();
    let verification_uri = res["verification_uri"].as_str().unwrap_or("https://www.microsoft.com/link").to_owned();
    let login_url = prefilled_login_url(&verification_uri, &user_code);
    Ok(DeviceCode {
        device_code: res["device_code"].as_str().unwrap_or_default().to_owned(),
        qr_svg: qr_svg(&login_url),
        login_url,
        user_code,
        verification_uri,
        expires_in: res["expires_in"].as_u64().unwrap_or(900),
        interval: res["interval"].as_u64().unwrap_or(5),
    })
}

/// Đổi lỗi AADSTS hay gặp khi cấu hình ứng dụng Azure sai thành hướng dẫn sửa cụ thể.
fn azure_hint(desc: &str) -> String {
    let fix = if desc.contains("AADSTS7000218") || desc.contains("AADSTS70002") {
        "Bật \"Allow public client flows\" = Yes trong Azure (App registrations → Authentication)."
    } else if desc.contains("AADSTS700016") || desc.contains("AADSTS90002") {
        "Client ID sai hoặc ứng dụng không cho tài khoản Microsoft cá nhân (chọn loại \"Personal Microsoft accounts\")."
    } else if desc.contains("AADSTS50059") || desc.contains("AADSTS900144") {
        "Thiếu Client ID trong yêu cầu đăng nhập."
    } else if desc.contains("AADSTS70000")
        || desc.contains("user interaction is required")
        || desc.contains("could not be authenticated")
    {
        // Người chơi báo 04/11/2026: Microsoft từ chối cấp quyền ở bước cuối (invalid_grant / interaction_required).
        "Microsoft chưa cho tài khoản này đăng nhập: bấm Thêm tài khoản Microsoft lại, đăng nhập ĐÚNG tài khoản có \
         Minecraft và bấm Chấp nhận khi được hỏi quyền. Nếu vẫn lỗi: đăng nhập một lần ở minecraft.net hoặc xbox.com, \
         tài khoản dưới 18 tuổi cần phụ huynh cho phép chơi online (account.microsoft.com/family)."
    } else {
        return desc.lines().next().unwrap_or(desc).to_owned();
    };
    // Kèm mã AADSTS (nếu có) để tra cứu; không kèm nguyên câu tiếng Anh.
    match desc.split(':').next().filter(|c| c.trim_start().starts_with("AADSTS")) {
        Some(code) => format!("{fix} ({})", code.trim()),
        None => fix.to_owned(),
    }
}

fn tokens_from(res: &Value) -> Result<MsTokens> {
    Ok(MsTokens {
        access_token: res["access_token"]
            .as_str()
            .ok_or_else(|| Error::Auth("Microsoft không trả về access token".into()))?
            .to_owned(),
        refresh_token: res["refresh_token"].as_str().unwrap_or_default().to_owned(),
    })
}

/// Chờ người dùng nhập mã trên trình duyệt. `cancel` = true thì dừng.
pub async fn poll_device_code(
    http: &reqwest::Client,
    client_id: &str,
    code: &DeviceCode,
    cancel: Arc<AtomicBool>,
) -> Result<MsTokens> {
    let token_url = endpoints(client_id).token;
    let deadline = Instant::now() + Duration::from_secs(code.expires_in);
    let mut interval = code.interval.max(1);
    loop {
        tokio::time::sleep(Duration::from_secs(interval)).await;
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Auth("Đã huỷ đăng nhập".into()));
        }
        if Instant::now() > deadline {
            return Err(Error::Auth("Mã đăng nhập đã hết hạn, hãy thử lại".into()));
        }
        let res: Value = http
            .post(token_url)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", client_id),
                ("device_code", code.device_code.as_str()),
            ])
            .send()
            .await?
            .json()
            .await?;
        match res["error"].as_str() {
            None => return tokens_from(&res),
            Some("authorization_pending") => {}
            Some("slow_down") => interval += 5,
            Some("authorization_declined") => return Err(Error::Auth("Bạn đã từ chối cấp quyền".into())),
            Some("expired_token") => return Err(Error::Auth("Mã đăng nhập đã hết hạn, hãy thử lại".into())),
            Some(other) => {
                return Err(Error::Auth(azure_hint(res["error_description"].as_str().unwrap_or(other))));
            }
        }
    }
}

pub async fn refresh(http: &reqwest::Client, client_id: &str, refresh_token: &str) -> Result<MsTokens> {
    require_client_id(client_id)?;
    let ep = endpoints(client_id);
    let res: Value = http
        .post(ep.token)
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", refresh_token),
            ("scope", ep.scope),
        ])
        .send()
        .await?
        .json()
        .await?;
    if res.get("error").is_some() {
        return Err(Error::Auth("Phiên đăng nhập Microsoft đã hết hạn, hãy đăng nhập lại".into()));
    }
    let mut t = tokens_from(&res)?;
    if t.refresh_token.is_empty() {
        t.refresh_token = refresh_token.to_owned();
    }
    Ok(t)
}

fn xsts_error(code: u64) -> String {
    match code {
        2148916233 => "Tài khoản Microsoft này chưa có hồ sơ Xbox. Hãy đăng nhập xbox.com một lần để tạo.".into(),
        2148916235 => "Xbox Live không khả dụng ở quốc gia của tài khoản này.".into(),
        2148916236 | 2148916237 => "Tài khoản cần xác minh tuổi trên trang Xbox trước.".into(),
        2148916238 => "Tài khoản dưới 18 tuổi cần được thêm vào nhóm gia đình Microsoft.".into(),
        other => format!("Xbox từ chối đăng nhập (mã {other})"),
    }
}

/// Chuỗi Xbox Live → XSTS → Minecraft, rồi lấy hồ sơ nhân vật.
/// `client_id` chỉ để biết token đến từ Azure (`d=`) hay Live (`t=`).
pub async fn minecraft_login(http: &reqwest::Client, client_id: &str, ms_access_token: &str) -> Result<McSession> {
    let rps_prefix = if is_live_client(client_id) { "t" } else { "d" };
    let xbl: Value = http
        .post(XBL_URL)
        .json(&json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("{rps_prefix}={ms_access_token}"),
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        }))
        .send()
        .await?
        .error_for_status()
        .map_err(|e| Error::Auth(format!("Xbox Live: {e}")))?
        .json()
        .await?;
    let xbl_token = xbl["Token"].as_str().ok_or_else(|| Error::Auth("Xbox Live không trả về token".into()))?;

    let xsts_res = http
        .post(XSTS_URL)
        .json(&json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl_token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT",
        }))
        .send()
        .await?;
    let status = xsts_res.status();
    let xsts: Value = xsts_res.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        return Err(Error::Auth(xsts_error(xsts["XErr"].as_u64().unwrap_or(0))));
    }
    let xsts_token = xsts["Token"].as_str().ok_or_else(|| Error::Auth("XSTS không trả về token".into()))?;
    let uhs =
        xsts["DisplayClaims"]["xui"][0]["uhs"].as_str().ok_or_else(|| Error::Auth("XSTS thiếu userhash".into()))?;

    let mc_res = http
        .post(MC_LOGIN_URL)
        .json(&json!({ "identityToken": format!("XBL3.0 x={uhs};{xsts_token}") }))
        .send()
        .await?;
    if mc_res.status().as_u16() == 403 {
        return Err(Error::Auth(
            "Mojang chưa cấp quyền Minecraft API cho Client ID này (cần gửi đơn duyệt ứng dụng).".into(),
        ));
    }
    let mc: Value = mc_res.error_for_status().map_err(|e| Error::Auth(format!("Minecraft: {e}")))?.json().await?;
    let access_token =
        mc["access_token"].as_str().ok_or_else(|| Error::Auth("Minecraft không trả về token".into()))?.to_owned();
    let expires_at = chrono::Utc::now().timestamp() + mc["expires_in"].as_i64().unwrap_or(86_400);

    let profile = fetch_profile(http, &access_token).await?;
    Ok(McSession { access_token, expires_at, profile })
}

/// XUID (mã người dùng Xbox) nằm trong phần thân JWT của token Minecraft; game dùng nó cho telemetry/Realms.
/// Không đọc được thì trả "0" như launcher chính chủ khi thiếu.
pub fn xuid_from_token(mc_token: &str) -> String {
    use base64::Engine;
    mc_token
        .split('.')
        .nth(1)
        .and_then(|body| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(body.trim_end_matches('=')).ok())
        .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
        .and_then(|claims| match &claims["xuid"] {
            Value::String(s) if s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty() => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .unwrap_or_else(|| "0".into())
}

pub async fn fetch_profile(http: &reqwest::Client, mc_token: &str) -> Result<Profile> {
    let res = http.get(MC_PROFILE_URL).bearer_auth(mc_token).send().await?;
    if res.status().as_u16() == 404 {
        return Err(Error::Auth(
            "Tài khoản này chưa sở hữu Minecraft Java Edition (hoặc chưa đặt tên nhân vật).".into(),
        ));
    }
    Ok(res.error_for_status().map_err(|e| Error::Auth(format!("Hồ sơ Minecraft: {e}")))?.json().await?)
}

/// Đổi kiểu dáng (classic/slim) mà vẫn giữ skin đang dùng.
pub async fn set_skin_variant(http: &reqwest::Client, mc_token: &str, skin_url: &str, variant: &str) -> Result<()> {
    http.post(format!("{MC_PROFILE_URL}/skins"))
        .bearer_auth(mc_token)
        .json(&json!({ "variant": variant, "url": skin_url }))
        .send()
        .await?
        .error_for_status()
        .map_err(|e| Error::msg(format!("Không đổi được kiểu skin: {e}")))?;
    Ok(())
}

/// Tải skin PNG mới lên tài khoản Microsoft.
pub async fn upload_skin(http: &reqwest::Client, mc_token: &str, png: Vec<u8>, variant: &str) -> Result<()> {
    let part = reqwest::multipart::Part::bytes(png)
        .file_name("skin.png")
        .mime_str("image/png")
        .map_err(|e| Error::msg(e.to_string()))?;
    let form = reqwest::multipart::Form::new().text("variant", variant.to_owned()).part("file", part);
    http.post(format!("{MC_PROFILE_URL}/skins"))
        .bearer_auth(mc_token)
        .multipart(form)
        .send()
        .await?
        .error_for_status()
        .map_err(|e| Error::msg(format!("Không tải skin lên được: {e}")))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    #[test]
    fn xuid_tu_jwt() {
        let body = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(br#"{"xuid":"2535412345678901","agg":"Adult"}"#);
        assert_eq!(xuid_from_token(&format!("eyJhbGciOiJIUzI1NiJ9.{body}.sig")), "2535412345678901");
        assert_eq!(xuid_from_token("khong-phai-jwt"), "0");
    }

    #[test]
    fn nhan_loai_client_id() {
        assert!(is_live_client("00000000441cc96b"));
        assert!(!is_live_client("04949106-8e55-4ad9-adab-14f07a50bda0"));
        assert!(!is_live_client(""));
    }

    #[test]
    fn loi_can_dang_nhap_lai_co_huong_dan() {
        let msg = azure_hint(
            "The user could not be authenticated or user interaction is required. The user must sign in again and if              needed grant the client application access to the requested scope.",
        );
        assert!(msg.starts_with("Microsoft chưa cho tài khoản này đăng nhập"), "{msg}");
        assert!(azure_hint("AADSTS70000: The request was denied").contains("Chấp nhận"));
    }

    #[test]
    fn link_dien_san_ma() {
        assert_eq!(
            prefilled_login_url("https://www.microsoft.com/link", "K5NBSS37"),
            "https://www.microsoft.com/link?otc=K5NBSS37"
        );
        assert_eq!(prefilled_login_url("https://microsoft.com/devicelogin", "X"), "https://microsoft.com/devicelogin");
        assert!(qr_svg("https://www.microsoft.com/link?otc=K5NBSS37").starts_with("<?xml"));
    }
}
