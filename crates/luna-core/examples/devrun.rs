//! Chạy thử mod giao diện trong game (cần mạng):
//! `cargo run -p luna-core --example devrun -- <thư-mục-dữ-liệu> [--join host:port] [--badge http://127.0.0.1:8095] [--cute]`
//! `[--version 26.3]`: thử trên bản game khác (instance "DevRun <bản>"; DevShot kiểm toán mixin lúc khởi động).
//! `[--mode simple|synth80|cute] [--shade dark|light] [--size 854x480]`: chủ đề + cỡ cửa sổ khi chụp giao diện.
//! `[--audit]`: chỉ kiểm toán mixin (lỗi ghi log, không crash) rồi thoát.
//! `[--world]`: không cần server thử — tạo thế giới phẳng chơi đơn rồi chạy các bước chụp trong thế giới (chỉ 1.21.11).
//! `[--name Ten --peer moon|aurora]`: chạy thêm một client "bạn chơi" (instance riêng) chỉ vào server đeo cape và đứng yên,
//! để client chính chụp được cape của người khác (cần `--join` và `--badge` cho cả hai).
//!
//! Dùng lại instance "DevRun" (Fabric 1.21.11), cài mod LunaClient, ghi cấu hình, mở game với
//! `-Dlunaclient.devshot=true` để mod tự chụp màn hình chính / Multiplayer (/ bảng Tab) rồi thoát.

use std::{sync::Arc, time::Duration};

use luna_core::{
    Core, Result,
    auth::{LaunchAuth, offline},
    brand::BrandConfig,
    download::ProgressFn,
    instances::{self, Loader},
    launch::{self, LaunchOptions},
    paths::Paths,
    servers,
};
use tokio::io::{AsyncBufReadExt, BufReader};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let root = args.get(1).expect("cách dùng: devrun <root> [--join host:port] [--badge url] [--cute]");
    let join = arg(&args, "--join");
    let name = arg(&args, "--name").unwrap_or_else(|| "LunaTest".into());
    let peer = arg(&args, "--peer");
    // --version 26.3: thử mod trên bản game khác (instance riêng "DevRun 26.3").
    let version = arg(&args, "--version").unwrap_or_else(|| "1.21.11".into());
    let mut inst_name = if peer.is_some() { format!("DevRun-{name}") } else { "DevRun".to_owned() };
    if version != "1.21.11" {
        inst_name = format!("{inst_name} {version}");
    }
    // --mode simple|synth80|cute (--cute = --mode cute) và --shade dark|light: chủ đề giao diện trong game.
    let ui_mode = match arg(&args, "--mode").as_deref() {
        Some("synth80") => luna_core::settings::UiMode::Synth80,
        Some("cute") => luna_core::settings::UiMode::Cute,
        _ if args.iter().any(|a| a == "--cute") => luna_core::settings::UiMode::Cute,
        _ => luna_core::settings::UiMode::Simple,
    };
    let shade = if arg(&args, "--shade").as_deref() == Some("light") {
        luna_core::settings::ThemeShade::Light
    } else {
        luna_core::settings::ThemeShade::Dark
    };
    let mut brand = BrandConfig::embedded()?;
    if let Some(b) = arg(&args, "--badge") {
        brand.ingame.badge_api = b;
    }
    if brand.ingame.discord_url.is_empty() {
        brand.ingame.discord_url = "https://discord.gg/example".into();
    }
    let core = Core::new(Paths::new(root), brand).await?;

    let mut inst = match instances::list(&core.paths).await.into_iter().find(|i| i.name == inst_name) {
        Some(i) => i,
        None => instances::create(&core.paths, &inst_name, &version, Loader::Fabric, None).await?,
    };
    let progress: ProgressFn = Arc::new(|p| {
        if p.done == p.total && p.total > 1 {
            eprintln!("  [{}] {}/{}", p.stage, p.done, p.total);
        }
    });
    let prepared = core.prepare_instance(&mut inst, &progress).await?;
    println!("Đã cài mod: {}", core.ensure_ingame(&inst, "luna", ui_mode, shade).await?);
    servers::sync_servers_dat(&prepared.game_dir, &core.brand.servers).await?;
    let shots = prepared.game_dir.join("screenshots");
    for f in [
        "lunaclient-title.png", "lunaclient-multiplayer.png", "lunaclient-tab.png", "lunaclient-hud.png", "lunaclient-modmenu.png",
        "lunaclient-overlay.png", "lunaclient-modsettings.png", "lunaclient-hudeditor.png", "lunaclient-zoom.png",
        "lunaclient-freelook.png", "lunaclient-capemenu.png", "lunaclient-cape-moon.png", "lunaclient-cape-aurora.png",
        "lunaclient-cape-front.png", "lunaclient-cape-peer.png",
    ] {
        let _ = tokio::fs::remove_file(shots.join(f)).await;
    }

    let auth = LaunchAuth {
        name: name.clone(),
        uuid: offline::offline_uuid(&name),
        access_token: "0".into(),
        xuid: "0".into(),
        user_type: "legacy",
    };
    let mut jvm = "-Dlunaclient.devshot=true".to_owned();
    // --audit: mixin lỗi không làm crash (ghi log), kiểm toán toàn bộ rồi thoát — xem hết lỗi của một bản game trong một lần chạy.
    if args.iter().any(|a| a == "--audit") {
        jvm.push_str(" -Dmixin.ignoreRequired=true -Dlunaclient.devshot.auditonly=true");
    }
    // --world: thế giới phẳng chơi đơn thay cho server thử (chỉ bản 1.21.11).
    if args.iter().any(|a| a == "--world") {
        jvm.push_str(" -Dlunaclient.devshot.world=true");
    }
    if let Some(j) = &join {
        jvm.push_str(&format!(" -Dlunaclient.devshot.join={j}"));
    }
    if let Some(c) = &peer {
        jvm.push_str(&format!(" -Dlunaclient.devshot.peer={c}"));
    }
    // --size 854x480: cỡ cửa sổ game (mặc định 1280×720) — thử giao diện ở cửa sổ nhỏ.
    let (win_w, win_h) = arg(&args, "--size")
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or((1280, 720));
    let opts = LaunchOptions {
        memory_mb: if peer.is_some() { 2048 } else { 3072 },
        extra_jvm_args: jvm,
        width: Some(win_w),
        height: Some(win_h),
        join_server: None,
    };
    let argv = launch::build_args(&core.paths, &prepared, &auth, &opts)?;
    let mut child = launch::spawn(&prepared, &argv)?;
    let stdout = child.stdout.take().expect("stdout");
    let stderr = child.stderr.take().expect("stderr");
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            eprintln!("  [stderr] {l}");
        }
    });
    let mut lines = BufReader::new(stdout).lines();
    let watch = async {
        while let Ok(Some(l)) = lines.next_line().await {
            let interesting = ["LunaClient", "DevShot", "ERROR", "Mixin", "Exception", "Caused by", "Connecting to"];
            if interesting.iter().any(|k| l.contains(k)) {
                println!("  [game] {l}");
            }
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(480), watch).await;
    let status = tokio::time::timeout(Duration::from_secs(20), child.wait()).await;
    if status.is_err() {
        let _ = child.kill().await;
        println!("Game không tự thoát, đã tắt.");
    }
    println!("Ảnh chụp ở: {}", shots.display());
    Ok(())
}
