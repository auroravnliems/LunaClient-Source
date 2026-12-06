//! Xem trước cosmetics 3D trong Tủ đồ: gói món đồ (giải nén sẵn cho giao diện) + skin của tài khoản đang chọn.
//!
//! - Gói: cùng định dạng mod trong game đọc (`RemoteCosmetics.java`): `cosmetic.json` + `cape.png` | `frames/NNN.png` |
//!   `model.json` + `texture.png` | `item.json` + `texture.png` (+ `frames/` = texture #1 động). Lưu đệm
//!   `<cache>/cosmetics/<id>-<version>.zip` (version luôn tăng khi món đổi → không bao giờ cũ).
//! - Skin: tài khoản Microsoft → skin thật (chỉ tải từ textures.minecraft.net); tài khoản offline (crack) → skin mặc định
//!   y như game chọn cho người đó (`DefaultPlayerSkin`: 18 skin, theo `UUID.hashCode()`), đọc từ jar game đã tải —
//!   launcher không mang sẵn ảnh của Mojang. Chưa tải bản game nào thì giao diện vẽ người mẫu trơn.

use std::io::Read;

use base64::Engine;
use serde::Serialize;
use serde_json::Value;

use crate::auth::{AccountKind, SkinModel};
use crate::{Core, Error, Result};

const MAX_PACK: usize = 16 << 20;
const MAX_FILE: u64 = 4 << 20;
const MAX_FRAMES: usize = 240;

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticPack {
    /// cape | head | back | shoulder | hip
    pub kind: String,
    /// `cosmetic.json` (có `placement` cho mô hình vật phẩm).
    pub meta: Value,
    pub model: Option<Value>,
    pub item: Option<Value>,
    /// `texture.png` (mô hình) hoặc `cape.png` (cape tĩnh), dạng data URL.
    pub texture: Option<String>,
    /// Khung động: cape động, hoặc texture #1 của mô hình vật phẩm.
    pub frames: Vec<String>,
    pub fps: u32,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSkin {
    /// data URL; None = không có (vẽ người mẫu trơn).
    pub url: Option<String>,
    pub slim: bool,
    /// account | default | none
    pub source: &'static str,
    pub name: String,
}

fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// Giải gói (giới hạn như mod: mỗi tệp ≤ 4 MB, ≤ 240 khung, chỉ tên tệp đã biết).
pub fn unpack(zip_bytes: &[u8]) -> Result<CosmeticPack> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).map_err(|e| Error::msg(format!("Gói hỏng: {e}")))?;
    let mut meta = None;
    let mut model = None;
    let mut item = None;
    let mut texture = None;
    let mut cape = None;
    let mut frames: Vec<(u32, Vec<u8>)> = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| Error::msg(format!("Gói hỏng: {e}")))?;
        let Ok(name) = f.name().map(|n| n.into_owned()) else { continue };
        let frame = name
            .strip_prefix("frames/")
            .and_then(|n| n.strip_suffix(".png"))
            .filter(|n| n.len() == 3 && n.chars().all(|c| c.is_ascii_digit()))
            .and_then(|n| n.parse::<u32>().ok());
        let known = matches!(name.as_str(), "cosmetic.json" | "model.json" | "item.json" | "texture.png" | "cape.png");
        if frame.is_none() && !known {
            continue;
        }
        if f.size() > MAX_FILE {
            return Err(Error::msg("Tệp trong gói quá lớn"));
        }
        let mut b = Vec::with_capacity(f.size() as usize);
        (&mut f).take(MAX_FILE + 1).read_to_end(&mut b)?;
        if b.len() as u64 > MAX_FILE {
            return Err(Error::msg("Tệp trong gói quá lớn"));
        }
        match (frame, name.as_str()) {
            (Some(n), _) => {
                if frames.len() >= MAX_FRAMES {
                    return Err(Error::msg("Gói có quá nhiều khung"));
                }
                frames.push((n, b));
            }
            (None, "cosmetic.json") => meta = Some(serde_json::from_slice::<Value>(&b)?),
            (None, "model.json") => model = Some(serde_json::from_slice::<Value>(&b)?),
            (None, "item.json") => item = Some(serde_json::from_slice::<Value>(&b)?),
            (None, "texture.png") => texture = Some(b),
            (None, _) => cape = Some(b),
        }
    }
    let meta = meta.ok_or_else(|| Error::msg("Gói thiếu cosmetic.json"))?;
    let kind = meta.get("kind").and_then(Value::as_str).unwrap_or_default().to_owned();
    frames.sort_by_key(|(n, _)| *n);
    let fps_default = if kind == "cape" { 20 } else { 10 };
    let fps = meta.get("fps").and_then(Value::as_u64).map(|f| f.clamp(1, 30) as u32).unwrap_or(fps_default);
    let frames: Vec<String> = frames.iter().map(|(_, b)| data_url(b)).collect();
    let pack = if kind == "cape" {
        if cape.is_none() && frames.is_empty() {
            return Err(Error::msg("Gói cape trống"));
        }
        CosmeticPack { kind, meta, model: None, item: None, texture: cape.map(|b| data_url(&b)), fps: if frames.is_empty() { 0 } else { fps }, frames }
    } else {
        if model.is_none() && item.is_none() || texture.is_none() {
            return Err(Error::msg("Gói mô hình thiếu model.json / item.json / texture.png"));
        }
        // Khung động chỉ dùng cho mô hình vật phẩm (texture #1).
        let frames = if item.is_some() { frames } else { Vec::new() };
        CosmeticPack { kind, meta, model: if item.is_some() { None } else { model }, item, texture: texture.map(|b| data_url(&b)), fps: if frames.is_empty() { 0 } else { fps }, frames }
    };
    Ok(pack)
}

/// `UUID.hashCode()` của Java cho uuid 32 hex.
fn java_uuid_hash(hex32: &str) -> Option<i32> {
    let v = u128::from_str_radix(hex32, 16).ok()?;
    let (msb, lsb) = ((v >> 64) as u64, v as u64);
    let hilo = msb ^ lsb;
    Some(((hilo >> 32) as i32) ^ (hilo as i32))
}

const DEFAULT_SKINS: [&str; 9] = ["alex", "ari", "efe", "kai", "makena", "noor", "steve", "sunny", "zuri"];

/// Skin mặc định game chọn cho uuid: (tên, slim). Thứ tự giống `DefaultPlayerSkin.DEFAULT_SKINS` (9 slim rồi 9 wide).
pub fn default_skin_for(hex32: &str) -> Option<(&'static str, bool)> {
    let h = java_uuid_hash(hex32)?;
    let i = h.rem_euclid(18) as usize;
    Some((DEFAULT_SKINS[i % 9], i < 9))
}

impl Core {
    /// Gói một món (tải về / lấy lưu đệm) đã giải sẵn cho giao diện xem trước.
    pub async fn cosmetic_pack(&self, id: &str, version: i64) -> Result<CosmeticPack> {
        if !valid_id(id) || version < 0 {
            return Err(Error::msg("Mã món đồ không hợp lệ"));
        }
        let dir = self.paths.cache_dir().join("cosmetics");
        let file = dir.join(format!("{id}-{version}.zip"));
        let bytes = match tokio::fs::read(&file).await {
            Ok(b) => b,
            Err(_) => {
                let base = self.brand.ingame.badge_api.trim().trim_end_matches('/').to_owned();
                if base.is_empty() {
                    return Err(Error::msg("Bản launcher này chưa có dịch vụ cosmetics"));
                }
                let res = self.http.get(format!("{base}/v1/cosmetics/file/{id}-{version}.zip")).send().await?;
                if !res.status().is_success() {
                    return Err(Error::msg(format!("Không tải được món đồ ({})", res.status().as_u16())));
                }
                let b = res.bytes().await?.to_vec();
                if b.len() > MAX_PACK {
                    return Err(Error::msg("Gói quá lớn"));
                }
                let _ = tokio::fs::create_dir_all(&dir).await;
                let tmp = file.with_extension("zip.part");
                if tokio::fs::write(&tmp, &b).await.is_ok() {
                    let _ = tokio::fs::rename(&tmp, &file).await;
                }
                b
            }
        };
        tokio::task::spawn_blocking(move || unpack(&bytes)).await.map_err(|e| Error::msg(e.to_string()))?
    }

    /// Skin của tài khoản đang chọn để mặc thử.
    pub async fn preview_skin(&self) -> Result<PreviewSkin> {
        let acc = self.accounts.lock().await.views().into_iter().find(|a| a.selected);
        let Some(acc) = acc else {
            return Ok(PreviewSkin { url: None, slim: false, source: "none", name: String::new() });
        };
        if acc.kind == AccountKind::Microsoft
            && let Some(url) = acc.skin_url.as_deref()
            && let Some(png) = self.fetch_skin(url).await
        {
            return Ok(PreviewSkin { url: Some(data_url(&png)), slim: acc.skin_model == SkinModel::Slim, source: "account", name: acc.name });
        }
        let id = acc.id.replace('-', "");
        let Some((skin, slim)) = default_skin_for(&id) else {
            return Ok(PreviewSkin { url: None, slim: false, source: "none", name: acc.name });
        };
        let versions = self.paths.versions_dir();
        let png = tokio::task::spawn_blocking(move || default_skin_png(&versions, skin, slim)).await.ok().flatten();
        Ok(match png {
            Some((png, slim)) => PreviewSkin { url: Some(data_url(&png)), slim, source: "default", name: acc.name },
            None => PreviewSkin { url: None, slim, source: "none", name: acc.name },
        })
    }

    /// Ảnh skin Mojang (chỉ textures.minecraft.net, ≤ 1 MB).
    async fn fetch_skin(&self, url: &str) -> Option<Vec<u8>> {
        let ok = url.starts_with("https://textures.minecraft.net/") || url.starts_with("http://textures.minecraft.net/");
        if !ok {
            return None;
        }
        let url = url.replacen("http://", "https://", 1);
        let res = self.http.get(url).send().await.ok()?;
        if !res.status().is_success() {
            return None;
        }
        let b = res.bytes().await.ok()?;
        (b.len() <= 1 << 20 && b.starts_with(b"\x89PNG")).then(|| b.to_vec())
    }
}

/// Đọc skin mặc định từ jar game đã tải (bản mới nhất có ảnh đó). Bản cũ (< 1.19.3) chỉ có steve / alex.
fn default_skin_png(versions: &std::path::Path, skin: &str, slim: bool) -> Option<(Vec<u8>, bool)> {
    let mut jars: Vec<(std::time::SystemTime, std::path::PathBuf)> = std::fs::read_dir(versions)
        .ok()?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let jar = e.path().join(format!("{id}.jar"));
            let t = std::fs::metadata(&jar).and_then(|m| m.modified()).ok()?;
            Some((t, jar))
        })
        .collect();
    jars.sort_by(|a, b| b.0.cmp(&a.0));
    let modern = format!("assets/minecraft/textures/entity/player/{}/{skin}.png", if slim { "slim" } else { "wide" });
    let legacy = if slim { "assets/minecraft/textures/entity/alex.png" } else { "assets/minecraft/textures/entity/steve.png" };
    for (_, jar) in jars.iter().take(12) {
        let Ok(f) = std::fs::File::open(jar) else { continue };
        let Ok(mut zip) = zip::ZipArchive::new(f) else { continue };
        for name in [modern.as_str(), legacy] {
            if let Ok(mut e) = zip.by_name(name)
                && e.size() <= MAX_FILE
            {
                let mut b = Vec::new();
                if e.read_to_end(&mut b).is_ok() {
                    return Some((b, slim));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bam_giong_java() {
        // new UUID(0x0123456789abcdefL, 0x1111111111111111L).hashCode():
        // hilo = 0x1032547698badcfe → 0x10325476 ^ 0x98badcfe = 0x88888888 (âm)
        assert_eq!(java_uuid_hash("0123456789abcdef1111111111111111"), Some(0x88888888u32 as i32));
        // Math.floorMod(-2004318072, 18) = 0 → ô đầu tiên: slim "alex".
        assert_eq!(default_skin_for("0123456789abcdef1111111111111111"), Some(("alex", true)));
        let (name, _) = default_skin_for("0123456789abcdef1111111111111111").unwrap();
        assert!(DEFAULT_SKINS.contains(&name));
        assert_eq!(java_uuid_hash("xyz"), None);
    }

    #[test]
    fn giai_goi() {
        use std::io::Write;
        let mut buf = Vec::new();
        {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("cosmetic.json", o).unwrap();
            z.write_all(br#"{"kind":"cape","fps":20}"#).unwrap();
            for n in ["frames/001.png", "frames/000.png"] {
                z.start_file(n, o).unwrap();
                z.write_all(n.as_bytes()).unwrap();
            }
            z.start_file("../evil.png", o).unwrap();
            z.write_all(b"x").unwrap();
            z.finish().unwrap();
        }
        let p = unpack(&buf).unwrap();
        assert_eq!(p.kind, "cape");
        assert_eq!(p.fps, 20);
        assert_eq!(p.frames.len(), 2);
        // Khung xếp theo số: 000 trước 001.
        let first = base64::engine::general_purpose::STANDARD.encode(b"frames/000.png");
        assert!(p.frames[0].ends_with(&first));
        assert!(unpack(b"not a zip").is_err());
    }
}
