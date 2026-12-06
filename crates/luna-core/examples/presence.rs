//! Thử Discord Rich Presence thật (cần mở app Discord):
//! `cargo run -p luna-core --example presence -- [app-id] [giây]`
//! Không truyền app-id thì lấy `discord.launcherAppId` trong branding/brands.json.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use luna_core::brand::BrandConfig;
use luna_core::discord::{Activity, Channel};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let brand = BrandConfig::embedded().expect("đọc brands.json");
    let app_id = args.get(1).filter(|s| !s.trim().is_empty()).cloned().unwrap_or_else(|| brand.launcher_discord_id("luna"));
    let secs: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(60);
    let Some(ch) = Channel::spawn(&app_id) else {
        eprintln!("Application ID trống hoặc sai: {app_id:?}");
        std::process::exit(1);
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
    ch.set(Some(Activity {
        details: "Trong launcher".into(),
        state: "Thử Rich Presence".into(),
        large_image: brand.discord.large_image.clone(),
        large_text: "LunaClient".into(),
        start: Some(now),
        pid: std::process::id(),
        ..Default::default()
    }));
    println!("Đã gửi hoạt động (app {app_id}, ảnh \"{}\"), giữ {secs} giây — mở hồ sơ Discord để xem.", brand.discord.large_image);
    std::thread::sleep(Duration::from_secs(secs));
}
