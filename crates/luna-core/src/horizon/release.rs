//! Tìm, tải, xác minh và giải nén một bản build Horizon từ GitHub release `nightly` của horizon-rust/horizon.

use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, Utc};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use super::verify::{self, SignatureKind};
use crate::{
    Error, Result,
    download::{self, ProgressFn},
    paths::{Paths, write_atomic},
};

pub const REPO: &str = "horizon-rust/horizon";
pub const RELEASE_API: &str = "https://api.github.com/repos/horizon-rust/horizon/releases/tags/nightly";
/// Mọi file tải từ release phải nằm dưới tiền tố này (GitHub chuyển hướng sang CDN thì reqwest tự theo).
const DOWNLOAD_PREFIX: &str = "https://github.com/horizon-rust/horizon/releases/download/";
/// Giai đoạn tiến độ khi tải bản build (done/total tính bằng byte).
pub const STAGE_BUILD: &str = "horizon";
/// Chặn file nhỏ (danh sách checksum, chữ ký) phình to bất thường.
const SMALL_LIMIT: u64 = 1 << 20;

#[derive(Debug, Deserialize)]
struct GhRelease {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct GhAsset {
    name: String,
    #[serde(default)]
    size: u64,
    browser_download_url: String,
}

/// Bản phát hành Nightly mới nhất đã đọc từ GitHub (chưa xác minh).
#[derive(Debug, Clone)]
pub struct Release {
    pub title: String,
    /// `nightly-<ngày>-<commit>`, suy từ tiêu đề (đã kiểm tra nghiêm ngặt).
    pub version: String,
    pub published_at: Option<String>,
    assets: Vec<GhAsset>,
    /// Mọi địa chỉ tải phải bắt đầu bằng tiền tố này (GitHub, hoặc gương của LunaClient — vẫn kiểm chữ ký Horizon).
    prefix: String,
}

/// Siêu dữ liệu một bản build đã cài (`builds/<phiên bản>/build.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildInfo {
    pub version: String,
    pub title: String,
    pub asset: String,
    pub sha256: String,
    pub signature: SignatureKind,
    #[serde(default)]
    pub published_at: Option<String>,
    pub installed_at: DateTime<Utc>,
}

/// Tên file build cho máy này (theo bảng trong launch-guide.md).
pub fn asset_name_for(os: &str, arch: &str) -> Result<&'static str> {
    match (os, arch) {
        ("windows", "x86_64") => Ok("horizon-windows-x64.zip"),
        ("windows", "aarch64") => Ok("horizon-windows-arm64.zip"),
        ("linux", "x86_64") => Ok("horizon-linux-x86_64.tar.gz"),
        ("macos", "aarch64") => Ok("horizon-macos-arm64.zip"),
        ("macos", "x86_64") => Ok("horizon-macos-x64.zip"),
        _ => Err(Error::msg(format!("Horizon chưa có bản build cho máy này ({os}/{arch})."))),
    }
}

pub fn platform_asset() -> Result<&'static str> {
    asset_name_for(std::env::consts::OS, std::env::consts::ARCH)
}

/// Tên file chạy game / chuẩn bị trong thư mục build.
pub fn exe_name(base: &str) -> String {
    if cfg!(windows) { format!("{base}.exe") } else { base.to_owned() }
}

/// Đọc release `nightly` mới nhất từ GitHub.
pub async fn fetch_latest(http: &reqwest::Client) -> Result<Release> {
    let res = http
        .get(RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?
        .error_for_status()
        .map_err(|e| Error::msg(format!("Không đọc được bản phát hành Horizon trên GitHub: {e}")))?;
    let gh: GhRelease = res.json().await?;
    let title = gh.name.unwrap_or_default();
    let version = verify::build_version_from_title(&title).ok_or_else(|| {
        Error::msg(format!("Tiêu đề bản phát hành Horizon không đúng dạng \"Nightly <ngày> · <commit>\": {title:?}"))
    })?;
    Ok(Release { title, version, published_at: gh.published_at, assets: gh.assets, prefix: DOWNLOAD_PREFIX.to_owned() })
}

impl Release {
    /// Một bản Nightly CŨ đặt trên gương của LunaClient (`luna::Manifest::official_mirror`), khi GitHub đã sang bản mới
    /// (release `nightly` chỉ giữ bản mới nhất). Gương chứa nguyên `SHA256SUMS` + `SHA256SUMS.v2.sig` + file build của
    /// Horizon, nên `install` vẫn xác minh bằng khoá phát hành của Horizon như khi tải từ GitHub (gương không tự ký được).
    pub fn mirror(title: &str, base: &str) -> Result<Self> {
        let version = verify::build_version_from_title(title)
            .ok_or_else(|| Error::msg(format!("Tiêu đề Nightly trong manifest Luna không hợp lệ: {title:?}")))?;
        // http chỉ cho máy cục bộ (chạy thử với scripts/publish-horizon-luna.ps1 -BaseUrl http://127.0.0.1:…/).
        let secure = base.starts_with("https://") || base.starts_with("http://127.0.0.1:");
        if !secure || !base.ends_with('/') {
            return Err(Error::msg("Địa chỉ gương Horizon phải là https và kết thúc bằng /"));
        }
        let assets = [platform_asset()?, "SHA256SUMS", "SHA256SUMS.v2.sig"]
            .into_iter()
            .map(|name| GhAsset { name: name.to_owned(), size: 0, browser_download_url: format!("{base}{name}") })
            .collect();
        Ok(Self { title: title.to_owned(), version, published_at: None, assets, prefix: base.to_owned() })
    }

    fn asset(&self, name: &str) -> Result<&GhAsset> {
        let a = self
            .assets
            .iter()
            .find(|a| a.name == name)
            .ok_or_else(|| Error::msg(format!("Bản phát hành Horizon không có file {name}")))?;
        if !a.browser_download_url.starts_with(&self.prefix) {
            return Err(Error::msg(format!("Địa chỉ tải {name} không nằm trong kho {REPO} hay gương đã ký: từ chối")));
        }
        Ok(a)
    }

    fn has(&self, name: &str) -> bool {
        self.assets.iter().any(|a| a.name == name)
    }
}

async fn fetch_small(http: &reqwest::Client, a: &GhAsset) -> Result<Vec<u8>> {
    if a.size > SMALL_LIMIT {
        return Err(Error::msg(format!("{} lớn bất thường ({} byte): từ chối", a.name, a.size)));
    }
    let bytes = http.get(&a.browser_download_url).send().await?.error_for_status()?.bytes().await?;
    if bytes.len() as u64 > SMALL_LIMIT {
        return Err(Error::msg(format!("{} lớn bất thường: từ chối", a.name)));
    }
    Ok(bytes.to_vec())
}

/// Tải một file lớn vào `dest`, tính SHA-256 ngay khi tải; sai checksum thì xoá file và báo lỗi.
async fn download_verified(
    http: &reqwest::Client,
    a: &GhAsset,
    dest: &Path,
    expected_sha256: &str,
    progress: &ProgressFn,
) -> Result<()> {
    download_checked(http, &a.browser_download_url, &a.name, a.size, dest, expected_sha256, progress).await
}

/// Tải `url` vào `dest`, tính SHA-256 ngay khi tải; sai checksum thì xoá file và báo lỗi. Tiến độ ở stage `horizon`.
pub(crate) async fn download_checked(
    http: &reqwest::Client,
    url: &str,
    name: &str,
    size: u64,
    dest: &Path,
    expected_sha256: &str,
    progress: &ProgressFn,
) -> Result<()> {
    if let Some(p) = dest.parent() {
        tokio::fs::create_dir_all(p).await?;
    }
    let res = http.get(url).send().await?.error_for_status()?;
    let total = res.content_length().filter(|n| *n > 0).unwrap_or(size);
    let mut file = tokio::fs::File::create(dest).await?;
    let mut hasher = Sha256::new();
    let mut done = 0u64;
    let mut last_report = 0u64;
    let mut body = res.bytes_stream();
    while let Some(chunk) = body.next().await {
        let chunk = chunk?;
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        done += chunk.len() as u64;
        if done - last_report >= (1 << 20) {
            last_report = done;
            download::report(progress, STAGE_BUILD, done, total.max(done));
        }
    }
    file.flush().await?;
    drop(file);
    let got = hex::encode(hasher.finalize());
    if !got.eq_ignore_ascii_case(expected_sha256) {
        let _ = tokio::fs::remove_file(dest).await;
        return Err(Error::Checksum(format!("{name}: SHA-256 {got} khác với giá trị đã ký {expected_sha256}")));
    }
    download::report(progress, STAGE_BUILD, done, total.max(done));
    Ok(())
}

/// Cài bản build (nếu chưa có): tải checksum + chữ ký → xác minh chữ ký → tải file → kiểm SHA-256 → giải nén.
/// Trả về siêu dữ liệu và thư mục build. Đã có sẵn `builds/<phiên bản>/build.json` thì dùng lại.
pub async fn install(
    http: &reqwest::Client,
    paths: &Paths,
    release: &Release,
    progress: &ProgressFn,
) -> Result<(BuildInfo, PathBuf)> {
    let dir = paths.horizon_build_dir(&release.version);
    if let Ok(bytes) = tokio::fs::read(dir.join("build.json")).await
        && let Ok(info) = serde_json::from_slice::<BuildInfo>(&bytes)
    {
        return Ok((info, dir));
    }

    let asset_name = platform_asset()?;
    let asset = release.asset(asset_name)?.clone();
    let sums = fetch_small(http, release.asset("SHA256SUMS")?).await?;
    let sig_v2 = match release.has("SHA256SUMS.v2.sig") {
        true => {
            Some(String::from_utf8_lossy(&fetch_small(http, release.asset("SHA256SUMS.v2.sig")?).await?).into_owned())
        }
        false => None,
    };
    let sig_v1 = match release.has("SHA256SUMS.sig") {
        true => Some(String::from_utf8_lossy(&fetch_small(http, release.asset("SHA256SUMS.sig")?).await?).into_owned()),
        false => None,
    };
    let signature =
        verify::verify_release(&release.title, &sums, sig_v2.as_deref(), sig_v1.as_deref(), &verify::trusted_keys())?;
    if signature == SignatureKind::Channel {
        log::warn!(
            "Bản Horizon {} chỉ có chữ ký kênh (không có v2), vẫn hợp lệ nhưng không chống được phát lại bản cũ",
            release.version
        );
    }
    let sums_text = std::str::from_utf8(&sums).map_err(|_| Error::msg("SHA256SUMS không phải văn bản"))?;
    let expected = verify::expected_hash(sums_text, asset_name)?;

    let archive = paths.horizon_downloads_dir().join(format!("{}-{asset_name}", release.version));
    download::report(progress, STAGE_BUILD, 0, asset.size.max(1));
    download_verified(http, &asset, &archive, &expected, progress).await?;

    // Giải nén vào thư mục tạm rồi đổi tên, để không bao giờ có thư mục build dở dang.
    let tmp = paths.horizon_builds_dir().join(format!("{}.tmp", release.version));
    let _ = tokio::fs::remove_dir_all(&tmp).await;
    tokio::fs::create_dir_all(&tmp).await?;
    let (a2, t2) = (archive.clone(), tmp.clone());
    let extracted = tokio::task::spawn_blocking(move || extract_archive(&a2, &t2))
        .await
        .map_err(|e| Error::msg(format!("Lỗi giải nén Horizon: {e}")))?;
    if let Err(e) = extracted {
        let _ = tokio::fs::remove_dir_all(&tmp).await;
        return Err(e);
    }
    for exe in ["horizon-client", "horizon-prepare"] {
        if !tmp.join(exe_name(exe)).is_file() {
            let _ = tokio::fs::remove_dir_all(&tmp).await;
            return Err(Error::msg(format!("Bản Horizon tải về thiếu {} (file nén lạ)", exe_name(exe))));
        }
    }
    let info = BuildInfo {
        version: release.version.clone(),
        title: release.title.clone(),
        asset: asset_name.to_owned(),
        sha256: expected,
        signature,
        published_at: release.published_at.clone(),
        installed_at: Utc::now(),
    };
    write_atomic(&tmp.join("build.json"), &serde_json::to_vec_pretty(&info)?).await?;
    let _ = tokio::fs::remove_dir_all(&dir).await;
    tokio::fs::rename(&tmp, &dir).await?;
    let _ = tokio::fs::remove_file(&archive).await;
    Ok((info, dir))
}

/// Cài gói Horizon bản Luna trọn bộ `asset_name` của manifest `m` (đã kiểm chữ ký): tải, kiểm SHA-256, giải nén vào thư
/// mục build như bản chính thức (`build.json` ghi chữ ký `Luna`).
pub(crate) async fn install_luna_full(
    http: &reqwest::Client,
    paths: &Paths,
    m: &super::luna::Manifest,
    asset_name: &str,
    asset: &super::luna::ClientAsset,
    progress: &ProgressFn,
) -> Result<(BuildInfo, PathBuf)> {
    let dir = paths.horizon_build_dir(&m.version);
    if let Ok(bytes) = tokio::fs::read(dir.join("build.json")).await
        && let Ok(info) = serde_json::from_slice::<BuildInfo>(&bytes)
        && info.sha256.eq_ignore_ascii_case(&asset.sha256)
    {
        return Ok((info, dir));
    }
    let archive = paths.horizon_downloads_dir().join(format!("{}-luna-{asset_name}", m.version));
    download_checked(http, &asset.url, "Horizon bản Luna", asset.size, &archive, &asset.sha256, progress).await?;
    let tmp = paths.horizon_builds_dir().join(format!("{}.tmp", m.version));
    let _ = tokio::fs::remove_dir_all(&tmp).await;
    tokio::fs::create_dir_all(&tmp).await?;
    let (a2, t2) = (archive.clone(), tmp.clone());
    let extracted = tokio::task::spawn_blocking(move || extract_archive(&a2, &t2))
        .await
        .map_err(|e| Error::msg(format!("Lỗi giải nén Horizon bản Luna: {e}")))?;
    if let Err(e) = extracted {
        let _ = tokio::fs::remove_dir_all(&tmp).await;
        return Err(e);
    }
    for exe in ["horizon-client", "horizon-prepare"] {
        if !tmp.join(exe_name(exe)).is_file() {
            let _ = tokio::fs::remove_dir_all(&tmp).await;
            return Err(Error::msg(format!("Gói Horizon bản Luna thiếu {} (file nén lạ)", exe_name(exe))));
        }
    }
    let info = BuildInfo {
        version: m.version.clone(),
        title: m.title.clone(),
        asset: asset_name.to_owned(),
        sha256: asset.sha256.to_ascii_lowercase(),
        signature: SignatureKind::Luna,
        published_at: None,
        installed_at: Utc::now(),
    };
    write_atomic(&tmp.join("build.json"), &serde_json::to_vec_pretty(&info)?).await?;
    let _ = tokio::fs::remove_dir_all(&dir).await;
    tokio::fs::rename(&tmp, &dir).await?;
    let _ = tokio::fs::remove_file(&archive).await;
    Ok((info, dir))
}

// ───────────────────────── giải nén ─────────────────────────

/// Đường dẫn tương đối an toàn (không tuyệt đối, không `..`) sau khi bỏ `strip` thành phần đầu.
pub(crate) fn safe_relative(name: &str, strip: usize) -> Option<PathBuf> {
    let p = Path::new(name);
    let mut out = PathBuf::new();
    for (i, c) in p.components().enumerate() {
        match c {
            Component::Normal(part) => {
                if i >= strip {
                    out.push(part);
                }
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Có đúng một thư mục gốc chung cho mọi mục không (file zip của Horizon chứa `horizon-windows-x64/…`).
pub(crate) fn common_root<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    let mut root: Option<String> = None;
    for n in names {
        let mut comps = Path::new(n).components().filter(|c| !matches!(c, Component::CurDir));
        let Some(Component::Normal(first)) = comps.next() else { return false };
        let first = first.to_string_lossy().into_owned();
        // Một mục nằm thẳng ở gốc (không có thư mục cha) thì không có thư mục chung.
        if comps.next().is_none() && !n.ends_with('/') {
            return false;
        }
        match &root {
            None => root = Some(first),
            Some(r) if *r == first => {}
            Some(_) => return false,
        }
    }
    root.is_some()
}

fn extract_archive(archive: &Path, dest: &Path) -> Result<()> {
    let name = archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if name.ends_with(".zip") { extract_zip(archive, dest) } else { extract_tar_gz(archive, dest) }
}

fn extract_zip(archive: &Path, dest: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?)?;
    let names: Vec<String> =
        (0..zip.len()).filter_map(|i| zip.name_for_index(i).and_then(|r| r.ok()).map(|c| c.into_owned())).collect();
    let strip = usize::from(common_root(names.iter().map(String::as_str)));
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let entry_name = entry.name().map(|c| c.into_owned()).unwrap_or_default();
        let Some(rel) = safe_relative(&entry_name, strip) else {
            if entry_name.trim_end_matches('/').is_empty() || entry.is_dir() {
                continue;
            }
            return Err(Error::msg(format!("File nén Horizon chứa đường dẫn không an toàn: {entry_name}")));
        };
        let out = dest.join(&rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p)?;
        }
        let mode = entry.unix_mode();
        let mut f = std::fs::File::create(&out)?;
        std::io::copy(&mut entry, &mut f)?;
        drop(f);
        set_mode(&out, mode);
    }
    Ok(())
}

fn extract_tar_gz(archive: &Path, dest: &Path) -> Result<()> {
    let open = || -> Result<tar::Archive<flate2::read::GzDecoder<std::fs::File>>> {
        Ok(tar::Archive::new(flate2::read::GzDecoder::new(std::fs::File::open(archive)?)))
    };
    let mut names = Vec::new();
    for e in open()?.entries()? {
        let e = e?;
        let mut n = e.path()?.to_string_lossy().replace('\\', "/");
        if e.header().entry_type().is_dir() && !n.ends_with('/') {
            n.push('/');
        }
        names.push(n);
    }
    let strip = usize::from(common_root(names.iter().map(String::as_str)));
    for e in open()?.entries()? {
        let mut e = e?;
        let raw = e.path()?.to_string_lossy().into_owned();
        let kind = e.header().entry_type();
        let Some(rel) = safe_relative(&raw, strip) else {
            if kind.is_dir() || raw.trim_matches(['/', '.']).is_empty() {
                continue;
            }
            return Err(Error::msg(format!("File nén Horizon chứa đường dẫn không an toàn: {raw}")));
        };
        let out = dest.join(&rel);
        if kind.is_dir() {
            std::fs::create_dir_all(&out)?;
        } else if kind.is_file() {
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p)?;
            }
            let mode = e.header().mode().ok();
            e.unpack(&out)?;
            set_mode(&out, mode);
        }
        // Liên kết mềm/cứng bị bỏ qua: bản build chỉ cần file thường.
    }
    Ok(())
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: Option<u32>) {
    use std::os::unix::fs::PermissionsExt;
    if let Some(m) = mode {
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(m & 0o777));
    }
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: Option<u32>) {}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE: &str = include_str!("../../tests/fixtures/horizon/release-nightly.json");

    #[test]
    fn doc_release_that_tu_github() {
        let gh: GhRelease = serde_json::from_str(RELEASE).unwrap();
        let title = gh.name.clone().unwrap();
        assert_eq!(title, "Nightly 2026-11-18 · 0b14f8a");
        let rel = Release {
            version: verify::build_version_from_title(&title).unwrap(),
            title,
            published_at: gh.published_at,
            assets: gh.assets,
            prefix: DOWNLOAD_PREFIX.to_owned(),
        };
        assert_eq!(rel.version, "nightly-2026-11-18-0b14f8a");
        let a = rel.asset("horizon-windows-x64.zip").unwrap();
        assert!(a.size > 70_000_000);
        assert!(rel.has("SHA256SUMS.v2.sig") && rel.has("SHA256SUMS") && rel.has("SHA256SUMS.sig"));
        assert!(rel.asset("khong-co.zip").is_err());
    }

    #[test]
    fn tu_choi_dia_chi_tai_la() {
        let rel = Release {
            title: String::new(),
            version: String::new(),
            published_at: None,
            assets: vec![GhAsset {
                name: "x.zip".into(),
                size: 1,
                browser_download_url: "https://evil.example/x.zip".into(),
            }],
            prefix: DOWNLOAD_PREFIX.to_owned(),
        };
        assert!(rel.asset("x.zip").is_err());
    }

    #[test]
    fn guong_luna_chi_nhan_dia_chi_cua_guong() {
        let base = "https://luna.asgmc.net/update/horizon/nightly-2026-11-18-0b14f8a/";
        let rel = Release::mirror("Nightly 2026-11-18 · 0b14f8a", base).unwrap();
        assert_eq!(rel.version, "nightly-2026-11-18-0b14f8a");
        assert!(rel.asset("SHA256SUMS.v2.sig").unwrap().browser_download_url.starts_with(base));
        assert!(!rel.has("SHA256SUMS.sig"));
        assert!(Release::mirror("Nightly hôm qua", base).is_err());
        assert!(Release::mirror("Nightly 2026-11-18 · 0b14f8a", "http://x/").is_err());
        assert!(Release::mirror("Nightly 2026-11-18 · 0b14f8a", "https://x/khong-gach").is_err());
    }

    #[test]
    fn chon_file_theo_nen_tang() {
        assert_eq!(asset_name_for("windows", "x86_64").unwrap(), "horizon-windows-x64.zip");
        assert_eq!(asset_name_for("linux", "x86_64").unwrap(), "horizon-linux-x86_64.tar.gz");
        assert_eq!(asset_name_for("macos", "aarch64").unwrap(), "horizon-macos-arm64.zip");
        assert!(asset_name_for("freebsd", "x86_64").is_err());
    }

    #[test]
    fn duong_dan_giai_nen_an_toan() {
        assert_eq!(
            safe_relative("horizon-windows-x64/horizon-client.exe", 1),
            Some(PathBuf::from("horizon-client.exe"))
        );
        assert_eq!(safe_relative("a/b/c.txt", 0), Some(PathBuf::from("a/b/c.txt")));
        assert_eq!(safe_relative("horizon-windows-x64/", 1), None);
        assert_eq!(safe_relative("../x", 0), None);
        assert_eq!(safe_relative("a/../../x", 1), None);
        assert_eq!(safe_relative("/etc/passwd", 0), None);
        assert!(common_root(["h/", "h/a.exe", "h/exporters/x"]));
        assert!(common_root(["h/a.exe", "h/b/c"]));
        assert!(!common_root(["h/a.exe", "k/b"]));
        assert!(!common_root(["a.exe", "h/b"]));
    }

    #[test]
    fn giai_nen_zip_bo_thu_muc_goc_va_chan_zip_slip() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("luna-hz-zip-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let build = |entries: &[&str], path: &Path| {
            let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
            for e in entries {
                z.start_file(*e, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(b"x").unwrap();
            }
            z.finish().unwrap();
        };
        let ok = dir.join("ok.zip");
        build(&["root/horizon-client.exe", "root/exporters/manifest.json"], &ok);
        let out = dir.join("ok");
        extract_zip(&ok, &out).unwrap();
        assert!(out.join("horizon-client.exe").is_file() && out.join("exporters/manifest.json").is_file());
        let evil = dir.join("evil.zip");
        build(&["root/a.txt", "root/../../evil.txt"], &evil);
        assert!(extract_zip(&evil, &dir.join("evil")).is_err());
        assert!(!dir.join("evil.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
