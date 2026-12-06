//! Lệnh "Mang mod + cài đặt từ launcher khác sang": dò nguồn (chỉ đọc) và nhập vào instance mới.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use luna_core::import::{self, DetectedSource, Env, ImportProgress, ImportReport, ImportRequest, ProgressFn};
use tauri::{AppHandle, Emitter, State};

use crate::{commands::CmdResult, state::AppState};

/// Chỉ cho một lượt nhập chạy cùng lúc (bấm hai lần hoặc mở hai hộp thoại).
static RUNNING: AtomicBool = AtomicBool::new(false);

struct RunGuard;

impl Drop for RunGuard {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::SeqCst);
    }
}

fn env_for(state: &AppState) -> Env {
    let mut env = Env::system();
    // Thư mục dữ liệu thật của launcher (có thể khác mặc định) cũng không bao giờ là nguồn.
    env.own_roots.push(state.core.paths.root.clone());
    env
}

/// Dò các launcher/client khác trên máy. Chỉ đọc — không chép, không xoá gì.
#[tauri::command]
pub async fn import_detect(state: State<'_, AppState>) -> CmdResult<Vec<DetectedSource>> {
    import::detect(env_for(&state)).await.map_err(|e| e.to_string())
}

/// Tạo instance mới cho từng mục đã chọn và chép mod + cài đặt sang. Tiến độ báo qua sự kiện `import-progress`.
#[tauri::command]
pub async fn import_run(app: AppHandle, state: State<'_, AppState>, req: ImportRequest) -> CmdResult<ImportReport> {
    if req.items.is_empty() {
        return Err("Chưa chọn mục nào để mang sang".into());
    }
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("Đang có một lượt nhập khác chạy, hãy đợi nó xong".into());
    }
    let _guard = RunGuard;
    let progress: ProgressFn = {
        let app = app.clone();
        Arc::new(move |p: ImportProgress| {
            let _ = app.emit("import-progress", p);
        })
    };
    let report = import::run(&state.core.paths, &env_for(&state), req, progress).await.map_err(|e| e.to_string())?;
    for r in &report.instances {
        match (&r.instance, &r.error) {
            (Some(i), _) => log::info!(
                "Nhập từ {}: tạo \"{}\" ({} {}) — {} mod, {} file cài đặt, {} thế giới, bỏ qua {}",
                r.source,
                i.name,
                i.game_version,
                i.loader.label(),
                r.mods_copied,
                r.settings_copied,
                r.worlds_copied,
                r.skipped.len() as u32 + r.skipped_more
            ),
            (None, Some(e)) => log::warn!("Nhập \"{}\" lỗi: {e}", r.name),
            _ => {}
        }
    }
    Ok(report)
}
