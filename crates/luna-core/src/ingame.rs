//! Mod giao diện trong game của LunaClient (thư mục `mod/` của repo, Fabric).
//!
//! Launcher tự đặt mod vào `mods/` của instance hợp lệ và ghi `config/lunaclient.json`
//! (server ghim, Discord, API huy hiệu, thương hiệu) trước mỗi lần chơi.

use std::path::Path;

use serde_json::json;

use crate::{
    Core, Result,
    brand::BrandConfig,
    content::{ContentKind, Source},
    instances::{Instance, Loader},
    paths::write_atomic,
    settings::{ThemeShade, UiMode},
};

/// Jar mã của mod theo từng nhóm bản game + jar tài nguyên dùng chung (build bằng `scripts/build-mod.ps1`,
/// mod/ dùng Stonecutter: một mã nguồn, mỗi mục ở đây là một jar).
struct Build {
    /// Các bản Minecraft jar này chạy được (khớp `mod.mc_compat` trong mod/stonecutter.properties.toml).
    versions: &'static [&'static str],
    jar: &'static [u8],
}

const BUILDS: &[Build] = &[
    Build { versions: &["1.21", "1.21.1"], jar: include_bytes!("../assets/mod/lunaclient-1.21.1.jar") },
    Build { versions: &["1.21.2", "1.21.3"], jar: include_bytes!("../assets/mod/lunaclient-1.21.3.jar") },
    Build { versions: &["1.21.4"], jar: include_bytes!("../assets/mod/lunaclient-1.21.4.jar") },
    Build { versions: &["1.21.5"], jar: include_bytes!("../assets/mod/lunaclient-1.21.5.jar") },
    Build { versions: &["1.21.6", "1.21.7", "1.21.8"], jar: include_bytes!("../assets/mod/lunaclient-1.21.8.jar") },
    Build { versions: &["1.21.9", "1.21.10"], jar: include_bytes!("../assets/mod/lunaclient-1.21.10.jar") },
    Build { versions: &["1.21.11"], jar: include_bytes!("../assets/mod/lunaclient-1.21.11.jar") },
    Build { versions: &["26.1", "26.1.1", "26.1.2"], jar: include_bytes!("../assets/mod/lunaclient-26.1.2.jar") },
    Build { versions: &["26.2"], jar: include_bytes!("../assets/mod/lunaclient-26.2.jar") },
    Build { versions: &["26.3"], jar: include_bytes!("../assets/mod/lunaclient-26.3.jar") },
];
const ASSETS_JAR: &[u8] = include_bytes!("../assets/mod/lunaclient-assets.jar");
pub const MOD_FILE: &str = "lunaclient-mod.jar";
pub const ASSETS_FILE: &str = "lunaclient-assets.jar";
/// Launcher ghi file này (trong `config/`) khi có bản mới lúc game đang chạy; mod đọc và hiện thông báo trong game.
pub const UPDATE_NOTICE_FILE: &str = "lunaclient-update.json";

/// Các bản Minecraft (Fabric) có mod giao diện LunaClient.
pub fn supported_versions() -> Vec<&'static str> {
    BUILDS.iter().flat_map(|b| b.versions.iter().copied()).collect()
}

fn jar_for(inst: &Instance) -> Option<&'static [u8]> {
    if inst.loader != Loader::Fabric {
        return None;
    }
    BUILDS.iter().find(|b| b.versions.contains(&inst.game_version.as_str())).map(|b| b.jar)
}

pub fn supported(inst: &Instance) -> bool {
    jar_for(inst).is_some()
}

/// Đặt (hoặc cập nhật) jar mod + jar tài nguyên; instance không hỗ trợ thì gỡ đi để game không lỗi phụ thuộc.
pub async fn ensure_mod(game_dir: &Path, inst: &Instance) -> Result<bool> {
    let mods = game_dir.join("mods");
    let Some(jar) = jar_for(inst) else {
        let _ = tokio::fs::remove_file(mods.join(MOD_FILE)).await;
        let _ = tokio::fs::remove_file(mods.join(ASSETS_FILE)).await;
        return Ok(false);
    };
    for (file, bytes) in [(MOD_FILE, jar), (ASSETS_FILE, ASSETS_JAR)] {
        let path = mods.join(file);
        if !tokio::fs::read(&path).await.is_ok_and(|b| b == bytes) {
            write_atomic(&path, bytes).await?;
        }
    }
    Ok(true)
}

/// Project Fabric API trên Modrinth — mod cần nó để Minecraft nạp ảnh/font trong jar.
const FABRIC_API: &str = "P7dR8mSH";
/// 3D Skin Layers (tr7zw) trên Modrinth: module "Skin 3D" của mod bật/tắt nó qua cấu hình của chính nó.
/// Tải bản chính chủ thay vì chép mã (giấy phép tr7zw Protective License không cho dùng vì lợi ích thương mại).
const SKIN_LAYERS: &str = "zV5r3pPn";

impl Core {
    /// Chuẩn bị mod trong game cho instance: cài Fabric API nếu thiếu, đặt jar mod, ghi cấu hình.
    /// Trả về `false` nếu bản game này chưa được mod hỗ trợ (khi đó mod bị gỡ khỏi instance).
    pub async fn ensure_ingame(&self, inst: &Instance, brand_id: &str, ui_mode: UiMode, shade: ThemeShade) -> Result<bool> {
        let game_dir = self.paths.game_dir(&inst.id);
        if !supported(inst) {
            ensure_mod(&game_dir, inst).await?;
            return Ok(false);
        }
        let mods = self.list_installed(&inst.id, ContentKind::Mod).await?;
        let has_api = mods.iter().any(|m| {
            m.enabled
                && (m.meta.as_ref().is_some_and(|x| x.project_id == FABRIC_API)
                    || m.filename.to_ascii_lowercase().starts_with("fabric-api"))
        });
        if !has_api {
            self.install_content(&inst.id, Source::Modrinth, ContentKind::Mod, FABRIC_API).await?;
        }
        // Người chơi tự tắt (file .disabled) thì vẫn tính là có, không cài lại.
        let has_skin_layers = mods.iter().any(|m| {
            m.meta.as_ref().is_some_and(|x| x.project_id == SKIN_LAYERS)
                || m.filename.to_ascii_lowercase().starts_with("skinlayers3d")
        });
        if !has_skin_layers
            && let Err(e) = self.install_content(&inst.id, Source::Modrinth, ContentKind::Mod, SKIN_LAYERS).await
        {
            log::warn!("Không cài được 3D Skin Layers (module Skin 3D sẽ không dùng được): {e}");
        }
        ensure_mod(&game_dir, inst).await?;
        write_config(&game_dir, &self.brand, brand_id, ui_mode, shade, None).await?;
        // Thông báo "có bản mới" của lần chơi trước (launcher đã tự cập nhật khi mở lại) không cần hiện nữa.
        let _ = tokio::fs::remove_file(game_dir.join("config").join(UPDATE_NOTICE_FILE)).await;
        default_options(&game_dir).await?;
        Ok(true)
    }

    /// Giao diện Luna cho instance Horizon (fork `D:\Others\LunaHorizon`, xem `horizon::luna`): pack ảnh
    /// `resourcepacks/lunaclient-horizon.zip` (bật trong options.txt) + `config/lunaclient.json` có `playerName`.
    /// Exe Horizon chính thức bỏ qua cả hai (giao diện gốc), nên luôn ghi được.
    pub async fn ensure_horizon_ui(
        &self,
        inst: &Instance,
        brand_id: &str,
        ui_mode: UiMode,
        shade: ThemeShade,
        player_name: &str,
    ) -> Result<()> {
        if inst.loader != Loader::Horizon {
            return Ok(());
        }
        let game_dir = self.paths.game_dir(&inst.id);
        let pack = game_dir.join("resourcepacks").join(HORIZON_PACK_FILE);
        if !tokio::fs::read(&pack).await.is_ok_and(|b| b == HORIZON_PACK) {
            write_atomic(&pack, HORIZON_PACK).await?;
        }
        let options = game_dir.join("options.txt");
        let old = tokio::fs::read_to_string(&options).await.ok();
        let new = with_horizon_pack(old.as_deref());
        if old.as_deref() != Some(new.as_str()) {
            write_atomic(&options, new.as_bytes()).await?;
        }
        write_config(&game_dir, &self.brand, brand_id, ui_mode, shade, Some(player_name)).await?;
        let _ = tokio::fs::remove_file(game_dir.join("config").join(UPDATE_NOTICE_FILE)).await;
        Ok(())
    }

    /// Đổi chủ đề / sáng tối ở launcher khi game đang chạy: chỉ sửa 3 khoá giao diện trong `config/lunaclient.json`
    /// (mod Java và Horizon bản Luna đọc lại tệp khi đổi). Không có tệp → bỏ qua.
    pub async fn refresh_ingame_theme(&self, game_dir: &Path, ui_mode: UiMode, shade: ThemeShade) -> Result<()> {
        let path = game_dir.join("config").join("lunaclient.json");
        let Ok(bytes) = tokio::fs::read(&path).await else { return Ok(()) };
        let mut cfg: serde_json::Value = serde_json::from_slice(&bytes)?;
        let Some(obj) = cfg.as_object_mut() else { return Ok(()) };
        obj.insert("uiMode".into(), serde_json::to_value(ui_mode)?);
        obj.insert("themeShade".into(), serde_json::to_value(shade)?);
        // Khoá của chế độ Arcana (đã gỡ 28/11/2026) trong tệp cũ.
        obj.remove("arcanaDir");
        obj.remove("arcanaOwners");
        write_atomic(&path, &serde_json::to_vec_pretty(&cfg)?).await
    }
}

/// Pack ảnh giao diện Luna cho Horizon (`scripts/make-horizon-pack.py`).
const HORIZON_PACK: &[u8] = include_bytes!("../assets/horizon/lunaclient-horizon.zip");
pub const HORIZON_PACK_FILE: &str = "lunaclient-horizon.zip";
const HORIZON_PACK_ID: &str = "file/lunaclient-horizon.zip";

/// options.txt có pack Luna trong `resourcePacks` (giữ nguyên mọi dòng khác và thứ tự pack người chơi đã chọn;
/// pack Luna thêm vào CUỐI = ưu tiên cao nhất). Chưa có tệp → Tiếng Việt + pack gốc + pack Luna.
pub fn with_horizon_pack(options: Option<&str>) -> String {
    let Some(text) = options else {
        return format!("lang:vi_vn\nresourcePacks:[\"vanilla\",\"{HORIZON_PACK_ID}\"]\n");
    };
    let mut found = false;
    let mut out: Vec<String> = text
        .lines()
        .map(|line| {
            let Some(list) = line.strip_prefix("resourcePacks:") else { return line.to_owned() };
            found = true;
            let mut packs: Vec<String> =
                serde_json::from_str(list.trim()).unwrap_or_else(|_| vec!["vanilla".to_owned()]);
            if !packs.iter().any(|p| p == HORIZON_PACK_ID) {
                packs.push(HORIZON_PACK_ID.to_owned());
            }
            format!("resourcePacks:{}", serde_json::to_string(&packs).unwrap_or_default())
        })
        .collect();
    if !found {
        out.push(format!("resourcePacks:[\"vanilla\",\"{HORIZON_PACK_ID}\"]"));
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// Lần đầu chơi (chưa có options.txt): đặt sẵn ngôn ngữ Tiếng Việt. Người chơi đổi sau vẫn giữ.
pub async fn default_options(game_dir: &Path) -> Result<()> {
    let path = game_dir.join("options.txt");
    if tokio::fs::metadata(&path).await.is_err() {
        write_atomic(&path, b"lang:vi_vn\n").await?;
    }
    Ok(())
}

/// Ghi cấu hình cho mod từ branding (một nguồn duy nhất cho launcher lẫn trong game).
pub async fn write_config(
    game_dir: &Path,
    brand: &BrandConfig,
    brand_id: &str,
    ui_mode: UiMode,
    shade: ThemeShade,
    player_name: Option<&str>,
) -> Result<()> {
    let b = brand.brand(brand_id);
    let cfg = json!({
        "brandId": b.id,
        "brandName": b.name,
        "accent": b.accent,
        // Mod đổi logo theo chế độ giao diện của launcher (simple: xanh, cute: hồng).
        "uiMode": ui_mode,
        // Sáng / tối của chủ đề (mod chọn bảng màu screen/Theme theo cặp uiMode + themeShade).
        "themeShade": shade,
        "launcherVersion": crate::LAUNCHER_VERSION,
        // Tên tài khoản đang chơi (Horizon bản Luna hiện ở thanh trên màn hình chính; mod Java tự lấy từ game).
        "playerName": player_name.unwrap_or_default(),
        "servers": brand.servers.iter().map(|s| json!({
            "name": s.name,
            "address": s.address,
            "description": s.description,
        })).collect::<Vec<_>>(),
        "discordUrl": brand.ingame.discord_url,
        "discordLabel": brand.ingame.discord_label,
        "badgeApi": brand.ingame.badge_api,
        "disabledModules": brand.ingame.disabled_modules,
    });
    write_atomic(&game_dir.join("config").join("lunaclient.json"), &serde_json::to_vec_pretty(&cfg)?).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn them_pack_horizon_vao_options() {
        assert_eq!(
            with_horizon_pack(None),
            "lang:vi_vn\nresourcePacks:[\"vanilla\",\"file/lunaclient-horizon.zip\"]\n"
        );
        let old = "version:5023\nresourcePacks:[\"vanilla\",\"file/Faithful.zip\"]\nfov:0.0\n";
        let new = with_horizon_pack(Some(old));
        assert_eq!(
            new,
            "version:5023\nresourcePacks:[\"vanilla\",\"file/Faithful.zip\",\"file/lunaclient-horizon.zip\"]\nfov:0.0\n"
        );
        // Lần hai không đổi gì (launcher khỏi ghi lại tệp).
        assert_eq!(with_horizon_pack(Some(&new)), new);
        assert_eq!(
            with_horizon_pack(Some("fov:0.0")),
            "fov:0.0\nresourcePacks:[\"vanilla\",\"file/lunaclient-horizon.zip\"]\n"
        );
    }
}
