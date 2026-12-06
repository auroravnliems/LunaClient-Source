//! Lệnh giao diện cho tài khoản LunaClient (đăng nhập Discord, gắn tài khoản Minecraft) — lõi ở `luna_core::luna_account`.

use std::sync::atomic::Ordering;

use luna_core::luna_account::{LunaAccount, LunaAccountState};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::state::AppState;

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// `refresh` = hỏi lại máy chủ (mở tab Tài khoản / lúc khởi động); false = bản đã lưu (nhanh, không cần mạng).
#[tauri::command]
pub async fn luna_account_state(state: State<'_, AppState>, refresh: bool) -> CmdResult<LunaAccountState> {
    Ok(state.core.luna_account_state(refresh).await)
}

/// Mở trang đồng ý của Discord trong trình duyệt rồi chờ (tối đa 5 phút). Gọi `luna_account_login_cancel` để dừng.
#[tauri::command]
pub async fn luna_account_login(app: AppHandle, state: State<'_, AppState>) -> CmdResult<LunaAccount> {
    let cancel = state.luna_login_cancel.clone();
    cancel.store(false, Ordering::SeqCst);
    let ticket = state.core.luna_login_start().await.map_err(err)?;
    app.opener().open_url(&ticket.url, None::<&str>).map_err(err)?;
    state.core.luna_login_wait(&ticket, || cancel.load(Ordering::SeqCst)).await.map_err(err)
}

#[tauri::command]
pub fn luna_account_login_cancel(state: State<'_, AppState>) {
    state.luna_login_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub async fn luna_account_logout(state: State<'_, AppState>) -> CmdResult<()> {
    state.core.luna_logout().await.map_err(err)
}

#[tauri::command]
pub async fn luna_account_link(state: State<'_, AppState>) -> CmdResult<LunaAccount> {
    state.core.luna_link_current().await.map_err(err)
}

#[tauri::command]
pub async fn luna_account_unlink(state: State<'_, AppState>, uuid: String) -> CmdResult<LunaAccount> {
    state.core.luna_unlink(&uuid).await.map_err(err)
}

/// Tủ đồ: danh mục cosmetics + đồ sở hữu / đang mặc (wardrobe = None khi chưa đăng nhập).
#[tauri::command]
pub async fn cosmetics_view(state: State<'_, AppState>) -> CmdResult<luna_core::cosmetics::WardrobeView> {
    state.core.cosmetics_view().await.map_err(err)
}

/// Mặc (`id`) / tháo (`id = null`) một ô: cape | head | back | shoulder.
#[tauri::command]
pub async fn cosmetics_equip(
    state: State<'_, AppState>,
    slot: String,
    id: Option<String>,
) -> CmdResult<luna_core::cosmetics::Wardrobe> {
    state.core.cosmetics_equip(&slot, id.as_deref()).await.map_err(err)
}

/// Gói một món đã giải sẵn để xem trước 3D trong Tủ đồ.
#[tauri::command]
pub async fn cosmetic_pack(
    state: State<'_, AppState>,
    id: String,
    version: i64,
) -> CmdResult<luna_core::cosmetic_preview::CosmeticPack> {
    state.core.cosmetic_pack(&id, version).await.map_err(err)
}

/// Skin tài khoản đang chọn (bản quyền: skin thật; offline: skin mặc định game chọn).
#[tauri::command]
pub async fn preview_skin(state: State<'_, AppState>) -> CmdResult<luna_core::cosmetic_preview::PreviewSkin> {
    state.core.preview_skin().await.map_err(err)
}
