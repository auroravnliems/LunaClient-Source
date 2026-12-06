//! Kiểm thử thật Horizon (cần mạng), KHÔNG mở cửa sổ game:
//! `cargo run -p luna-core --example horizon_smoke -- <thư-mục-dữ-liệu-tạm>`
//!
//! Chạy: chặn tài khoản offline → tải + xác minh chữ ký/SHA-256 bản Nightly → `--launch-api` cả hai file →
//! tải file game Mojang 26.3 (không cần đăng nhập) → `horizon-prepare --prepare --complete` → `--check` thoát 0.

use std::{path::Path, sync::Arc, time::Instant};

use luna_core::{
    Core, Result,
    auth::LaunchAuth,
    brand::BrandConfig,
    download::ProgressFn,
    horizon::{self, runner},
    instances::{self, Loader},
    paths::Paths,
};

fn dir_size(p: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else { return 0 };
    rd.flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

fn mb(n: u64) -> String {
    format!("{:.1} MB", n as f64 / 1024.0 / 1024.0)
}

#[tokio::main]
async fn main() -> Result<()> {
    let root = std::env::args().nth(1).unwrap_or_else(|| {
        eprintln!("cách dùng: horizon_smoke <thư-mục-dữ-liệu-tạm>");
        std::process::exit(2);
    });
    let core = Core::new(Paths::new(&root), BrandConfig::embedded()?).await?;
    let last = std::sync::Mutex::new(("".to_owned(), 0u64));
    let progress: ProgressFn = Arc::new(move |p| {
        let mut l = last.lock().unwrap();
        let pct = (p.done * 100).checked_div(p.total).unwrap_or(0);
        // In khi đổi giai đoạn, mỗi 10% hoặc khi có dòng mô tả.
        if l.0 != p.stage || pct / 10 != l.1 / 10 || p.detail.is_some() {
            eprintln!(
                "  [{}] {}/{} ({pct}%){}",
                p.stage,
                p.done,
                p.total,
                p.detail.map(|d| format!(" {d}")).unwrap_or_default()
            );
            *l = (p.stage, pct);
        }
    });

    // 1. Cổng chủ sở hữu.
    let had_data = core.paths.horizon_dir().exists(); // chạy lại trên thư mục cũ thì không kiểm "không ghi gì"
    let mut inst =
        instances::create(&core.paths, "HorizonSmoke", horizon::DEFAULT_MINECRAFT, Loader::Horizon, None).await?;
    let offline = LaunchAuth {
        name: "LunaTest".into(),
        uuid: "00000000000000000000000000000001".into(),
        access_token: "00000000000000000000000000000001".into(),
        xuid: "0".into(),
        user_type: "legacy",
    };
    match core.prepare_horizon(&mut inst, &offline, &progress).await {
        Err(e) => println!("[1] Tài khoản offline bị chặn đúng: {e}"),
        Ok(_) => panic!("tài khoản offline KHÔNG được qua cổng chủ sở hữu"),
    }
    assert!(had_data || !core.paths.horizon_dir().exists(), "cổng chặn phải xảy ra trước khi tải/ghi bất cứ thứ gì");

    // 2. Bản build.
    let t = Instant::now();
    let build = core.horizon_ensure_build(&progress, true).await?;
    println!(
        "[2] Bản build {} ({}), chữ ký {:?}, sha256 {} — {:.1}s, {} trên đĩa",
        build.info.version,
        build.info.title,
        build.info.signature,
        build.info.sha256,
        t.elapsed().as_secs_f32(),
        mb(dir_size(&build.dir))
    );
    // Chạy lại phải dùng bản đã cài, không tải lại.
    let again = core.horizon_ensure_build(&progress, true).await?;
    assert_eq!(again.info.version, build.info.version);

    // 2b. Horizon bản Luna: manifest ghim đúng bản vừa cài; gương (nếu có) cài được Nightly chính thức, vẫn chữ ký Horizon.
    if let Some(m) = core.horizon_luna_manifest(false).await {
        println!("[2b] Manifest Luna ghim {} (fork {})", m.version, m.fork_commit);
        assert_eq!(m.version, build.info.version, "launcher phải dùng đúng bản Nightly đã ghim");
        if let Some(base) = &m.official_mirror {
            let mirror_paths = Paths::new(std::path::Path::new(&root).join("mirror-check"));
            let rel = horizon::release::Release::mirror(&m.title, base)?;
            let (info, _) = horizon::release::install(&core.http, &mirror_paths, &rel, &progress).await?;
            println!("[2b] Cài từ gương {base}: chữ ký {:?}, sha256 {}", info.signature, info.sha256);
            assert_eq!(info.sha256, build.info.sha256);
            let _ = std::fs::remove_dir_all(std::path::Path::new(&root).join("mirror-check"));
        }
    }

    // 3 + 4. --launch-api, file game Mojang, prepare.
    let t = Instant::now();
    let ready = core.horizon_prepare_resources(&build, &progress).await?;
    let took = t.elapsed();
    println!(
        "[3] launch-api: client {} / prepare {} · Minecraft {} · Java {} · schema {} output_version {}",
        ready.client_api.launch_api,
        ready.prepare_api.launch_api,
        ready.prepare_api.minecraft,
        ready.prepare_api.java_major,
        ready.prepare_api.schema,
        ready.prepare_api.output_version
    );
    println!(
        "[4] Chuẩn bị tài nguyên xong sau {:.1}s, thư mục prepared {} ({})",
        took.as_secs_f32(),
        mb(dir_size(&ready.resources)),
        ready.resources.display()
    );

    // 5. --check phải thoát 0, và lần chạy lại không phải chuẩn bị gì.
    let ok = runner::run_check(&build.prepare_exe(), &build.dir, &ready.prepare_api, &ready.resources).await?;
    println!("[5] horizon-prepare --check: {}", if ok { "exit 0 (đủ)" } else { "THIẾU" });
    assert!(ok);
    let t = Instant::now();
    core.horizon_prepare_resources(&build, &progress).await?;
    println!("[5b] Chuẩn bị lần hai (chỉ --check): {:.2}s", t.elapsed().as_secs_f32());

    // 5c. Horizon bản Luna (manifest ký Ed25519; chạy thử bằng LUNA_HORIZON_MANIFEST=http://127.0.0.1:…/luna-horizon.json).
    let luna = core.horizon_luna_client(&build, &progress).await;
    println!("[5c] Horizon bản Luna: {}", luna.as_ref().map_or("không có → exe chính thức".into(), |p| p.display().to_string()));

    // 6. Tham số chạy (không chứa token) — KHÔNG chạy game.
    let game_dir = core.paths.game_dir(&inst.id);
    core.ensure_horizon_ui(&inst, "luna", luna_core::settings::UiMode::Synth80, luna_core::settings::ThemeShade::Dark, "Tachyon_VN")
        .await?;
    for f in ["config/lunaclient.json", "resourcepacks/lunaclient-horizon.zip", "options.txt"] {
        let p = game_dir.join(f);
        println!("[6a] {f}: {} byte", std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0));
    }
    let launch = horizon::HorizonLaunch {
        client_exe: luna.clone().unwrap_or_else(|| build.client_exe()),
        luna_ui: luna.is_some(),
        build: build.clone(),
        client_api: ready.client_api.clone(),
        resources: ready.resources.clone(),
        game_dir,
    };
    let opts = launch.run_options(Some(1280), Some(720), Some("lunanw.online:23313".into()), false);
    println!(
        "[6] Tham số horizon-client: {:?} · env {:?}",
        runner::client_args(&ready.client_api, &opts)?,
        runner::client_env(&opts)
    );
    println!(
        "Bản build: {}, prepared: {}",
        mb(dir_size(&core.paths.horizon_builds_dir())),
        mb(dir_size(&core.paths.horizon_prepared_root()))
    );
    println!("HORIZON SMOKE XONG ✔ (chưa mở game)");
    Ok(())
}
