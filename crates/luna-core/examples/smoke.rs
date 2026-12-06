//! Kiểm thử thật từ đầu đến cuối (cần mạng):
//! `cargo run -p luna-core --example smoke -- <thư-mục-dữ-liệu> <bản-game> <vanilla|fabric|quilt|forge|neoforge> [--launch] [--pack fo]`
//!
//! `--pack fo`: cài Fabulously Optimized bản mới nhất cho bản game (thay cho Sodium), chạy chống gian lận + mod LunaClient,
//! chờ game nạp xong hết mod.
//!
//! Tạo instance, tải đủ game/Java/loader, (Fabric) cài thử Sodium qua Modrinth và quét,
//! ghi servers.dat, rồi với `--launch` thì mở game và tắt ngay khi game đã khởi động xong.

use std::{sync::Arc, time::Duration};

use luna_core::{
    Core, Result,
    auth::{LaunchAuth, offline},
    brand::BrandConfig,
    content::{ContentKind, Source},
    download::ProgressFn,
    instances::{self, Loader},
    launch::{self, LaunchOptions},
    paths::Paths,
    servers,
};
use tokio::io::{AsyncBufReadExt, BufReader};

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("cách dùng: smoke <root> <game> <loader> [--launch]");
        std::process::exit(2);
    }
    let loader = match args[3].as_str() {
        "fabric" => Loader::Fabric,
        "quilt" => Loader::Quilt,
        "forge" => Loader::Forge,
        "neoforge" => Loader::NeoForge,
        _ => Loader::Vanilla,
    };
    let core = Core::new(Paths::new(&args[1]), BrandConfig::embedded()?).await?;
    let progress: ProgressFn = Arc::new(|p| {
        if p.done == p.total || p.done % 400 == 0 {
            eprintln!("  [{}] {}/{}", p.stage, p.done, p.total);
        }
    });

    let t = std::time::Instant::now();
    let mut inst = instances::create(&core.paths, "Smoke", &args[2], loader, None).await?;
    let pack = args.iter().position(|a| a == "--pack").and_then(|i| args.get(i + 1)).cloned();
    if let Some(id) = &pack {
        // Giống launcher: FO cài trước prepare_instance (có thể đổi Fabric Loader).
        let t = std::time::Instant::now();
        inst.modpack = Some(id.clone());
        let r = core.sync_fo(&mut inst, &progress).await?.unwrap_or_default();
        println!(
            "Cài gói {id} ({:?}) sau {:.1}s: {} mục, lỗi {:?}",
            inst.fo.as_ref().map(|f| &f.version_number),
            t.elapsed().as_secs_f32(),
            r.installed.len(),
            r.errors
        );
        let again = core.sync_fo(&mut inst, &progress).await?;
        println!("Chạy lại sync_fo (phải không cài gì): {}", again.is_none());
    }
    let prepared = core.prepare_instance(&mut inst, &progress).await?;
    println!(
        "Chuẩn bị xong sau {:.1}s: {} (loader {:?})",
        t.elapsed().as_secs_f32(),
        prepared.version.id,
        inst.loader_version
    );
    println!("Java: {}", prepared.java.display());

    if pack.is_some() {
        let hits = core.enforce_anticheat(&inst.id).await?;
        println!("Chống gian lận: {} mod bị chặn {:?}", hits.len(), hits);
        let (ui, shade) = {
            let s = core.settings.read().await;
            (s.ui_mode, s.theme_shade)
        };
        println!("Mod LunaClient: {:?}", core.ensure_ingame(&inst, "luna", ui, shade).await);
    } else if loader == Loader::Fabric {
        let r = core.install_content(&inst.id, Source::Modrinth, ContentKind::Mod, "sodium").await?;
        println!(
            "Cài Sodium: installed={:?} warnings={} blocked={} errors={:?}",
            r.installed,
            r.warnings.len(),
            r.blocked.len(),
            r.errors
        );
        for rep in core.scan_instance(&inst.id).await? {
            println!(
                "  quét {} → {:?} (nguồn {:?}, {} phát hiện)",
                rep.file,
                rep.verdict,
                rep.verified_source,
                rep.findings.len()
            );
        }
    }
    servers::sync_servers_dat(&prepared.game_dir, &core.brand.servers).await?;

    let auth = LaunchAuth {
        name: "LunaTest".into(),
        uuid: offline::offline_uuid("LunaTest"),
        access_token: "0".into(),
        xuid: "0".into(),
        user_type: "legacy",
    };
    let opts = LaunchOptions { memory_mb: 2048, ..Default::default() };
    let argv = launch::build_args(&core.paths, &prepared, &auth, &opts)?;
    println!("{} tham số, mainClass = {}", argv.len(), prepared.version.main_class.as_deref().unwrap_or("?"));

    if args.iter().any(|a| a == "--launch") {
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
        let ok = tokio::time::timeout(Duration::from_secs(240), async {
            while let Ok(Some(l)) = lines.next_line().await {
                println!("  [game] {l}");
                // Dòng này xuất hiện khi cửa sổ OpenGL đã tạo xong.
                // Có gói mod thì chờ tới khi âm thanh khởi động (mọi mod đã nạp), tránh báo thành công quá sớm.
                let ready = if pack.is_some() {
                    l.contains("Sound engine started")
                } else {
                    l.contains("Backend library:") || l.contains("LWJGL Version") || l.contains("Sound engine started")
                };
                if ready {
                    return true;
                }
            }
            false
        })
        .await
        .unwrap_or(false);
        let _ = child.kill().await;
        println!("{}", if ok { "GAME ĐÃ KHỞI ĐỘNG ✔" } else { "GAME KHÔNG KHỞI ĐỘNG ĐƯỢC ✘" });
        if !ok {
            std::process::exit(1);
        }
    }
    Ok(())
}
