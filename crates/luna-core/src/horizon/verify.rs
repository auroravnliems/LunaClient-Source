//! Xác minh bản phát hành Horizon: chữ ký Ed25519 trên `SHA256SUMS` + SHA-256 của file tải về.
//!
//! Định dạng theo `docs/release-flow.md` ("Signed checksums") và `docs/security.md` ("Nightly signatures")
//! của horizon-rust/horizon, đối chiếu với `crates/horizon-release-sign/src/lib.rs`:
//! - `SHA256SUMS.sig`/`SHA256SUMS.v2.sig`: mỗi dòng là MỘT chữ ký Ed25519 dạng base64 (nhiều dòng khi đang xoay khoá);
//! - thông điệp được ký = `"horizon release <tag>\n"` + nguyên nội dung `SHA256SUMS`;
//! - `SHA256SUMS.v2.sig` ký cho đúng phiên bản của bản build (`nightly-<ngày>-<commit>`, lấy từ tiêu đề release
//!   `Nightly 2026-11-18 · 0b14f8a`) nên không thể mang bản Nightly cũ ra đóng giả bản mới;
//! - `SHA256SUMS.sig` (cũ) chỉ ký cho kênh `nightly` — chỉ dùng khi release không có chữ ký v2.

use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// Khoá công khai ghim cứng, từ `crates/horizon-release-sign/release-keys.txt` (base64, 32 byte).
pub const RELEASE_KEYS: &[&str] = &["MU4oiIQcCxkZvbwSjjXs7SySCuM6ywRQ3nGaJYZG0gw="];

/// Kênh Nightly: thông điệp của chữ ký cũ là `horizon release nightly`.
pub const CHANNEL: &str = "nightly";

/// Loại chữ ký đã xác minh được.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SignatureKind {
    /// Ký cho đúng phiên bản build (`SHA256SUMS.v2.sig`) — chống đóng giả bản cũ.
    Build,
    /// Chỉ ký cho kênh `nightly` (`SHA256SUMS.sig`) — release không có v2.
    Channel,
    /// Gói Horizon bản Luna trọn bộ (macOS/Linux): SHA-256 nằm trong manifest Luna đã kiểm chữ ký khoá LunaClient.
    Luna,
}

pub fn parse_keys(keys: &[&str]) -> Result<Vec<VerifyingKey>> {
    keys.iter()
        .map(|k| {
            let bytes =
                STANDARD.decode(k.trim()).map_err(|_| Error::msg("Khoá phát hành Horizon không phải base64"))?;
            let arr: [u8; 32] = bytes.try_into().map_err(|_| Error::msg("Khoá phát hành Horizon không đủ 32 byte"))?;
            VerifyingKey::from_bytes(&arr).map_err(|_| Error::msg("Khoá phát hành Horizon không hợp lệ"))
        })
        .collect()
}

pub fn trusted_keys() -> Vec<VerifyingKey> {
    parse_keys(RELEASE_KEYS).expect("khoá ghim cứng phải hợp lệ")
}

/// Thông điệp được ký: tag rồi tới nguyên văn danh sách checksum.
pub fn message(tag: &str, sums: &[u8]) -> Vec<u8> {
    let mut m = format!("horizon release {tag}\n").into_bytes();
    m.extend_from_slice(sums);
    m
}

/// Có dòng chữ ký nào (base64) do một trong các khoá ký đúng thông điệp `tag` + `sums` không.
pub fn signed_by_any(tag: &str, sums: &[u8], signature_text: &str, keys: &[VerifyingKey]) -> bool {
    let msg = message(tag, sums);
    signature_text
        .lines()
        .filter_map(|line| STANDARD.decode(line.trim()).ok())
        .filter_map(|raw| Signature::from_slice(&raw).ok())
        .any(|sig| keys.iter().any(|k| k.verify_strict(&msg, &sig).is_ok()))
}

fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10 && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
}

fn is_commit(s: &str) -> bool {
    (7..=40).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// Phiên bản của một Nightly theo tiêu đề release, nghiêm ngặt như launcher chính thức:
/// `Nightly 2026-11-18 · 0b14f8a` → `nightly-2026-11-18-0b14f8a`. Tiêu đề lạ → `None` (từ chối, không đoán theo ngày đăng).
pub fn build_version_from_title(title: &str) -> Option<String> {
    let (date, commit) = title.strip_prefix("Nightly ")?.split_once(" · ")?;
    (is_date(date) && is_commit(commit)).then(|| format!("{CHANNEL}-{date}-{commit}"))
}

/// Danh sách `(tên file, sha256 hex thường)` của `SHA256SUMS` (`<hex>  <tên>` hoặc `<hex> *<tên>`).
pub fn parse_sums(text: &str) -> Result<Vec<(String, String)>> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let bad = || Error::msg(format!("SHA256SUMS có dòng không đúng định dạng: {line:?}"));
            let (hex, name) = line.split_once(' ').ok_or_else(bad)?;
            let name = name.strip_prefix([' ', '*']).unwrap_or(name);
            if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) || name.is_empty() {
                return Err(bad());
            }
            Ok((name.to_owned(), hex.to_ascii_lowercase()))
        })
        .collect()
}

/// Xác minh chữ ký của danh sách checksum một bản Nightly và trả về loại chữ ký đã khớp.
///
/// Có `SHA256SUMS.v2.sig` thì BẮT BUỘC khớp (sai là từ chối, không lùi về chữ ký cũ).
/// Chỉ khi release không có v2 mới chấp nhận chữ ký kênh `nightly`.
pub fn verify_release(
    title: &str,
    sums: &[u8],
    sig_v2: Option<&str>,
    sig_channel: Option<&str>,
    keys: &[VerifyingKey],
) -> Result<SignatureKind> {
    let version = build_version_from_title(title).ok_or_else(|| {
        Error::msg(format!("Tiêu đề bản phát hành Horizon không đúng dạng \"Nightly <ngày> · <commit>\": {title:?}"))
    })?;
    if let Some(sig) = sig_v2 {
        return if signed_by_any(&version, sums, sig, keys) {
            Ok(SignatureKind::Build)
        } else {
            Err(sai_chu_ky(&version))
        };
    }
    match sig_channel {
        Some(sig) if signed_by_any(CHANNEL, sums, sig, keys) => Ok(SignatureKind::Channel),
        Some(_) => Err(sai_chu_ky(CHANNEL)),
        None => Err(Error::msg("Bản phát hành Horizon không có chữ ký (SHA256SUMS.sig): từ chối cài.")),
    }
}

fn sai_chu_ky(tag: &str) -> Error {
    Error::msg(format!(
        "Chữ ký của {tag} không khớp khoá phát hành của Horizon, nên không cài. File tải về có thể đã bị sửa."
    ))
}

/// SHA-256 đã được ký của `asset`.
pub fn expected_hash(sums_text: &str, asset: &str) -> Result<String> {
    parse_sums(sums_text)?
        .into_iter()
        .find(|(name, _)| name == asset)
        .map(|(_, hex)| hex)
        .ok_or_else(|| Error::msg(format!("{asset} không có trong danh sách checksum đã ký của Horizon")))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    const SUMS: &[u8] = include_bytes!("../../tests/fixtures/horizon/SHA256SUMS");
    const SIG_V1: &str = include_str!("../../tests/fixtures/horizon/SHA256SUMS.sig");
    const SIG_V2: &str = include_str!("../../tests/fixtures/horizon/SHA256SUMS.v2.sig");
    const TITLE: &str = "Nightly 2026-11-18 · 0b14f8a";

    #[test]
    fn tieu_de_thanh_phien_ban() {
        assert_eq!(build_version_from_title(TITLE).as_deref(), Some("nightly-2026-11-18-0b14f8a"));
        for bad in [
            "nightly 2026-11-18 · 0b14f8a",
            "Nightly 2026-11-18",
            "Nightly 2026-1-18 · 0b14f8a",
            "Nightly 2026-11-18 · XYZ",
            "Snapshot 2026-11-18 · 0b14f8a",
            "Nightly 2026-11-18 · 0b14f8a-x",
        ] {
            assert!(build_version_from_title(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn chu_ky_that_cua_horizon_khop_ca_hai_loai() {
        let keys = trusted_keys();
        assert!(signed_by_any("nightly-2026-11-18-0b14f8a", SUMS, SIG_V2, &keys), "v2 thật phải khớp");
        assert!(signed_by_any("nightly", SUMS, SIG_V1, &keys), "chữ ký kênh thật phải khớp");
        // Không lẫn lộn hai loại, không đóng giả bản khác.
        assert!(!signed_by_any("nightly", SUMS, SIG_V2, &keys));
        assert!(!signed_by_any("nightly-2026-11-18-0b14f8a", SUMS, SIG_V1, &keys));
        assert!(!signed_by_any("nightly-2026-11-17-0b14f8a", SUMS, SIG_V2, &keys));
    }

    #[test]
    fn verify_release_thuc_te() {
        let keys = trusted_keys();
        assert_eq!(verify_release(TITLE, SUMS, Some(SIG_V2), Some(SIG_V1), &keys).unwrap(), SignatureKind::Build);
        // Không có v2: lùi về chữ ký kênh.
        assert_eq!(verify_release(TITLE, SUMS, None, Some(SIG_V1), &keys).unwrap(), SignatureKind::Channel);
        // Có v2 nhưng sai thì KHÔNG lùi về chữ ký cũ.
        assert!(verify_release(TITLE, SUMS, Some(SIG_V1), Some(SIG_V1), &keys).is_err());
        // Tiêu đề của bản khác (phát lại bản cũ dưới tiêu đề mới).
        assert!(verify_release("Nightly 2026-11-25 · 0b14f8a", SUMS, Some(SIG_V2), None, &keys).is_err());
        // Sửa 1 byte danh sách checksum.
        let mut bad = SUMS.to_vec();
        bad[0] = if bad[0] == b'0' { b'1' } else { b'0' };
        assert!(verify_release(TITLE, &bad, Some(SIG_V2), Some(SIG_V1), &keys).is_err());
        // Không chữ ký nào.
        assert!(verify_release(TITLE, SUMS, None, None, &keys).is_err());
        // Khoá lạ không được chấp nhận.
        let other = SigningKey::from_bytes(&[9u8; 32]).verifying_key();
        assert!(verify_release(TITLE, SUMS, Some(SIG_V2), Some(SIG_V1), &[other]).is_err());
        // Tiêu đề không phân tích được.
        assert!(verify_release("Nightly hôm nay", SUMS, Some(SIG_V2), None, &keys).is_err());
    }

    #[test]
    fn nhieu_dong_chu_ky_khi_xoay_khoa() {
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let other = SigningKey::from_bytes(&[8u8; 32]);
        let sums = b"abc";
        let sign = |k: &SigningKey| STANDARD.encode(k.sign(&message("nightly-2026-11-18-0b14f8a", sums)).to_bytes());
        let text = format!("{}\n{}\n", sign(&other), sign(&sk));
        assert!(signed_by_any("nightly-2026-11-18-0b14f8a", sums, &text, &[sk.verifying_key()]));
        assert!(!signed_by_any("nightly-2026-11-18-0b14f8a", sums, "không phải base64\n", &[sk.verifying_key()]));
    }

    #[test]
    fn checksum_cua_file_zip_windows() {
        let text = std::str::from_utf8(SUMS).unwrap();
        assert_eq!(
            expected_hash(text, "horizon-windows-x64.zip").unwrap(),
            "74607966878e027ae98b0357ff6f3a4dd882e35349c665243dee2a7c5a76674e"
        );
        assert!(expected_hash(text, "khong-co.zip").is_err());
        assert!(parse_sums("xyz  file").is_err());
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
