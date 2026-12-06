//! Horizon bản Luna: `horizon-client` build từ fork `D:\Others\LunaHorizon` (nhánh `luna`, LGPL-3.0) có giao diện LunaClient.
//!
//! Launcher vẫn cài bản Nightly CHÍNH THỨC của Horizon (xác minh bằng khoá Horizon, `release`/`verify`), rồi chỉ thay
//! file chạy game bằng bản Luna build ở ĐÚNG commit của Nightly đó. Thông tin nằm ở manifest trên máy chủ cập nhật:
//!
//! ```text
//! https://luna.asgmc.net/update/horizon/luna-horizon.json       ← Manifest (JSON)
//! https://luna.asgmc.net/update/horizon/luna-horizon.json.sig   ← chữ ký Ed25519 (base64) của signed_message(JSON)
//! ```
//!
//! - **Ghim bản**: có manifest thì launcher chỉ dùng Nightly `version` của manifest, không tự nhảy sang Nightly mới hơn
//!   (exe Luna chỉ chạy đúng bản đã build). GitHub chỉ giữ Nightly mới nhất, nên bản đã ghim cũ thì tải từ gương
//!   `officialMirror` (nguyên file Horizon, vẫn kiểm chữ ký Horizon).
//! - **Không có / lỗi manifest hay exe Luna** → chạy `horizon-client` chính thức (giao diện gốc), game vẫn chơi được.
//! - Khoá bí mật ở ngoài repo (`%LOCALAPPDATA%\LunaClientBuild\keys\horizon-luna.key`); ký bằng
//!   `cargo run -p luna-core --example horizon_luna_sign`, phát hành bằng `scripts/publish-horizon-luna.ps1`.
//! - **Đi kèm bộ cài** (Windows): `build-installer.ps1` nhét manifest + chữ ký + file nén exe Luna vào thư mục `horizon/`
//!   cạnh LunaClient.exe (Tauri resource). Launcher dùng file đi kèm thay vì tải khi SHA-256 khớp manifest đang dùng;
//!   chưa từng lấy được manifest (mạng lỗi lần đầu) thì dùng manifest đi kèm (vẫn kiểm chữ ký).

use std::{
    collections::BTreeMap,
    io::Read as _,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{
    InstalledBuild,
    release::{self, STAGE_BUILD, exe_name, platform_asset},
    verify,
};
use crate::{Core, Error, Result, download::ProgressFn, paths::write_atomic};

/// Khoá công khai Ed25519 (base64) ký manifest Luna. Nhiều khoá khi xoay khoá.
pub const LUNA_KEYS: &[&str] = &["GvYTftk3MGS+2ZpiCjh+w5KZ0RzezZ8xSy4JACn3CSw="];
/// Ghi đè địa chỉ manifest (chạy thử với máy chủ cục bộ); vẫn bắt buộc chữ ký của `LUNA_KEYS`.
pub const MANIFEST_ENV: &str = "LUNA_HORIZON_MANIFEST";
const MANIFEST_FILE: &str = "luna-horizon.json";
/// Tên exe bản Luna, đặt CẠNH exe chính thức trong thư mục build (game tìm DLL/wasm cạnh file chạy).
const LUNA_EXE: &str = "luna-horizon-client";
/// Dấu đã cài exe Luna (SHA-256 file nén) trong thư mục build.
const STAMP_FILE: &str = "luna-client.json";
const SMALL_LIMIT: usize = 1 << 20;
/// Ghi đè thư mục Horizon đi kèm bộ cài (chạy thử `horizon_smoke`).
pub const BUNDLED_ENV: &str = "LUNA_HORIZON_BUNDLED";
static BUNDLED_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Đặt thư mục Horizon đi kèm bộ cài (`<resource_dir>/horizon`), gọi một lần lúc mở app.
pub fn set_bundled_dir(dir: PathBuf) {
    let _ = BUNDLED_DIR.set(dir);
}

/// Thư mục Horizon đi kèm (chỉ khi có manifest trong đó).
fn bundled_dir() -> Option<PathBuf> {
    std::env::var_os(BUNDLED_ENV)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| BUNDLED_DIR.get().cloned())
        .filter(|d| d.join(MANIFEST_FILE).is_file())
}

fn file_sha256(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

/// Tên file cuối của URL, chỉ nhận tên thường (không thư mục, không `..`).
fn url_file_name(url: &str) -> Option<&str> {
    let name = url.rsplit('/').next()?;
    let ok = !name.is_empty()
        && name != "."
        && name != ".."
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    ok.then_some(name)
}

/// File nén exe Luna đi kèm bộ cài, nếu đúng file `asset` (kích thước + SHA-256).
async fn bundled_client(asset: &ClientAsset) -> Option<PathBuf> {
    let path = bundled_dir()?.join(url_file_name(&asset.url)?);
    let len = tokio::fs::metadata(&path).await.ok()?.len();
    if asset.size > 0 && len != asset.size {
        log::info!("Horizon bản Luna đi kèm bộ cài khác bản trên máy chủ: tải bản mới");
        return None;
    }
    let p = path.clone();
    let got = tokio::task::spawn_blocking(move || file_sha256(&p)).await.ok()?.ok()?;
    if got.eq_ignore_ascii_case(&asset.sha256) {
        Some(path)
    } else {
        log::warn!("Horizon bản Luna đi kèm bộ cài sai SHA-256: tải lại từ máy chủ");
        None
    }
}
/// Exe Horizon ~160 MB; chặn file giải nén phình bất thường.
const EXE_LIMIT: u64 = 1 << 30;

/// Thông điệp được ký: tiền tố cố định + nguyên văn JSON (không dùng chữ ký này cho việc khác được).
pub fn signed_message(body: &[u8]) -> Vec<u8> {
    let mut m = b"lunaclient horizon manifest v1\n".to_vec();
    m.extend_from_slice(body);
    m
}

pub fn luna_keys() -> Vec<VerifyingKey> {
    verify::parse_keys(LUNA_KEYS).expect("khoá Luna ghim cứng phải hợp lệ")
}

/// File chạy game bản Luna cho một nền tảng.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientAsset {
    /// File nén (.zip) chứa đúng một `horizon-client(.exe)`.
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub schema: u32,
    /// Nightly đã ghim, dạng `nightly-<ngày>-<commit>`.
    pub version: String,
    /// Tiêu đề release gốc (`Nightly 2026-11-18 · 0b14f8a`), cần để kiểm chữ ký v2 của Horizon khi tải từ gương.
    pub title: String,
    /// Commit của fork đã build (để đối chiếu mã nguồn công khai theo LGPL).
    #[serde(default)]
    pub fork_commit: String,
    /// Khoá = tên file build chính thức của nền tảng (`release::platform_asset`, vd. `horizon-windows-x64.zip`).
    #[serde(default)]
    pub clients: BTreeMap<String, ClientAsset>,
    /// Thư mục gương (kết thúc bằng `/`) chứa file Nightly chính thức của `version`; trống = chỉ tải từ GitHub.
    #[serde(default)]
    pub official_mirror: Option<String>,
    /// Gói Horizon TRỌN BỘ dựng từ fork (CI GitHub của repo fork), khoá = tên file build của nền tảng như `clients`.
    /// Dùng cho nền tảng không còn bản chính thức để tải (repo Horizon gốc 404 từ 25/11/2026, gương chỉ có Windows):
    /// có mục cho máy này thì cài thẳng gói này thay cho Nightly chính thức + exe Luna.
    #[serde(default)]
    pub full: BTreeMap<String, ClientAsset>,
    /// Lúc dựng gói exe trong `clients` (giây Unix; manifest cũ = 0). Bộ cài mang gói MỚI HƠN máy chủ (cùng `version`) thì
    /// launcher dùng gói đi kèm thay vì tải bản cũ trên máy chủ ([`prefer_bundled`]).
    #[serde(default)]
    pub client_built: u64,
}

/// Gói Horizon đi kèm bộ cài có được dùng thay manifest `current` (máy chủ / đã lưu) không: cùng bản Nightly, có exe cho máy
/// này, và dựng sau.
pub fn prefer_bundled(current: &Manifest, bundled: &Manifest, platform: &str) -> bool {
    bundled.version == current.version
        && bundled.clients.contains_key(platform)
        && bundled.client_built > current.client_built
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// `https://host/` của một địa chỉ (mọi URL trong manifest phải cùng gốc với manifest).
fn origin(url: &str) -> Option<String> {
    let u = reqwest::Url::parse(url).ok()?;
    (u.scheme() == "https" || u.host_str() == Some("127.0.0.1")).then(|| u.origin().ascii_serialization() + "/")
}

impl Manifest {
    /// Kiểm chữ ký rồi mới đọc JSON; sai bất kỳ chỗ nào → từ chối cả manifest.
    pub fn verify(body: &[u8], sig_text: &str, keys: &[VerifyingKey], manifest_url: &str) -> Result<Self> {
        let msg = signed_message(body);
        let ok = sig_text
            .lines()
            .filter_map(|l| STANDARD.decode(l.trim()).ok())
            .filter_map(|raw| Signature::from_slice(&raw).ok())
            .any(|sig| keys.iter().any(|k| k.verify_strict(&msg, &sig).is_ok()));
        if !ok {
            return Err(Error::msg("Chữ ký manifest Horizon bản Luna không khớp khoá của LunaClient: bỏ qua"));
        }
        let m: Manifest = serde_json::from_slice(body)
            .map_err(|e| Error::msg(format!("Manifest Horizon bản Luna không đọc được: {e}")))?;
        let bad = |why: &str| Error::msg(format!("Manifest Horizon bản Luna không hợp lệ: {why}"));
        if m.schema != 1 {
            return Err(bad("schema lạ"));
        }
        if verify::build_version_from_title(&m.title).as_deref() != Some(m.version.as_str()) {
            return Err(bad("version không khớp title"));
        }
        let root = origin(manifest_url).ok_or_else(|| bad("địa chỉ manifest phải là https"))?;
        for c in m.clients.values().chain(m.full.values()) {
            if !c.url.starts_with(&root) || !is_hex64(&c.sha256) {
                return Err(bad("file client nằm ngoài máy chủ cập nhật hoặc thiếu SHA-256"));
            }
        }
        if let Some(base) = &m.official_mirror
            && (!base.starts_with(&root) || !base.ends_with('/'))
        {
            return Err(bad("gương nằm ngoài máy chủ cập nhật"));
        }
        Ok(m)
    }

    /// File client bản Luna của máy này (nếu có).
    pub fn client_for_platform(&self) -> Option<&ClientAsset> {
        self.clients.get(platform_asset().ok()?)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Stamp {
    sha256: String,
}

/// Đọc manifest + chữ ký từ tệp rồi kiểm (sai → `None`, ghi log).
async fn read_verified(body: &Path, sig: &Path, keys: &[VerifyingKey], url: &str, what: &str) -> Option<Manifest> {
    let body = tokio::fs::read(body).await.ok()?;
    let sig = tokio::fs::read(sig).await.ok()?;
    Manifest::verify(&body, &String::from_utf8_lossy(&sig), keys, url)
        .inspect_err(|e| log::warn!("Manifest Horizon bản Luna {what} không hợp lệ: {e}"))
        .ok()
}

async fn fetch_small(http: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    let res = http.get(url).header("Cache-Control", "no-cache").send().await?.error_for_status()?;
    if res.content_length().is_some_and(|n| n as usize > SMALL_LIMIT) {
        return Err(Error::msg("File manifest lớn bất thường"));
    }
    let bytes = res.bytes().await?;
    if bytes.len() > SMALL_LIMIT {
        return Err(Error::msg("File manifest lớn bất thường"));
    }
    Ok(bytes.to_vec())
}

/// Giải nén `horizon-client(.exe)` duy nhất trong `zip` ra `dest`.
fn extract_client(zip_path: &std::path::Path, dest: &std::path::Path) -> Result<()> {
    let want = exe_name("horizon-client");
    let mut zip = zip::ZipArchive::new(std::fs::File::open(zip_path)?)?;
    let mut found = None;
    for i in 0..zip.len() {
        let e = zip.by_index(i)?;
        let name = e.name().map(|c| c.into_owned()).unwrap_or_default();
        if !e.is_dir() && name.rsplit(['/', '\\']).next() == Some(want.as_str()) {
            if found.is_some() {
                return Err(Error::msg("File nén Horizon bản Luna có nhiều horizon-client"));
            }
            found = Some(i);
        }
    }
    let i = found.ok_or_else(|| Error::msg(format!("File nén Horizon bản Luna thiếu {want}")))?;
    let mut entry = zip.by_index(i)?;
    if entry.size() > EXE_LIMIT {
        return Err(Error::msg("horizon-client bản Luna lớn bất thường"));
    }
    let tmp = dest.with_extension("part");
    let mut f = std::fs::File::create(&tmp)?;
    std::io::copy(&mut (&mut entry).take(EXE_LIMIT), &mut f)?;
    drop(f);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&tmp, dest)?;
    Ok(())
}

impl Core {
    fn horizon_luna_url(&self) -> Option<String> {
        std::env::var(MANIFEST_ENV)
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| Some(self.brand.horizon_luna_url.clone()).filter(|s| !s.trim().is_empty()))
    }

    /// Manifest Luna đã xác minh. `refresh` = tải bản mới từ máy chủ (lỗi mạng → dùng bản đã lưu, cũng kiểm lại chữ ký).
    /// `None` = chưa từng có manifest hợp lệ (khi đó chạy Horizon chính thức như trước).
    pub async fn horizon_luna_manifest(&self, refresh: bool) -> Option<Manifest> {
        let m = self.horizon_luna_manifest_inner(refresh).await?;
        // Bộ cài mới hơn bản trên máy chủ (thử trước khi phát hành, hoặc máy chủ chưa cập nhật): dùng gói đi kèm.
        if let (Some(dir), Ok(platform)) = (bundled_dir(), release::platform_asset())
            && let Some(url) = self.horizon_luna_url()
            && let Some(b) =
                read_verified(&dir.join(MANIFEST_FILE), &dir.join(format!("{MANIFEST_FILE}.sig")), &luna_keys(), &url, "đi kèm bộ cài")
                    .await
            && prefer_bundled(&m, &b, platform)
        {
            log::info!("Dùng Horizon bản Luna đi kèm bộ cài (mới hơn máy chủ, fork {})", b.fork_commit.get(..10).unwrap_or(""));
            return Some(b);
        }
        Some(m)
    }

    async fn horizon_luna_manifest_inner(&self, refresh: bool) -> Option<Manifest> {
        let url = self.horizon_luna_url()?;
        let keys = luna_keys();
        let cache = self.paths.horizon_dir().join(MANIFEST_FILE);
        let cache_sig = self.paths.horizon_dir().join(format!("{MANIFEST_FILE}.sig"));
        if refresh {
            let fetched = async {
                let body = fetch_small(&self.http, &url).await?;
                let sig = fetch_small(&self.http, &format!("{url}.sig")).await?;
                let m = Manifest::verify(&body, &String::from_utf8_lossy(&sig), &keys, &url)?;
                write_atomic(&cache, &body).await?;
                write_atomic(&cache_sig, &sig).await?;
                Ok::<_, Error>(m)
            }
            .await;
            match fetched {
                Ok(m) => return Some(m),
                Err(e) => log::warn!("Không lấy được manifest Horizon bản Luna ({e}), dùng bản đã lưu nếu có"),
            }
        }
        if let Some(m) = read_verified(&cache, &cache_sig, &keys, &url, "đã lưu").await {
            return Some(m);
        }
        let dir = bundled_dir()?;
        read_verified(&dir.join(MANIFEST_FILE), &dir.join(format!("{MANIFEST_FILE}.sig")), &keys, &url, "đi kèm bộ cài")
            .await
    }

    /// Cài bản Nightly đã ghim: gói Luna trọn bộ nếu manifest có cho máy này; không thì từ GitHub nếu đó vẫn là bản mới
    /// nhất, không nữa thì từ gương.
    pub(crate) async fn horizon_install_pinned(
        &self,
        m: &Manifest,
        progress: &ProgressFn,
    ) -> Result<(release::BuildInfo, PathBuf)> {
        if let Some(full) = release::platform_asset().ok().and_then(|a| m.full.get(a).map(|f| (a, f))) {
            log::info!("Cài Horizon bản Luna trọn bộ {} ({})", m.version, full.0);
            return release::install_luna_full(&self.http, &self.paths, m, full.0, full.1, progress).await;
        }
        let rel = match release::fetch_latest(&self.http).await {
            Ok(r) if r.version == m.version => r,
            other => {
                let Some(base) = &m.official_mirror else {
                    return Err(match other {
                        Err(e) => e,
                        Ok(r) => Error::msg(format!(
                            "GitHub đã sang {} và manifest Luna không có gương cho {}",
                            r.version, m.version
                        )),
                    });
                };
                log::info!("Tải Horizon {} đã ghim từ gương {base}", m.version);
                release::Release::mirror(&m.title, base)?
            }
        };
        release::install(&self.http, &self.paths, &rel, progress).await
    }

    /// Exe `horizon-client` bản Luna cho `build` (tải + kiểm SHA-256 + giải nén lần đầu). `None` = dùng exe chính thức:
    /// chưa có manifest, manifest ghim bản khác, chưa build cho máy này, hoặc tải lỗi (đã ghi log).
    pub async fn horizon_luna_client(&self, build: &InstalledBuild, progress: &ProgressFn) -> Option<PathBuf> {
        let m = self.horizon_luna_manifest(false).await?;
        if m.version != build.info.version {
            log::info!("Horizon bản Luna đang ghim {}, bản đã cài là {}: dùng giao diện gốc", m.version, build.info.version);
            return None;
        }
        let Some(asset) = m.client_for_platform() else {
            log::info!("Chưa có Horizon bản Luna cho máy này: dùng giao diện gốc");
            return None;
        };
        let exe = build.dir.join(exe_name(LUNA_EXE));
        let stamp_path = build.dir.join(STAMP_FILE);
        let stamp: Option<Stamp> =
            tokio::fs::read(&stamp_path).await.ok().and_then(|b| serde_json::from_slice(&b).ok());
        if exe.is_file() && stamp.is_some_and(|s| s.sha256.eq_ignore_ascii_case(&asset.sha256)) {
            return Some(exe);
        }
        let result = async {
            // File đi kèm bộ cài (đúng SHA-256) thì khỏi tải; không thì tải về thư mục tạm rồi xoá sau khi giải nén.
            let (archive, downloaded) = match bundled_client(asset).await {
                Some(p) => {
                    log::info!("Dùng Horizon bản Luna đi kèm bộ cài ({})", p.display());
                    (p, false)
                }
                None => {
                    let archive = self.paths.horizon_downloads_dir().join(format!("{}-luna-client.zip", m.version));
                    release::download_checked(
                        &self.http,
                        &asset.url,
                        "Horizon bản Luna",
                        asset.size,
                        &archive,
                        &asset.sha256,
                        progress,
                    )
                    .await?;
                    (archive, true)
                }
            };
            let (a, e) = (archive.clone(), exe.clone());
            let r = tokio::task::spawn_blocking(move || extract_client(&a, &e))
                .await
                .map_err(|e| Error::msg(format!("Lỗi giải nén Horizon bản Luna: {e}")))?;
            if downloaded {
                let _ = tokio::fs::remove_file(&archive).await;
            }
            r?;
            write_atomic(&stamp_path, &serde_json::to_vec(&Stamp { sha256: asset.sha256.to_ascii_lowercase() })?)
                .await
        }
        .await;
        crate::download::report(progress, STAGE_BUILD, 1, 1);
        match result {
            Ok(()) => Some(exe),
            Err(e) => {
                log::warn!("Không cài được Horizon bản Luna ({e}): dùng giao diện gốc");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::{Signer, SigningKey};

    use super::*;

    const URL: &str = "https://luna.asgmc.net/update/horizon/luna-horizon.json";

    #[test]
    fn goi_di_kem_moi_hon_thi_dung() {
        let base: Manifest = serde_json::from_slice(&body("https://luna.asgmc.net/a.zip", None)).unwrap();
        assert_eq!(base.client_built, 0, "manifest cũ không có clientBuilt");
        let mut newer = base.clone();
        newer.client_built = 1_800_000_000;
        let p = "horizon-windows-x64.zip";
        assert!(prefer_bundled(&base, &newer, p));
        assert!(!prefer_bundled(&newer, &base, p), "máy chủ mới hơn → tải như thường");
        assert!(!prefer_bundled(&newer, &newer, p));
        let mut other = newer.clone();
        other.version = "nightly-2026-12-01-abcdef0".into();
        assert!(!prefer_bundled(&base, &other, p), "khác bản Nightly → không dùng");
        assert!(!prefer_bundled(&base, &newer, "horizon-linux-x86_64.tar.gz"), "không có exe cho máy này");
    }

    fn body(client_url: &str, mirror: Option<&str>) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "schema": 1,
            "version": "nightly-2026-11-18-0b14f8a",
            "title": "Nightly 2026-11-18 · 0b14f8a",
            "forkCommit": "78ceac1833",
            "clients": { "horizon-windows-x64.zip": { "url": client_url, "sha256": "a".repeat(64), "size": 5 } },
            "officialMirror": mirror,
        }))
        .unwrap()
    }

    fn sign(sk: &SigningKey, b: &[u8]) -> String {
        STANDARD.encode(sk.sign(&signed_message(b)).to_bytes())
    }

    #[test]
    fn khoa_ghim_hop_le() {
        assert!(!luna_keys().is_empty());
    }

    #[test]
    fn manifest_dung_chu_ky_thi_nhan() {
        let sk = SigningKey::from_bytes(&[3u8; 32]);
        let keys = [sk.verifying_key()];
        let b = body("https://luna.asgmc.net/update/horizon/x.zip", Some("https://luna.asgmc.net/update/horizon/m/"));
        let m = Manifest::verify(&b, &sign(&sk, &b), &keys, URL).unwrap();
        assert_eq!(m.version, "nightly-2026-11-18-0b14f8a");
        assert_eq!(m.clients.len(), 1);
    }

    #[test]
    fn manifest_sai_chu_ky_hoac_bi_sua_thi_tu_choi() {
        let sk = SigningKey::from_bytes(&[3u8; 32]);
        let other = SigningKey::from_bytes(&[4u8; 32]);
        let b = body("https://luna.asgmc.net/x.zip", None);
        assert!(Manifest::verify(&b, &sign(&other, &b), &[sk.verifying_key()], URL).is_err());
        let mut sua = b.clone();
        sua.push(b' ');
        assert!(Manifest::verify(&sua, &sign(&sk, &b), &[sk.verifying_key()], URL).is_err());
    }

    #[test]
    fn manifest_khong_cho_tro_ra_may_chu_khac() {
        let sk = SigningKey::from_bytes(&[3u8; 32]);
        let keys = [sk.verifying_key()];
        let b = body("https://evil.example/x.zip", None);
        assert!(Manifest::verify(&b, &sign(&sk, &b), &keys, URL).is_err());
        let b = body("https://luna.asgmc.net/x.zip", Some("https://evil.example/m/"));
        assert!(Manifest::verify(&b, &sign(&sk, &b), &keys, URL).is_err());
        // Chữ ký đúng nhưng manifest đặt ở http (không phải máy cục bộ) → từ chối.
        let b = body("http://luna.asgmc.net/x.zip", None);
        assert!(Manifest::verify(&b, &sign(&sk, &b), &keys, "http://luna.asgmc.net/a.json").is_err());
    }

    #[test]
    fn goi_tron_bo_phai_cung_may_chu() {
        let sk = SigningKey::from_bytes(&[3u8; 32]);
        let keys = [sk.verifying_key()];
        let make = |url: &str| {
            serde_json::to_vec(&serde_json::json!({
                "schema": 1,
                "version": "nightly-2026-11-18-0b14f8a",
                "title": "Nightly 2026-11-18 · 0b14f8a",
                "full": { "horizon-macos-arm64.zip": { "url": url, "sha256": "b".repeat(64), "size": 9 } },
            }))
            .unwrap()
        };
        let b = make("https://luna.asgmc.net/update/horizon/luna-full-macos-arm64.zip");
        let m = Manifest::verify(&b, &sign(&sk, &b), &keys, URL).unwrap();
        assert_eq!(m.full.len(), 1);
        assert!(m.clients.is_empty());
        let b = make("https://evil.example/full.zip");
        assert!(Manifest::verify(&b, &sign(&sk, &b), &keys, URL).is_err());
    }

    #[test]
    fn ten_file_url_chi_nhan_ten_thuong() {
        assert_eq!(
            url_file_name("https://luna.asgmc.net/update/horizon/luna-horizon-client-nightly-2026-11-18-0b14f8a-windows-x64.zip"),
            Some("luna-horizon-client-nightly-2026-11-18-0b14f8a-windows-x64.zip")
        );
        assert_eq!(url_file_name("https://luna.asgmc.net/update/horizon/.."), None);
        assert_eq!(url_file_name("https://luna.asgmc.net/update/horizon/"), None);
        assert_eq!(url_file_name("https://luna.asgmc.net/a%2F..%5Cb.zip"), None);
        assert_eq!(url_file_name(r"https://luna.asgmc.net/a\b.zip"), None);
    }

    #[test]
    fn sha256_file_dung() {
        let p = std::env::temp_dir().join(format!("luna-hz-sha-{}", std::process::id()));
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(file_sha256(&p).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn giai_nen_dung_mot_exe() {
        let dir = std::env::temp_dir().join(format!("luna-hz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let zp = dir.join("c.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&zp).unwrap());
            z.start_file(format!("x/{}", exe_name("horizon-client")), zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut z, b"exe").unwrap();
            z.finish().unwrap();
        }
        let out = dir.join(exe_name(LUNA_EXE));
        extract_client(&zp, &out).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), b"exe");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
