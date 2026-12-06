//! Lệnh giao diện gọi qua `invoke()`. Lỗi trả về dạng chuỗi tiếng Việt để hiện thẳng lên toast.

use std::{path::PathBuf, sync::atomic::Ordering};

use luna_core::{
    auth::{AccountView, SkinModel, microsoft::DeviceCode},
    brand::{Brand, NewsItem, PresetServer},
    content::{ContentKind, InstallReport, InstalledItem, SearchQuery, SearchResult, Source, fo},
    instances::{self, Instance, Loader},
    loaders::{self, LoaderVersion},
    scanner::ScanReport,
    servers::{self, ServerStatus},
    settings::Settings,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::state::AppState;

pub type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    brands: Vec<Brand>,
    servers: Vec<PresetServer>,
    news: Vec<NewsItem>,
    recommended_version: String,
    ingame_versions: Vec<String>,
    settings: Settings,
    accounts: Vec<AccountView>,
    instances: Vec<Instance>,
    offline_allowed: bool,
    microsoft_configured: bool,
    curseforge_configured: bool,
    /// Thương hiệu đã có Discord Application ID (không có thì Rich Presence không hiện được).
    discord_ready_brands: Vec<String>,
    version: String,
    data_dir: String,
}

#[tauri::command]
pub async fn bootstrap(state: State<'_, AppState>) -> CmdResult<Bootstrap> {
    let core = &state.core;
    Ok(Bootstrap {
        brands: core.brand.brands.clone(),
        servers: core.brand.servers.clone(),
        news: core.brand.news.clone(),
        recommended_version: core.brand.recommended_version.clone(),
        ingame_versions: luna_core::ingame::supported_versions().into_iter().map(str::to_owned).collect(),
        settings: core.settings.read().await.clone(),
        accounts: core.account_views().await,
        instances: instances::list(&core.paths).await,
        offline_allowed: core.offline_allowed().await,
        microsoft_configured: !core.brand.microsoft_client_id.trim().is_empty(),
        curseforge_configured: core.curseforge_key().await.is_some(),
        discord_ready_brands: core
            .brand
            .brands
            .iter()
            .filter(|b| !core.brand.launcher_discord_id(&b.id).trim().is_empty())
            .map(|b| b.id.clone())
            .collect(),
        version: luna_core::LAUNCHER_VERSION.to_owned(),
        data_dir: core.paths.root.to_string_lossy().into_owned(),
    })
}

#[tauri::command]
pub async fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> CmdResult<Settings> {
    let core = &state.core;
    let old = std::mem::replace(&mut *core.settings.write().await, settings.clone());
    core.save_settings().await.map_err(err)?;
    // Game đang chạy (mod Java hoặc Horizon bản Luna) đổi chủ đề theo launcher trong ~2 giây.
    if (old.ui_mode, old.theme_shade) != (settings.ui_mode, settings.theme_shade) {
        let ids: Vec<String> = state.running.lock().await.keys().cloned().collect();
        for id in ids {
            let dir = core.paths.game_dir(&id);
            if let Err(e) = core.refresh_ingame_theme(&dir, settings.ui_mode, settings.theme_shade).await {
                log::warn!("Không đổi được chủ đề trong game cho {id}: {e}");
            }
        }
    }
    state.presence.refresh().await;
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_title(&core.brand.brand(&settings.brand).name);
    }
    Ok(settings)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameVersion {
    id: String,
    kind: String,
    release_time: String,
}

#[tauri::command]
pub async fn list_versions(state: State<'_, AppState>, include_snapshots: bool) -> CmdResult<Vec<GameVersion>> {
    let m = state.core.version_manifest().await.map_err(err)?;
    Ok(m.versions
        .into_iter()
        .filter(|v| v.kind == "release" || (include_snapshots && v.kind == "snapshot"))
        .map(|v| GameVersion { id: v.id, kind: v.kind, release_time: v.release_time })
        .collect())
}

#[tauri::command]
pub async fn loader_versions(
    state: State<'_, AppState>,
    loader: Loader,
    game: String,
) -> CmdResult<Vec<LoaderVersion>> {
    loaders::versions(&state.core.http, loader, &game).await.map_err(err)
}

/// Tin tức + ghi chú phát hành (tải từ máy chủ, có lưu đệm).
#[tauri::command]
pub async fn fetch_news(state: State<'_, AppState>) -> CmdResult<luna_core::news::News> {
    Ok(state.core.news().await)
}

/// Có bản launcher mới trong lúc game đang chạy: báo cho mod LunaClient hiện thông báo trong game.
#[tauri::command]
pub async fn notify_ingame_update(state: State<'_, AppState>, version: String, title: String) -> CmdResult<()> {
    let ids: Vec<String> = state.running.lock().await.keys().cloned().collect();
    let body = serde_json::json!({ "version": version, "title": title }).to_string();
    for id in ids {
        let dir = state.core.paths.game_dir(&id).join("config");
        if tokio::fs::create_dir_all(&dir).await.is_ok() {
            let _ = luna_core::paths::write_atomic(&dir.join(luna_core::ingame::UPDATE_NOTICE_FILE), body.as_bytes()).await;
        }
    }
    Ok(())
}

/// CurseForge có dùng được không (proxy đã có khoá / bản build có khoá). Gọi khi mở tab nội dung.
#[tauri::command]
pub async fn curseforge_available(state: State<'_, AppState>) -> CmdResult<bool> {
    Ok(state.core.curseforge_available().await)
}

/// Trạng thái Horizon (bản build đã cài, bản Minecraft, ghi chú giấy phép). Không dùng mạng.
#[tauri::command]
pub async fn horizon_status(state: State<'_, AppState>) -> CmdResult<luna_core::horizon::HorizonStatus> {
    Ok(state.core.horizon_status().await)
}

#[tauri::command]
pub async fn list_instances(state: State<'_, AppState>) -> CmdResult<Vec<Instance>> {
    Ok(instances::list(&state.core.paths).await)
}

/// Bản Fabulously Optimized mới nhất cho từng bản Minecraft (đọc từ Modrinth, đệm 10 phút).
#[tauri::command]
pub async fn fo_releases(state: State<'_, AppState>) -> CmdResult<Vec<fo::FoRelease>> {
    fo::releases(&state.core.http).await.map_err(err)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewInstance {
    name: String,
    game_version: String,
    loader: Loader,
    loader_version: Option<String>,
    install_presets: bool,
    /// `"fo"` = Fabulously Optimized, cài ở lần chơi đầu thay cho gói cài sẵn thường.
    #[serde(default)]
    modpack: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PresetsDone {
    instance_id: String,
    report: Option<InstallReport>,
    error: Option<String>,
}

/// Tạo instance; gói nội dung cài sẵn được tải ở nền và báo bằng sự kiện `presets-done`.
#[tauri::command]
pub async fn create_instance(app: AppHandle, state: State<'_, AppState>, req: NewInstance) -> CmdResult<Instance> {
    let core = state.core.clone();
    if let Some(pack) = &req.modpack {
        if pack != fo::PACK_ID || req.loader != Loader::Fabric {
            return Err("Gói tối ưu sâu (Fabulously Optimized) chỉ có cho Fabric".into());
        }
        let list = fo::releases(&core.http).await.map_err(err)?;
        if !list.iter().any(|r| r.game_version == req.game_version) {
            return Err(format!("Fabulously Optimized chưa có bản cho Minecraft {}", req.game_version));
        }
    }
    let mut inst = instances::create(&core.paths, &req.name, &req.game_version, req.loader, req.loader_version)
        .await
        .map_err(err)?;
    if req.modpack.is_some() {
        inst.modpack = req.modpack.clone();
        instances::save(&core.paths, &inst).await.map_err(err)?;
    }
    {
        let mut s = core.settings.write().await;
        s.selected_instance = Some(inst.id.clone());
    }
    core.save_settings().await.map_err(err)?;
    // Horizon không có mod Java để cài sẵn (mod riêng .hmod); Vanilla thì chưa có loader nên cũng bỏ qua.
    if req.modpack.is_none() && req.install_presets && !matches!(req.loader, Loader::Vanilla | Loader::Horizon) {
        let id = inst.id.clone();
        tauri::async_runtime::spawn(async move {
            let res = core.install_presets(&id).await;
            let (report, error) = match res {
                Ok(r) => (Some(r), None),
                Err(e) => (None, Some(e.to_string())),
            };
            let _ = app.emit("presets-done", PresetsDone { instance_id: id, report, error });
        });
    }
    Ok(inst)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstancePatch {
    id: String,
    name: Option<String>,
    memory_mb: Option<u32>,
    java_path: Option<String>,
    jvm_args: Option<String>,
    /// Chỉ instance Horizon: bật/tắt chế độ thử nghiệm vào server cũ hơn 26.3. Không gửi = giữ nguyên.
    #[serde(default)]
    horizon_older_servers: Option<bool>,
}

#[tauri::command]
pub async fn update_instance(state: State<'_, AppState>, patch: InstancePatch) -> CmdResult<Instance> {
    let paths = &state.core.paths;
    let mut inst = instances::get(paths, &patch.id).await.map_err(err)?;
    if let Some(n) = patch.name.filter(|n| !n.trim().is_empty()) {
        inst.name = n.trim().to_owned();
    }
    // 0 / chuỗi rỗng = dùng cài đặt chung.
    inst.memory_mb = patch.memory_mb.filter(|m| *m > 0);
    inst.java_path = patch.java_path.filter(|p| !p.trim().is_empty());
    inst.jvm_args = patch.jvm_args.filter(|a| !a.trim().is_empty());
    if let Some(v) = patch.horizon_older_servers {
        inst.horizon_older_servers = v;
    }
    instances::save(paths, &inst).await.map_err(err)?;
    Ok(inst)
}

#[tauri::command]
pub async fn delete_instance(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    if state.running.lock().await.contains_key(&id) {
        return Err("Hãy tắt game trước khi xoá instance".into());
    }
    instances::delete(&state.core.paths, &id).await.map_err(err)
}

#[tauri::command]
pub async fn open_instance_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    sub: Option<String>,
) -> CmdResult<()> {
    instances::validate_id(&id).map_err(err)?;
    let mut dir = state.core.paths.game_dir(&id);
    if let Some(s) =
        sub.filter(|s| ["mods", "horizon-mods", "resourcepacks", "shaderpacks", "saves", "screenshots", "logs", "crash-reports"].contains(&s.as_str()))
    {
        dir = dir.join(s);
    }
    tokio::fs::create_dir_all(&dir).await.map_err(err)?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(err)
}

#[tauri::command]
pub async fn open_data_folder(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    app.opener().open_path(state.core.paths.root.to_string_lossy(), None::<&str>).map_err(err)
}

#[tauri::command]
pub async fn list_accounts(state: State<'_, AppState>) -> CmdResult<Vec<AccountView>> {
    Ok(state.core.account_views().await)
}

#[tauri::command]
pub async fn add_offline_account(state: State<'_, AppState>, name: String, model: SkinModel) -> CmdResult<AccountView> {
    state.core.add_offline_account(&name, model).await.map_err(err)
}

#[tauri::command]
pub async fn microsoft_begin(state: State<'_, AppState>) -> CmdResult<DeviceCode> {
    let code = state.core.microsoft_begin().await.map_err(err)?;
    state.login_cancel.store(false, Ordering::Relaxed);
    *state.pending_login.lock().await = Some(code.clone());
    Ok(code)
}

/// Chờ người dùng đăng nhập trên trình duyệt (gọi ngay sau `microsoft_begin`).
#[tauri::command]
pub async fn microsoft_finish(state: State<'_, AppState>) -> CmdResult<AccountView> {
    let code = state.pending_login.lock().await.take().ok_or("Chưa bắt đầu đăng nhập")?;
    state.core.microsoft_finish(&code, state.login_cancel.clone()).await.map_err(err)
}

#[tauri::command]
pub async fn microsoft_cancel(state: State<'_, AppState>) -> CmdResult<()> {
    state.login_cancel.store(true, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
pub async fn select_account(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.core.select_account(&id).await.map_err(err)
}

#[tauri::command]
pub async fn remove_account(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.core.remove_account(&id).await.map_err(err)
}

#[tauri::command]
pub async fn set_skin_model(state: State<'_, AppState>, id: String, model: SkinModel) -> CmdResult<()> {
    state.core.set_skin_model(&id, model).await.map_err(err)
}

#[tauri::command]
pub async fn upload_skin(state: State<'_, AppState>, id: String, path: String, model: SkinModel) -> CmdResult<()> {
    let png = tokio::fs::read(&path).await.map_err(err)?;
    state.core.upload_skin(&id, png, model).await.map_err(err)
}

#[tauri::command]
pub async fn search_content(state: State<'_, AppState>, query: SearchQuery) -> CmdResult<SearchResult> {
    state.core.search_content(&query).await.map_err(err)
}

#[tauri::command]
pub async fn install_content(
    state: State<'_, AppState>,
    instance_id: String,
    source: Source,
    kind: ContentKind,
    project: String,
) -> CmdResult<InstallReport> {
    state.core.install_content(&instance_id, source, kind, &project).await.map_err(err)
}

#[tauri::command]
pub async fn import_content(
    state: State<'_, AppState>,
    instance_id: String,
    kind: ContentKind,
    files: Vec<String>,
) -> CmdResult<InstallReport> {
    let mut total = InstallReport::default();
    for f in files {
        match state.core.import_local(&instance_id, kind, &PathBuf::from(&f)).await {
            Ok(r) => {
                total.installed.extend(r.installed);
                total.blocked.extend(r.blocked);
                total.warnings.extend(r.warnings);
            }
            Err(e) => total.errors.push(e.to_string()),
        }
    }
    Ok(total)
}

#[tauri::command]
pub async fn list_installed(
    state: State<'_, AppState>,
    instance_id: String,
    kind: ContentKind,
) -> CmdResult<Vec<InstalledItem>> {
    state.core.list_installed(&instance_id, kind).await.map_err(err)
}

#[tauri::command]
pub async fn toggle_content(
    state: State<'_, AppState>,
    instance_id: String,
    kind: ContentKind,
    filename: String,
    enabled: bool,
) -> CmdResult<()> {
    state.core.toggle_content(&instance_id, kind, &filename, enabled).await.map_err(err)
}

#[tauri::command]
pub async fn remove_content(
    state: State<'_, AppState>,
    instance_id: String,
    kind: ContentKind,
    filename: String,
) -> CmdResult<()> {
    state.core.remove_content(&instance_id, kind, &filename).await.map_err(err)
}

#[tauri::command]
pub async fn scan_instance(state: State<'_, AppState>, instance_id: String) -> CmdResult<Vec<ScanReport>> {
    state.core.scan_instance(&instance_id).await.map_err(err)
}

#[tauri::command]
pub async fn ping_server(address: String) -> CmdResult<ServerStatus> {
    servers::ping(&address).await.map_err(err)
}
