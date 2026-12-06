//! Mod của Horizon (không phải mod Java): đọc, bật/tắt, thêm, gỡ — theo đúng quy ước của Horizon
//! (`docs/modding/src/start/installing.md`, `reference/manifest.md`, `horizon-mod-package/src/mod_list.rs`
//! của bản Nightly đang ghim):
//!
//! - Mod nội dung và mod WebAssembly (`.hmod`, hoặc thư mục có `horizon-mod.toml`) nằm ở `horizon-mods/`,
//!   game tự đọc khi khởi động.
//! - Mod native (`.hmod` có bảng `[native]` + mã Rust) nằm ở `horizon-native-mods/`, chỉ chạy khi đã được
//!   biên dịch vào game.
//! - Bật/tắt ghi ở `horizon-mods.txt` cạnh `options.txt`, dòng `mod.<id>:true|false`. Mod nội dung/WebAssembly
//!   mặc định TẮT (không có dòng = tắt); mod native mặc định BẬT (chỉ `false` mới là tắt).
//! - `.hnmod` (định dạng native cũ, có `horizon-native.json`) Horizon đã bỏ từ launcher 0.2.70: không chạy được,
//!   chỉ cho gỡ.

use std::{
    collections::HashMap,
    io::Read,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{Error, Result, paths::write_atomic};

/// Thư mục mod nội dung + WebAssembly (game tự đọc).
pub const DIR: &str = "horizon-mods";
/// Thư mục mod native (cần biên dịch vào game).
pub const NATIVE_DIR: &str = "horizon-native-mods";
/// Tệp bật/tắt mod, cạnh `options.txt`.
pub const LIST_FILE: &str = "horizon-mods.txt";
/// Tên manifest trong mỗi gói mod.
const MANIFEST: &str = "horizon-mod.toml";
/// Manifest không bao giờ lớn tới mức này; chặn gói cố tình làm đầy bộ nhớ.
const MANIFEST_MAX: u64 = 256 * 1024;

/// Loại mod Horizon, quyết định thư mục và cách bật/tắt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HorizonModKind {
    /// Chỉ có tài nguyên/dữ liệu.
    Content,
    /// Có `mod.wasm`, chạy trong hộp cát của game.
    Wasm,
    /// Mã Rust, phải biên dịch vào game.
    Native,
    /// `.hnmod` — định dạng cũ Horizon đã bỏ.
    Legacy,
    /// Không đọc được manifest.
    Invalid,
}

impl HorizonModKind {
    /// Thư mục đúng của loại này (mod hỏng/cũ thì để nguyên chỗ).
    fn home(self) -> Option<&'static str> {
        match self {
            Self::Content | Self::Wasm => Some(DIR),
            Self::Native => Some(NATIVE_DIR),
            Self::Legacy | Self::Invalid => None,
        }
    }
    /// Mặc định khi `horizon-mods.txt` không có dòng nào cho mod này.
    fn on_by_default(self) -> bool {
        self == Self::Native
    }
}

/// Thông tin một mod Horizon đã cài, gửi kèm `InstalledItem` cho giao diện.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HorizonMod {
    /// Id trong manifest (rỗng khi không đọc được).
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: HorizonModKind,
    /// Thư mục đang chứa tệp (`horizon-mods` hoặc `horizon-native-mods`).
    pub folder: String,
    /// Commit Horizon mà mod native ghim (`[native] horizon`).
    pub pin: Option<String>,
    /// Vì sao mod không chạy (hiện chữ đỏ ở giao diện).
    pub problem: Option<String>,
}

/// Một mod trong danh sách: tên tệp, dung lượng, bật/tắt, thông tin manifest.
#[derive(Debug, Clone)]
pub struct Listed {
    pub filename: String,
    pub size: u64,
    pub enabled: bool,
    pub info: HorizonMod,
}

const LEGACY_PROBLEM: &str = "Định dạng cũ (.hnmod) — Horizon đã bỏ, không chạy được ở bất kỳ launcher nào. \
     Hãy tải bản .hmod mới của mod (nhờ tác giả đăng lại).";
// Biên dịch mod native cần SDK của đúng bản Horizon, vốn chỉ phát hành trên GitHub horizon-rust/horizon —
// repo đó trả 404 từ 25/11/2026 (HANDOFF "Đợt 28/11/2026", việc 7) nên không launcher nào tải được SDK nữa.
const NATIVE_PROBLEM: &str = "Mod native (mã Rust): phải biên dịch vào game bằng bộ SDK của Horizon. Từ 25/11/2026 \
     Horizon đã gỡ mã nguồn và SDK khỏi GitHub nên chưa biên dịch được — mod này hiện CHƯA chạy trong game.";

// ───────────────────────────── đọc gói ─────────────────────────────

#[derive(Deserialize)]
struct Manifest {
    id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    native: Option<NativeTable>,
    #[serde(default)]
    wasm: Option<toml::Value>,
}

#[derive(Deserialize)]
struct NativeTable {
    #[serde(default)]
    horizon: Option<String>,
}

/// `horizon-native.json` của `.hnmod` cũ: chỉ để hiện tên/phiên bản.
#[derive(Deserialize)]
struct LegacyManifest {
    id: String,
    #[serde(default)]
    version: Option<String>,
}

fn is_valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Đọc một mục trong zip (giới hạn dung lượng).
fn zip_text(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<std::result::Result<String, String>> {
    let entry = zip.by_name(name).ok()?;
    if entry.size() > MANIFEST_MAX {
        return Some(Err(format!("{name} quá lớn")));
    }
    let mut s = String::new();
    Some(entry.take(MANIFEST_MAX).read_to_string(&mut s).map(|_| s).map_err(|e| e.to_string()))
}

fn invalid(folder: &str, why: String) -> HorizonMod {
    HorizonMod {
        id: String::new(),
        name: String::new(),
        version: String::new(),
        kind: HorizonModKind::Invalid,
        folder: folder.to_owned(),
        pin: None,
        problem: Some(format!("Không đọc được mod: {why}")),
    }
}

fn from_manifest(text: &str, folder: &str) -> HorizonMod {
    let m: Manifest = match toml::from_str(text) {
        Ok(m) => m,
        Err(e) => return invalid(folder, format!("{MANIFEST} sai cú pháp ({})", e.message())),
    };
    if !is_valid_id(&m.id) {
        return invalid(folder, format!("id \"{}\" không hợp lệ", m.id));
    }
    let (kind, pin) = match (&m.native, &m.wasm) {
        (Some(n), _) => (HorizonModKind::Native, n.horizon.clone()),
        (None, Some(_)) => (HorizonModKind::Wasm, None),
        (None, None) => (HorizonModKind::Content, None),
    };
    HorizonMod {
        name: m.name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| m.id.clone()),
        version: m.version.unwrap_or_default(),
        id: m.id,
        kind,
        folder: folder.to_owned(),
        pin,
        problem: (kind == HorizonModKind::Native).then(|| NATIVE_PROBLEM.to_owned()),
    }
}

/// Đọc manifest của một gói (`.hmod`/`.hnmod` hoặc thư mục mod). Không bao giờ lỗi: gói hỏng → `Invalid`.
pub fn read_package(path: &Path, folder: &str) -> HorizonMod {
    if path.is_dir() {
        return match std::fs::read_to_string(path.join(MANIFEST)) {
            Ok(t) => from_manifest(&t, folder),
            Err(e) => invalid(folder, format!("thư mục thiếu {MANIFEST} ({e})")),
        };
    }
    let legacy_ext = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("hnmod"));
    let mut zip = match std::fs::File::open(path).map_err(|e| e.to_string()).and_then(|f| {
        zip::ZipArchive::new(f).map_err(|e| format!("không phải tệp zip ({e})"))
    }) {
        Ok(z) => z,
        Err(e) if legacy_ext => {
            let mut m = invalid(folder, e);
            m.kind = HorizonModKind::Legacy;
            m.problem = Some(LEGACY_PROBLEM.to_owned());
            return m;
        }
        Err(e) => return invalid(folder, e),
    };
    // `.hnmod` (hoặc gói chỉ có horizon-native.json): định dạng cũ, chỉ lấy tên để hiện.
    let manifest = zip_text(&mut zip, MANIFEST);
    let legacy_json = if legacy_ext || manifest.is_none() { zip_text(&mut zip, "horizon-native.json") } else { None };
    if legacy_ext || legacy_json.is_some() {
        let legacy: Option<LegacyManifest> = legacy_json.and_then(|r| r.ok()).and_then(|j| serde_json::from_str(&j).ok());
        return HorizonMod {
            id: legacy.as_ref().map(|l| l.id.clone()).unwrap_or_default(),
            name: legacy.as_ref().map(|l| l.id.clone()).unwrap_or_default(),
            version: legacy.and_then(|l| l.version).unwrap_or_default(),
            kind: HorizonModKind::Legacy,
            folder: folder.to_owned(),
            pin: None,
            problem: Some(LEGACY_PROBLEM.to_owned()),
        };
    }
    match manifest {
        Some(Ok(t)) => from_manifest(&t, folder),
        Some(Err(e)) => invalid(folder, e),
        None => invalid(folder, format!("gói thiếu {MANIFEST}")),
    }
}

// ───────────────────────── horizon-mods.txt ─────────────────────────

/// Trạng thái `mod.<id>:true|false` trong `horizon-mods.txt` (các dòng khác — phím, giới hạn bộ nhớ — bỏ qua).
pub fn parse_states(text: &str) -> HashMap<String, bool> {
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.trim().split_once(':')?;
            let id = k.strip_prefix("mod.")?;
            match v.trim() {
                "true" => Some((id.to_owned(), true)),
                "false" => Some((id.to_owned(), false)),
                _ => None,
            }
        })
        .collect()
}

/// Đặt (`Some`) hoặc xoá (`None`) dòng `mod.<id>` của một mod, giữ nguyên mọi dòng khác và thứ tự của chúng.
pub fn set_state(text: &str, id: &str, state: Option<bool>) -> String {
    let key = format!("mod.{id}:");
    let mut out: Vec<String> = text.lines().filter(|l| !l.trim_start().starts_with(&key)).map(str::to_owned).collect();
    if let Some(on) = state {
        out.push(format!("mod.{id}:{on}"));
    }
    let mut s = out.join("\n");
    if !s.is_empty() {
        s.push('\n');
    }
    s
}

async fn read_list(game_dir: &Path) -> String {
    tokio::fs::read_to_string(game_dir.join(LIST_FILE)).await.unwrap_or_default()
}

async fn write_state(game_dir: &Path, id: &str, state: Option<bool>) -> Result<()> {
    let text = read_list(game_dir).await;
    let next = set_state(&text, id, state);
    if next != text {
        write_atomic(&game_dir.join(LIST_FILE), next.as_bytes()).await?;
    }
    Ok(())
}

// ───────────────────────────── thao tác ─────────────────────────────

fn is_package_name(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.ends_with(".hmod") || l.ends_with(".hnmod")
}

/// Liệt kê mod ở cả hai thư mục. Tệp đặt nhầm thư mục (vd. mod native chép vào `horizon-mods/`) được chuyển
/// sang đúng chỗ — đây là lỗi hay gặp nhất khi chép tay.
pub async fn list(game_dir: &Path) -> Result<Vec<Listed>> {
    let dir = game_dir.to_path_buf();
    let found = tokio::task::spawn_blocking(move || scan_and_place(&dir))
        .await
        .map_err(|e| Error::msg(e.to_string()))??;
    let states = parse_states(&read_list(game_dir).await);
    let mut out: Vec<Listed> = found
        .into_iter()
        .map(|(filename, size, info)| {
            let enabled = match info.kind {
                HorizonModKind::Legacy | HorizonModKind::Invalid => false,
                k => states.get(&info.id).copied().unwrap_or(k.on_by_default()),
            };
            Listed { filename, size, enabled, info }
        })
        .collect();
    out.sort_by_key(|l| if l.info.name.is_empty() { l.filename.to_lowercase() } else { l.info.name.to_lowercase() });
    Ok(out)
}

fn scan_and_place(game_dir: &Path) -> Result<Vec<(String, u64, HorizonMod)>> {
    let mut out = Vec::new();
    // Tệp vừa chuyển sang thư mục quét sau: đã có trong `out`, đừng liệt kê lần nữa.
    let mut moved: Vec<(&'static str, String)> = Vec::new();
    for folder in [DIR, NATIVE_DIR] {
        let Ok(rd) = std::fs::read_dir(game_dir.join(folder)) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let path = e.path();
            let is_dir = path.is_dir();
            if name.starts_with('.')
                || !(is_package_name(&name) || (is_dir && path.join(MANIFEST).is_file()))
                || moved.iter().any(|(f, n)| *f == folder && *n == name)
            {
                continue;
            }
            let mut info = read_package(&path, folder);
            // Đặt nhầm thư mục: chuyển sang đúng chỗ (trùng tên ở đích thì để nguyên + báo).
            if let Some(home) = info.kind.home()
                && home != folder
            {
                let dest_dir = game_dir.join(home);
                let dest = dest_dir.join(&name);
                if dest.exists() {
                    info.problem = Some(format!("Đặt nhầm thư mục {folder}/ và trùng tên với tệp trong {home}/ — hãy gỡ một bản."));
                } else if std::fs::create_dir_all(&dest_dir).and_then(|_| std::fs::rename(&path, &dest)).is_ok() {
                    log::info!("Mod Horizon {name}: chuyển {folder}/ → {home}/");
                    info.folder = home.to_owned();
                    moved.push((home, name.clone()));
                }
            }
            let size = if is_dir { 0 } else { e.metadata().map(|m| m.len()).unwrap_or(0) };
            out.push((name, size, info));
        }
    }
    Ok(out)
}

/// Đường dẫn của một mod theo tên tệp (tìm ở cả hai thư mục, native trước).
fn locate(game_dir: &Path, filename: &str) -> Option<PathBuf> {
    [NATIVE_DIR, DIR].iter().map(|d| game_dir.join(d).join(filename)).find(|p| p.exists())
}

fn folder_of(game_dir: &Path, path: &Path) -> &'static str {
    if path.starts_with(game_dir.join(NATIVE_DIR)) { NATIVE_DIR } else { DIR }
}

/// Bật/tắt một mod bằng `horizon-mods.txt` (không đổi tên tệp như mod Java).
pub async fn toggle(game_dir: &Path, filename: &str, enabled: bool) -> Result<()> {
    let path = locate(game_dir, filename).ok_or_else(|| Error::msg(format!("Không tìm thấy mod {filename}")))?;
    let info = read_package(&path, folder_of(game_dir, &path));
    match info.kind {
        HorizonModKind::Legacy => return Err(Error::msg(LEGACY_PROBLEM)),
        HorizonModKind::Invalid => {
            return Err(Error::msg(info.problem.unwrap_or_else(|| "Mod hỏng, không bật được.".into())));
        }
        _ => {}
    }
    write_state(game_dir, &info.id, Some(enabled)).await
}

/// Gỡ một mod (tệp hoặc thư mục) và xoá dòng bật/tắt của nó.
pub async fn remove(game_dir: &Path, filename: &str) -> Result<()> {
    let path = locate(game_dir, filename).ok_or_else(|| Error::msg(format!("Không tìm thấy mod {filename}")))?;
    let info = read_package(&path, folder_of(game_dir, &path));
    if path.is_dir() {
        tokio::fs::remove_dir_all(&path).await?;
    } else {
        tokio::fs::remove_file(&path).await?;
    }
    // Còn bản khác cùng id (vd. hai phiên bản) thì giữ dòng bật/tắt.
    if !info.id.is_empty() && !list(game_dir).await?.iter().any(|l| l.info.id == info.id) {
        write_state(game_dir, &info.id, None).await?;
    }
    Ok(())
}

/// Thêm một tệp `.hmod` người chơi chọn: đọc manifest, đặt đúng thư mục theo loại, bật luôn
/// (như launcher chính thức: "A mod installed from the launcher's Mods page turns on there").
/// Trả về tên hiển thị.
pub async fn import(game_dir: &Path, src: &Path, filename: &str) -> Result<HorizonMod> {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".hnmod") {
        return Err(Error::msg(format!("{filename}: {LEGACY_PROBLEM}")));
    }
    if !lower.ends_with(".hmod") {
        return Err(Error::msg(format!(
            "{filename}: Horizon chỉ nhận mod .hmod (mod Java .jar của Fabric/Forge không chạy trên Horizon)."
        )));
    }
    let p = src.to_path_buf();
    let info = tokio::task::spawn_blocking(move || read_package(&p, DIR)).await.map_err(|e| Error::msg(e.to_string()))?;
    let Some(home) = info.kind.home() else {
        return Err(Error::msg(format!("{filename}: {}", info.problem.unwrap_or_default())));
    };
    // Cùng id đã có dưới tên tệp khác → thay bản cũ để game không thấy hai bản (Horizon chỉ nạp một).
    let existing: Vec<Listed> = list(game_dir).await?.into_iter().filter(|l| l.info.id == info.id).collect();
    let dest_dir = game_dir.join(home);
    tokio::fs::create_dir_all(&dest_dir).await?;
    let dest = dest_dir.join(filename);
    let tmp = dest_dir.join(format!(".{filename}.part"));
    tokio::fs::copy(src, &tmp).await?;
    tokio::fs::rename(&tmp, &dest).await?;
    for old in existing.iter().filter(|l| l.filename != filename) {
        if let Some(p) = locate(game_dir, &old.filename) {
            let _ = if p.is_dir() { tokio::fs::remove_dir_all(&p).await } else { tokio::fs::remove_file(&p).await };
        }
    }
    write_state(game_dir, &info.id, Some(true)).await?;
    Ok(HorizonMod { folder: home.to_owned(), ..info })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn hmod(path: &Path, files: &[(&str, &str)]) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (n, body) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    const CONTENT: &str = "id = \"ruby\"\nname = \"Ruby\"\nversion = \"1.2\"\napi = \"0.2\"\n";
    const NATIVE: &str = "id = \"zoom\"\nname = \"Zoom\"\nversion = \"0.1\"\napi = \"0.2\"\n[native]\ngame = \"26.3\"\nhorizon = \"0b14f8acfd97fa2c750e42795249dcc981178ca4\"\nmixins = \"4342a0bfbe71d4d14185528d64e496d6022f16a1\"\n";
    const WASM: &str = "id = \"hud\"\nversion = \"2\"\n[wasm]\nsha512 = \"00\"\ntoolchain = \"1.99\"\n";

    #[test]
    fn doc_loai_mod_theo_manifest() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().join("ruby.hmod");
        hmod(&c, &[(MANIFEST, CONTENT)]);
        let n = d.path().join("zoom.hmod");
        hmod(&n, &[(MANIFEST, NATIVE), ("Cargo.toml", ""), ("src/lib.rs", "")]);
        let w = d.path().join("hud.hmod");
        hmod(&w, &[(MANIFEST, WASM), ("mod.wasm", "")]);
        let l = d.path().join("sodium_horizon-0.4.0.hnmod");
        hmod(&l, &[("horizon-native.json", r#"{"schema":1,"id":"sodium_horizon","version":"0.4.0"}"#)]);
        let bad = d.path().join("bad.hmod");
        std::fs::write(&bad, b"khong phai zip").unwrap();

        let rc = read_package(&c, DIR);
        assert_eq!((rc.kind, rc.id.as_str(), rc.name.as_str(), rc.version.as_str()), (HorizonModKind::Content, "ruby", "Ruby", "1.2"));
        assert!(rc.problem.is_none());
        let rn = read_package(&n, DIR);
        assert_eq!(rn.kind, HorizonModKind::Native);
        assert_eq!(rn.pin.as_deref(), Some("0b14f8acfd97fa2c750e42795249dcc981178ca4"));
        assert_eq!(read_package(&w, DIR).kind, HorizonModKind::Wasm);
        assert_eq!(read_package(&w, DIR).name, "hud", "thiếu name thì dùng id");
        let rl = read_package(&l, DIR);
        assert_eq!((rl.kind, rl.id.as_str(), rl.version.as_str()), (HorizonModKind::Legacy, "sodium_horizon", "0.4.0"));
        assert_eq!(read_package(&bad, DIR).kind, HorizonModKind::Invalid);
    }

    #[test]
    fn horizon_mods_txt_giu_dong_khac() {
        let text = "key.zoom.zoom:key.keyboard.c\nmod.ruby:true\nwasm.memory_cap_mib:512\nmod.zoom:false\n";
        let st = parse_states(text);
        assert_eq!(st.get("ruby"), Some(&true));
        assert_eq!(st.get("zoom"), Some(&false));
        let t2 = set_state(text, "ruby", Some(false));
        assert_eq!(t2, "key.zoom.zoom:key.keyboard.c\nwasm.memory_cap_mib:512\nmod.zoom:false\nmod.ruby:false\n");
        let t3 = set_state(&t2, "zoom", None);
        assert!(!t3.contains("mod.zoom"));
        assert!(t3.contains("key.zoom.zoom:key.keyboard.c"), "giữ phím của mod");
        assert_eq!(set_state("", "a", Some(true)), "mod.a:true\n");
        // `mod.ruby_x` không bị nhầm với `mod.ruby`.
        assert!(set_state("mod.ruby_x:true\n", "ruby", None).contains("mod.ruby_x:true"));
    }

    #[tokio::test]
    async fn liet_ke_chuyen_mod_native_dat_nham_va_mac_dinh_bat_tat() {
        let g = tempfile::tempdir().unwrap();
        let mods = g.path().join(DIR);
        std::fs::create_dir_all(&mods).unwrap();
        hmod(&mods.join("ruby.hmod"), &[(MANIFEST, CONTENT)]);
        hmod(&mods.join("zoom.hmod"), &[(MANIFEST, NATIVE)]);
        hmod(&mods.join("sodium_horizon-0.4.0.hnmod"), &[("horizon-native.json", r#"{"id":"sodium_horizon"}"#)]);
        std::fs::write(mods.join("ghi-chu.txt"), b"").unwrap();
        // Mod dạng thư mục.
        std::fs::create_dir_all(mods.join("pack_dir")).unwrap();
        std::fs::write(mods.join("pack_dir").join(MANIFEST), "id = \"pack_dir\"\n").unwrap();

        let l = list(g.path()).await.unwrap();
        let by = |id: &str| l.iter().find(|x| x.info.id == id).unwrap().clone();
        assert_eq!(l.len(), 4, "bỏ qua tệp không phải mod: {l:?}");
        assert!(!by("ruby").enabled, "mod nội dung mặc định tắt");
        assert!(by("zoom").enabled, "mod native mặc định bật");
        assert_eq!(by("zoom").info.folder, NATIVE_DIR);
        assert!(g.path().join(NATIVE_DIR).join("zoom.hmod").is_file(), "đã chuyển sang horizon-native-mods");
        assert!(!mods.join("zoom.hmod").exists());
        assert_eq!(by("sodium_horizon").info.kind, HorizonModKind::Legacy);
        assert!(!by("sodium_horizon").enabled);
        assert!(mods.join("sodium_horizon-0.4.0.hnmod").exists(), "mod cũ để nguyên chỗ");
        assert_eq!(by("pack_dir").info.kind, HorizonModKind::Content);

        toggle(g.path(), "ruby.hmod", true).await.unwrap();
        toggle(g.path(), "zoom.hmod", false).await.unwrap();
        let st = parse_states(&std::fs::read_to_string(g.path().join(LIST_FILE)).unwrap());
        assert_eq!((st.get("ruby"), st.get("zoom")), (Some(&true), Some(&false)));
        assert!(toggle(g.path(), "sodium_horizon-0.4.0.hnmod", true).await.is_err(), "không bật được .hnmod");
        let l = list(g.path()).await.unwrap();
        assert!(l.iter().find(|x| x.info.id == "ruby").unwrap().enabled);
        assert!(!l.iter().find(|x| x.info.id == "zoom").unwrap().enabled);

        remove(g.path(), "ruby.hmod").await.unwrap();
        assert!(!mods.join("ruby.hmod").exists());
        assert!(!std::fs::read_to_string(g.path().join(LIST_FILE)).unwrap().contains("mod.ruby"));
        remove(g.path(), "sodium_horizon-0.4.0.hnmod").await.unwrap();
        remove(g.path(), "pack_dir").await.unwrap();
        assert!(!mods.join("pack_dir").exists());
    }

    #[tokio::test]
    async fn them_tu_may_dat_dung_cho_va_thay_ban_cu() {
        let g = tempfile::tempdir().unwrap();
        let src = tempfile::tempdir().unwrap();
        let old = src.path().join("ruby-1.0.hmod");
        hmod(&old, &[(MANIFEST, "id = \"ruby\"\nversion = \"1.0\"\n")]);
        let new = src.path().join("ruby-1.2.hmod");
        hmod(&new, &[(MANIFEST, CONTENT)]);
        let nat = src.path().join("zoom.hmod");
        hmod(&nat, &[(MANIFEST, NATIVE)]);
        let leg = src.path().join("sodium_horizon-0.4.0.hnmod");
        hmod(&leg, &[("horizon-native.json", "{}")]);
        let jar = src.path().join("sodium.jar");
        std::fs::write(&jar, b"").unwrap();

        import(g.path(), &old, "ruby-1.0.hmod").await.unwrap();
        let m = import(g.path(), &new, "ruby-1.2.hmod").await.unwrap();
        assert_eq!((m.name.as_str(), m.folder.as_str()), ("Ruby", DIR));
        assert!(!g.path().join(DIR).join("ruby-1.0.hmod").exists(), "bản cũ cùng id bị thay");
        assert!(g.path().join(DIR).join("ruby-1.2.hmod").is_file());
        assert_eq!(import(g.path(), &nat, "zoom.hmod").await.unwrap().folder, NATIVE_DIR);
        assert!(g.path().join(NATIVE_DIR).join("zoom.hmod").is_file());
        let st = parse_states(&std::fs::read_to_string(g.path().join(LIST_FILE)).unwrap());
        assert_eq!((st.get("ruby"), st.get("zoom")), (Some(&true), Some(&true)), "thêm từ launcher = bật luôn");
        let e = import(g.path(), &leg, "sodium_horizon-0.4.0.hnmod").await.unwrap_err().to_string();
        assert!(e.contains("Định dạng cũ"), "{e}");
        assert!(import(g.path(), &jar, "sodium.jar").await.is_err());
        assert!(!g.path().join(DIR).join(".ruby-1.2.hmod.part").exists());
    }
}
