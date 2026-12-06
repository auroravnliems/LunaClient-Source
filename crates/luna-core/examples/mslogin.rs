//! Thử đăng nhập Microsoft thật từ đầu tới cuối (mã thiết bị → Xbox → Minecraft → làm mới token):
//! `cargo run -p luna-core --example mslogin -- [client-id]`
//! Không truyền client-id thì lấy `microsoftClientId` trong branding/brands.json. Không lưu token nào.

use std::sync::{Arc, atomic::AtomicBool};

use luna_core::auth::microsoft;
use luna_core::brand::BrandConfig;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let brand = BrandConfig::embedded().expect("đọc brands.json");
    let client_id =
        args.get(1).filter(|s| !s.trim().is_empty()).cloned().unwrap_or_else(|| brand.microsoft_client_id.clone());
    let kind = if microsoft::is_live_client(&client_id) { "Live (dùng chung)" } else { "Azure" };
    let http = reqwest::Client::new();

    let run = async {
        let code = microsoft::start_device_code(&http, &client_id).await?;
        println!("Client ID {client_id} ({kind})");
        println!("Mở {} và nhập mã: {}", code.verification_uri, code.user_code);
        let tokens = microsoft::poll_device_code(&http, &client_id, &code, Arc::new(AtomicBool::new(false))).await?;
        println!("Microsoft OK (có refresh token: {})", !tokens.refresh_token.is_empty());
        let session = microsoft::minecraft_login(&http, &client_id, &tokens.access_token).await?;
        println!(
            "Minecraft OK: {} ({}), XUID {}",
            session.profile.name,
            session.profile.id,
            microsoft::xuid_from_token(&session.access_token)
        );
        let renewed = microsoft::refresh(&http, &client_id, &tokens.refresh_token).await?;
        let again = microsoft::minecraft_login(&http, &client_id, &renewed.access_token).await?;
        println!("Làm mới token OK: {}", again.profile.name);
        Ok::<_, luna_core::Error>(())
    };
    if let Err(e) = run.await {
        eprintln!("Lỗi: {e}");
        std::process::exit(1);
    }
}
