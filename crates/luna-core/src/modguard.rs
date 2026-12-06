//! Tự tắt mod đã biết gây treo hoặc làm chậm game, chạy trước mỗi lần chơi (tắt được trong Cài đặt: `modGuard`).
//!
//! Khác chống gian lận (`anticheat.rs`, không tắt được, đưa jar vào cách ly): ở đây chỉ đổi tên `x.jar` → `x.jar.disabled`
//! như nút Bật/Tắt trong mục Mod, người chơi bật lại được bất cứ lúc nào (lần chơi sau launcher lại tắt nếu vẫn bật bảo vệ).
//! Nhận diện theo id trong `fabric.mod.json` / `quilt.mod.json` / `mods.toml`, không theo tên file.

use std::{
    io::Read,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{Core, Error, Result};

/// Một mod bị tắt và lý do (hiện cho người chơi).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GuardHit {
    pub file: String,
    pub mod_id: String,
    pub reason: String,
}

/// Mod gây lỗi đã kiểm chứng. Thêm mục mới: id chữ thường + lý do ngắn, nêu triệu chứng người chơi gặp.
const KNOWN_BAD: &[(&str, &str)] = &[
    // Log thật của người chơi 09/11 + 15/11/2026: "Extracting server pack …" trên Render thread rồi đứng hẳn.
    // Pack Wynncraft cố tình làm khó công cụ giải nén (header đa phần giả, mục khai 4 GB, ~38 000 mục) nên mod
    // giải nén mãi không xong trong khi game thường đọc pack đó chỉ vài giây.
    (
        "server-unpacker",
        "giải nén pack của server ngay trên luồng vẽ → đứng game khi vào server có pack lớn/được bảo vệ (vd. Wynncraft)",
    ),
    // Mỗi lần mở game chạy thêm một tiến trình Java riêng (CrashAssistantApp) song song: tốn RAM + CPU lúc khởi động,
    // trong khi launcher đã giữ log/crash report.
    ("crash_assistant", "chạy thêm một tiến trình Java song song với game → tốn RAM và CPU (launcher đã tự giữ log lỗi)"),
];

fn reason_for(id: &str) -> Option<&'static str> {
    let id = id.to_ascii_lowercase();
    KNOWN_BAD.iter().find(|(bad, _)| *bad == id).map(|(_, r)| *r)
}

/// Id mod chính của một jar (không đọc jar lồng: chỉ quan tâm mod người chơi thấy trong thư mục mods).
pub fn jar_mod_id(path: &Path) -> Result<Option<String>> {
    let file = std::fs::File::open(path)?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file))?;
    for name in ["fabric.mod.json", "quilt.mod.json", "META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        let Ok(mut f) = zip.by_name(name) else { continue };
        if f.size() > 1024 * 1024 {
            continue;
        }
        let mut text = String::new();
        if f.read_to_string(&mut text).is_err() {
            continue;
        }
        if let Some(id) = crate::anticheat::ids_from_manifest(name, &text).0.into_iter().next() {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// Tắt mọi mod trong `mods` có id nằm trong danh sách lỗi. Trả về danh sách đã tắt.
pub fn disable_known_bad(mods: &Path) -> Result<Vec<GuardHit>> {
    let mut hits = Vec::new();
    let Ok(rd) = std::fs::read_dir(mods) else { return Ok(hits) };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.to_ascii_lowercase().ends_with(".jar") || !e.path().is_file() {
            continue;
        }
        let id = match jar_mod_id(&e.path()) {
            Ok(Some(id)) => id,
            Ok(None) => continue,
            Err(err) => {
                log::warn!("Bảo vệ mod: không đọc được {name}: {err}");
                continue;
            }
        };
        let Some(reason) = reason_for(&id) else { continue };
        let dest: PathBuf = e.path().with_file_name(format!("{name}.disabled"));
        if dest.exists() {
            // Đã có bản tắt cùng tên (người chơi chép lại jar): bỏ bản đang bật, giữ bản tắt.
            std::fs::remove_file(e.path())?;
        } else {
            std::fs::rename(e.path(), &dest)?;
        }
        log::warn!("Bảo vệ mod: đã tắt {name} ({id}) — {reason}");
        hits.push(GuardHit { file: name, mod_id: id, reason: reason.to_owned() });
    }
    Ok(hits)
}

impl Core {
    /// Chạy bảo vệ mod cho một instance (gọi trước mỗi lần chơi nếu `settings.mod_guard`).
    pub async fn enforce_mod_guard(&self, instance_id: &str) -> Result<Vec<GuardHit>> {
        crate::instances::validate_id(instance_id)?;
        let dir = self.paths.game_dir(instance_id).join("mods");
        tokio::task::spawn_blocking(move || disable_known_bad(&dir)).await.map_err(|e| Error::msg(e.to_string()))?
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn write_jar(path: &Path, manifest: &str) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        z.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(manifest.as_bytes()).unwrap();
        z.finish().unwrap();
    }

    #[test]
    fn tat_server_unpacker_giu_mod_khac() {
        let dir = std::env::temp_dir().join(format!("luna-modguard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        write_jar(&dir.join("server-unpacker-1.4.1.jar"), r#"{"id":"server-unpacker"}"#);
        write_jar(&dir.join("renamed.jar"), r#"{"id":"crash_assistant"}"#);
        write_jar(&dir.join("sodium.jar"), r#"{"id":"sodium"}"#);

        let hits = disable_known_bad(&dir).unwrap();
        let mut ids: Vec<_> = hits.iter().map(|h| h.mod_id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["crash_assistant", "server-unpacker"]);
        assert!(dir.join("server-unpacker-1.4.1.jar.disabled").exists());
        assert!(!dir.join("server-unpacker-1.4.1.jar").exists());
        assert!(dir.join("sodium.jar").exists());
        // Chạy lại: không còn gì để tắt, file .disabled không bị đụng.
        assert!(disable_known_bad(&dir).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
