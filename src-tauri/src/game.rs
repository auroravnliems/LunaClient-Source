//! Chạy game: chuẩn bị → quét mod → ghi servers.dat → khởi động → đọc log → báo khi tắt.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use luna_core::{
    auth::LaunchAuth,
    download::{Progress, ProgressFn},
    horizon::runner as hz_runner,
    instances::{self, Instance, Loader},
    launch::{self, LaunchOptions},
    scanner::Verdict,
    servers,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    sync::oneshot,
};

use crate::{commands::CmdResult, state::AppState};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressEvent {
    instance_id: String,
    #[serde(flatten)]
    progress: Progress,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct StateEvent {
    instance_id: String,
    /// `preparing` | `running` | `exited` | `error`
    state: &'static str,
    message: Option<String>,
    exit_code: Option<i32>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AntiCheatEvent {
    instance_id: String,
    hits: Vec<luna_core::anticheat::CheatHit>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModGuardEvent {
    instance_id: String,
    hits: Vec<luna_core::modguard::GuardHit>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LogEvent {
    instance_id: String,
    line: String,
    error: bool,
}

fn emit_state(app: &AppHandle, id: &str, state: &'static str, message: Option<String>, exit_code: Option<i32>) {
    let _ = app.emit("launch-state", StateEvent { instance_id: id.to_owned(), state, message, exit_code });
}

#[tauri::command]
pub async fn running_instances(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    Ok(state.running.lock().await.keys().cloned().collect())
}

#[tauri::command]
pub async fn kill_instance(state: State<'_, AppState>, instance_id: String) -> CmdResult<()> {
    if let Some(tx) = state.running.lock().await.remove(&instance_id) {
        let _ = tx.send(());
    }
    Ok(())
}

#[tauri::command]
pub async fn launch(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    join_server: Option<String>,
) -> CmdResult<()> {
    if state.running.lock().await.contains_key(&instance_id) {
        return Err("Instance này đang chạy".into());
    }
    {
        let mut prep = state.preparing.lock().await;
        if prep.contains(&instance_id) {
            return Err("Đang chuẩn bị, chờ một chút".into());
        }
        prep.push(instance_id.clone());
    }
    let result = launch_inner(&app, &state, &instance_id, join_server).await;
    state.preparing.lock().await.retain(|i| i != &instance_id);
    if let Err(e) = &result {
        emit_state(&app, &instance_id, "error", Some(e.clone()), None);
        state.presence.set_idle().await;
    }
    result
}

async fn launch_inner(app: &AppHandle, state: &AppState, id: &str, join_server: Option<String>) -> CmdResult<()> {
    let core = state.core.clone();
    emit_state(app, id, "preparing", None, None);

    // Kiểm tra tài khoản trước khi tải hàng trăm MB.
    let auth = core.launch_auth().await.map_err(|e| e.to_string())?;
    let mut inst = instances::get(&core.paths, id).await.map_err(|e| e.to_string())?;
    state.presence.set_preparing(&inst).await;

    let progress: ProgressFn = {
        let app = app.clone();
        let id = id.to_owned();
        // Tải asset bắn hàng nghìn lần/giây (mỗi tệp một lần) → mỗi lần là một lượt vẽ lại giao diện, làm launcher
        // giật và tranh CPU. Chỉ gửi tối đa ~12 lần/giây; đổi giai đoạn, có dòng mô tả hay xong giai đoạn thì gửi ngay.
        let last = std::sync::Mutex::new((std::time::Instant::now() - std::time::Duration::from_secs(1), String::new()));
        Arc::new(move |p| {
            {
                let mut g = last.lock().unwrap_or_else(|e| e.into_inner());
                let now = std::time::Instant::now();
                let urgent = g.1 != p.stage || p.detail.is_some() || p.done >= p.total;
                if !urgent && now.duration_since(g.0) < std::time::Duration::from_millis(80) {
                    return;
                }
                g.0 = now;
                if g.1 != p.stage {
                    g.1.clone_from(&p.stage);
                }
            }
            let _ = app.emit("launch-progress", ProgressEvent { instance_id: id.clone(), progress: p });
        })
    };
    // Horizon (game Rust, không phải JVM): nhánh riêng, bỏ qua mọi bước chỉ dành cho Java (chống gian lận jar,
    // quét mod jar, mod LunaClient trong game, cầu nối JVM).
    if inst.loader == Loader::Horizon {
        return launch_horizon(app, state, id, inst, auth, join_server, progress).await;
    }
    // Fabulously Optimized: cài ở lần chơi đầu, sau đó mỗi lần chơi tự lên bản mới. Chạy trước prepare_instance
    // vì bản FO mới có thể đổi phiên bản Fabric Loader.
    if let Some(report) = core.sync_fo(&mut inst, &progress).await.map_err(|e| e.to_string())?
        && !report.errors.is_empty()
    {
        log::warn!("Cài Fabulously Optimized có lỗi: {:?}", report.errors);
    }
    let prepared = core.prepare_instance(&mut inst, &progress).await.map_err(|e| e.to_string())?;

    let settings = core.settings.read().await.clone();

    // Chống gian lận: luôn chạy, không phụ thuộc tuỳ chọn quét mod.
    luna_core::download::report(&progress, "anticheat", 0, 1);
    luna_core::anticheat::check_jvm_args(inst.jvm_args.as_deref().unwrap_or(&settings.jvm_args))
        .map_err(|e| e.to_string())?;
    let cheats = core.enforce_anticheat(id).await.map_err(|e| e.to_string())?;
    if !cheats.is_empty() {
        let _ = app.emit("anticheat", AntiCheatEvent { instance_id: id.to_owned(), hits: cheats });
    }
    luna_core::download::report(&progress, "anticheat", 1, 1);

    // Mod đã biết gây treo/chậm (vd. server-unpacker đứng game ở Wynncraft): tắt, báo người chơi. Lỗi thì chỉ ghi log.
    if settings.mod_guard {
        match core.enforce_mod_guard(id).await {
            Ok(hits) if !hits.is_empty() => {
                let _ = app.emit("mod-guard", ModGuardEvent { instance_id: id.to_owned(), hits });
            }
            Ok(_) => {}
            Err(e) => log::warn!("Bảo vệ mod lỗi: {e}"),
        }
    }

    if settings.scan_mods {
        luna_core::download::report(&progress, "scan", 0, 1);
        let reports = core.scan_instance(id).await.map_err(|e| e.to_string())?;
        let bad: Vec<String> =
            reports.iter().filter(|r| r.verdict == Verdict::Dangerous).map(|r| r.file.clone()).collect();
        if !bad.is_empty() {
            return Err(format!(
                "Đã chặn khởi động: phát hiện mod nguy hiểm ({}). Vào mục Mod để xem chi tiết và gỡ.",
                bad.join(", ")
            ));
        }
        luna_core::download::report(&progress, "scan", 1, 1);
    }
    servers::sync_servers_dat(&prepared.game_dir, &core.brand.servers).await.map_err(|e| e.to_string())?;

    // Mod giao diện trong game (màn hình chính, server ghim, huy hiệu). Lỗi thì gỡ mod để game vẫn chạy được.
    if let Err(e) = core.ensure_ingame(&inst, &settings.brand, settings.ui_mode, settings.theme_shade).await {
        log::warn!("Không chuẩn bị được mod LunaClient: {e}");
        for f in [luna_core::ingame::MOD_FILE, luna_core::ingame::ASSETS_FILE] {
            let _ = tokio::fs::remove_file(prepared.game_dir.join("mods").join(f)).await;
        }
    }

    // Vào thẳng server: tra SRV trước (bản cũ dùng --server/--port nên cần đúng cổng thật).
    let join_server = match join_server {
        Some(addr) => {
            let (host, port) = servers::resolve(&addr).await;
            Some(format!("{host}:{port}"))
        }
        None => None,
    };
    // Cầu nối với mod (Radio, Media player): thêm sau bước kiểm tra chống gian lận vì đây là tham số của launcher.
    let mut extra_jvm_args = inst.jvm_args.clone().unwrap_or_else(|| settings.jvm_args.clone());
    if let Some(b) = &state.bridge {
        extra_jvm_args = format!("{extra_jvm_args} {}", b.jvm_args());
    }
    let opts = LaunchOptions {
        memory_mb: inst.memory_mb.unwrap_or(settings.memory_mb),
        extra_jvm_args,
        width: settings.game_width,
        height: settings.game_height,
        join_server,
    };
    let args = launch::build_args(&core.paths, &prepared, &auth, &opts).map_err(|e| e.to_string())?;
    let child = launch::spawn(&prepared, &args).map_err(|e| e.to_string())?;
    supervise(app, state, id, inst, child, auth, prepared.game_dir.clone(), settings.hide_on_launch, None).await
}

/// Thông tin riêng của một lần chạy Horizon, để `supervise` phân loại mã thoát và ghi nhận bản build chạy được.
struct HorizonRun {
    build_version: String,
    crash_prefix: String,
}

/// Chạy Horizon: chuẩn bị (cổng chủ sở hữu → bản build đã xác minh → tài nguyên) rồi mở `horizon-client`.
async fn launch_horizon(
    app: &AppHandle,
    state: &AppState,
    id: &str,
    mut inst: Instance,
    auth: LaunchAuth,
    join_server: Option<String>,
    progress: ProgressFn,
) -> CmdResult<()> {
    let core = state.core.clone();
    let launch = core.prepare_horizon(&mut inst, &auth, &progress).await.map_err(|e| e.to_string())?;
    let settings = core.settings.read().await.clone();

    // Horizon đọc servers.dat trong thư mục game (tài liệu Launch API, `--player-dir`): vẫn ghim server cài sẵn.
    // Lỗi ở đây chỉ ghi log (định dạng file chưa thử trên máy thật), không chặn việc chơi.
    if let Err(e) = servers::sync_servers_dat(&launch.game_dir, &core.brand.servers).await {
        log::warn!("Không ghi được servers.dat cho Horizon: {e}");
    }
    // Giao diện Luna (pack ảnh + config/lunaclient.json); exe chính thức bỏ qua. Lỗi chỉ ghi log, vẫn cho chơi.
    if let Err(e) =
        core.ensure_horizon_ui(&inst, &settings.brand, settings.ui_mode, settings.theme_shade, &auth.name).await
    {
        log::warn!("Không chuẩn bị được giao diện Luna cho Horizon: {e}");
    }
    log::info!(
        "Horizon {}: {}",
        launch.build.info.version,
        if launch.luna_ui { "bản Luna (giao diện LunaClient)" } else { "bản chính thức (giao diện gốc)" }
    );
    let join_server = match join_server {
        Some(addr) => {
            let (host, port) = servers::resolve(&addr).await;
            Some(format!("{host}:{port}"))
        }
        None => None,
    };
    let mut opts = launch.run_options(settings.game_width, settings.game_height, join_server, inst.horizon_older_servers);
    // Cầu nối (Radio, Media player) cho bản Luna: qua biến môi trường, không ghi token ra đĩa.
    if launch.luna_ui
        && let Some(b) = &state.bridge
    {
        opts.bridge = Some((b.port, b.token.clone()));
    }
    let running = launch.spawn(&auth, &opts).await.map_err(|e| e.to_string())?;
    let run = HorizonRun {
        build_version: launch.build.info.version.clone(),
        crash_prefix: launch.client_api.crash_prefix().to_owned(),
    };
    supervise(app, state, id, inst, running.child, auth, launch.game_dir.clone(), settings.hide_on_launch, Some(run)).await
}

/// Theo dõi tiến trình game (Java hoặc Horizon): đọc log, ghim servers.dat, chờ thoát / tắt theo yêu cầu, báo trạng thái.
#[allow(clippy::too_many_arguments)]
async fn supervise(
    app: &AppHandle,
    state: &AppState,
    id: &str,
    mut inst: Instance,
    mut child: tokio::process::Child,
    auth: LaunchAuth,
    game_dir: std::path::PathBuf,
    hide_on_launch: bool,
    horizon: Option<HorizonRun>,
) -> CmdResult<()> {
    let core = state.core.clone();
    let presence = state.presence.clone();
    presence.set_playing(&inst, child.id().unwrap_or_else(std::process::id)).await;

    let (kill_tx, kill_rx) = oneshot::channel();
    state.running.lock().await.insert(id.to_owned(), kill_tx);
    emit_state(app, id, "running", None, None);

    inst.last_played = Some(chrono::Utc::now());
    let _ = instances::save(&core.paths, &inst).await;
    if hide_on_launch
        && let Some(w) = app.get_webview_window("main")
    {
        let _ = w.hide();
    }

    let log_path = core.paths.logs_dir().join(format!("{id}-latest.log"));
    let mut log_file = tokio::fs::File::create(&log_path).await.ok();
    let (line_tx, mut line_rx) = tokio::sync::mpsc::unbounded_channel::<(String, bool)>();
    for (stream, is_err) in [
        (child.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Send + Unpin>), false),
        (child.stderr.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Send + Unpin>), true),
    ] {
        let Some(stream) = stream else { continue };
        let tx = line_tx.clone();
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(stream).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                if tx.send((l, is_err)).is_err() {
                    break;
                }
            }
        });
    }
    drop(line_tx);

    // Ghim server: người chơi kéo server của bạn xuống / xoá / đổi tên trong game thì game lưu servers.dat,
    // launcher thấy file đổi là ghim lại ngay; game đọc lại file mỗi lần mở màn hình Multiplayer.
    let pin_alive = Arc::new(AtomicBool::new(true));
    {
        let alive = pin_alive.clone();
        let game_dir = game_dir.clone();
        let presets = core.brand.servers.clone();
        tauri::async_runtime::spawn(async move {
            let file = game_dir.join("servers.dat");
            let mtime = |f: std::path::PathBuf| async move { tokio::fs::metadata(f).await.and_then(|m| m.modified()).ok() };
            let mut last = mtime(file.clone()).await;
            while alive.load(Ordering::Relaxed) {
                tokio::time::sleep(std::time::Duration::from_millis(800)).await;
                let now = mtime(file.clone()).await;
                if now != last {
                    match servers::sync_servers_dat(&game_dir, &presets).await {
                        Ok(true) => log::info!("Đã ghim lại server cài sẵn trong servers.dat"),
                        Ok(false) => {}
                        Err(e) => log::warn!("Không ghim lại được servers.dat: {e}"),
                    }
                    last = mtime(file.clone()).await;
                }
            }
        });
    }

    let app = app.clone();
    let id = id.to_owned();
    // Horizon: giữ các dòng stderr cuối để tìm dòng "Horizon: crash report saved to <path>" khi game thoát.
    let stderr_tail = hz_runner::StderrTail::default();
    tauri::async_runtime::spawn(async move {
        let started = std::time::Instant::now();
        let forward = async {
            while let Some((line, error)) = line_rx.recv().await {
                let line = launch::redact(&line, &auth);
                if error && horizon.is_some() {
                    stderr_tail.push(&line);
                }
                presence.on_log(&line).await;
                if let Some(f) = log_file.as_mut() {
                    let _ = f.write_all(format!("{line}\n").as_bytes()).await;
                }
                let _ = app.emit("game-log", LogEvent { instance_id: id.clone(), line, error });
            }
        };
        let wait = async {
            tokio::select! {
                status = child.wait() => (status.ok().and_then(|s| s.code()), false),
                _ = kill_rx => {
                    let _ = child.kill().await;
                    (None, true)
                }
            }
        };
        let ((code, killed), ()) = tokio::join!(wait, forward);
        pin_alive.store(false, Ordering::Relaxed);
        presence.set_idle().await;
        // Radio là tính năng trong game (mod Java, Horizon bản Luna): tắt game thì tắt đài (chạy luồng riêng vì gọi API
        // WinRT kiểu chặn).
        let _ = tokio::task::spawn_blocking(crate::bridge::shutdown).await;

        let state = app.state::<AppState>();
        state.running.lock().await.remove(&id);
        if let Ok(mut inst) = instances::get(&state.core.paths, &id).await {
            inst.play_time_secs += started.elapsed().as_secs();
            let _ = instances::save(&state.core.paths, &inst).await;
        }
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.set_focus();
        }
        // Horizon: bảng mã thoát của Launch API (0 thoát thường; 1/101 lỗi + đường dẫn báo cáo; 2 tham số bị từ chối).
        let mut message = None;
        if let Some(h) = &horizon {
            let outcome = hz_runner::classify_exit(code, killed, &stderr_tail.snapshot(), &h.crash_prefix);
            message = outcome.message();
            if let Some(m) = &message {
                log::warn!("Horizon {id}: {m}");
                let _ = app.emit("game-log", LogEvent { instance_id: id.clone(), line: m.clone(), error: true });
            }
            // Bản build mới "chạy được một lần" (thoát mã 0 hoặc sống đủ lâu) thì dọn bản cũ.
            let ran_ok = matches!(outcome, hz_runner::ExitOutcome::Normal)
                || (!matches!(outcome, hz_runner::ExitOutcome::BadArgs { .. })
                    && started.elapsed().as_secs() >= luna_core::horizon::RAN_OK_AFTER_SECS);
            if ran_ok {
                state.core.horizon_mark_ran(&h.build_version).await;
            }
        }
        emit_state(&app, &id, "exited", message, code);
    });
    Ok(())
}
