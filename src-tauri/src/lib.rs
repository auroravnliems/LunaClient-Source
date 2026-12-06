mod bridge;
mod commands;
mod game;
mod import_cmds;
mod luna_account_cmds;
mod presence;
mod state;

use luna_core::{Core, brand::BrandConfig, paths::Paths};
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        // Mở launcher lần hai thì đưa cửa sổ đang mở lên trước thay vì chạy thêm bản nữa.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Horizon bản Luna đi kèm bộ cài (build-installer.ps1 đặt vào `horizon/` cạnh exe); thiếu thì tải như cũ.
            if let Ok(dir) = app.path().resource_dir() {
                luna_core::horizon::luna::set_bundled_dir(dir.join("horizon"));
            }
            let brand = BrandConfig::embedded()?;
            let core = tauri::async_runtime::block_on(Core::new(Paths::new(Paths::default_root()), brand))?;
            let title = {
                let s = tauri::async_runtime::block_on(core.settings.read());
                core.brand.brand(&s.brand).name.clone()
            };
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_title(&title);
            }
            let bridge = match tauri::async_runtime::block_on(bridge::start(core.clone())) {
                Ok(b) => Some(b),
                Err(e) => {
                    log::warn!("Không mở được cầu nối với mod (Radio, Media player): {e}");
                    None
                }
            };
            let state = state::AppState::new(core, bridge);
            let presence = state.presence.clone();
            tauri::async_runtime::spawn(async move { presence.set_idle().await });
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            luna_account_cmds::luna_account_state,
            luna_account_cmds::luna_account_login,
            luna_account_cmds::luna_account_login_cancel,
            luna_account_cmds::luna_account_logout,
            luna_account_cmds::luna_account_link,
            luna_account_cmds::luna_account_unlink,
            luna_account_cmds::cosmetics_view,
            luna_account_cmds::cosmetics_equip,
            luna_account_cmds::cosmetic_pack,
            luna_account_cmds::preview_skin,
            commands::bootstrap,
            commands::save_settings,
            commands::list_versions,
            commands::loader_versions,
            commands::list_instances,
            commands::horizon_status,
            commands::create_instance,
            commands::fo_releases,
            commands::curseforge_available,
            commands::fetch_news,
            commands::notify_ingame_update,
            commands::update_instance,
            commands::delete_instance,
            commands::open_instance_folder,
            commands::open_data_folder,
            commands::list_accounts,
            commands::add_offline_account,
            commands::microsoft_begin,
            commands::microsoft_finish,
            commands::microsoft_cancel,
            commands::select_account,
            commands::remove_account,
            commands::set_skin_model,
            commands::upload_skin,
            commands::search_content,
            commands::install_content,
            commands::import_content,
            commands::list_installed,
            commands::toggle_content,
            commands::remove_content,
            commands::scan_instance,
            commands::ping_server,
            import_cmds::import_detect,
            import_cmds::import_run,
            game::launch,
            game::kill_instance,
            game::running_instances,
        ])
        .run(tauri::generate_context!())
        .expect("không khởi động được launcher");
}
