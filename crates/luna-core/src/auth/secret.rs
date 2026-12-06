//! Mã hoá token trước khi ghi xuống đĩa.
//!
//! Windows dùng DPAPI (gắn với tài khoản người dùng Windows): copy `accounts.json`
//! sang máy khác hay user khác thì không giải mã được.
//! Linux/macOS: AES-256-GCM với khoá ngẫu nhiên riêng mỗi máy, nằm trong `<thư mục dữ liệu>/.secret-key`
//! (quyền 0600 — chỉ chủ tài khoản đọc được). Copy riêng `accounts.json` đi nơi khác thì vô dụng.

use base64::{Engine, engine::general_purpose::STANDARD};

use crate::{Error, Result};

#[cfg(windows)]
fn protect(data: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
    };
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    // SAFETY: các con trỏ trỏ vào bộ nhớ hợp lệ trong suốt lời gọi; output do Windows cấp phát và được giải phóng bằng LocalFree.
    let ok = unsafe {
        if encrypt {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if ok == 0 {
        return Err(Error::msg("Không mã hoá/giải mã được token (DPAPI)"));
    }
    // SAFETY: Windows trả về vùng nhớ cbData byte tại pbData.
    let out = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe { LocalFree(output.pbData as _) };
    Ok(out)
}

/// Thư mục chứa khoá (đặt bởi `Core::new` theo thư mục dữ liệu đang dùng).
#[cfg(not(windows))]
static KEY_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

pub fn set_key_dir(dir: &std::path::Path) {
    #[cfg(not(windows))]
    {
        let _ = KEY_DIR.set(dir.to_path_buf());
    }
    #[cfg(windows)]
    let _ = dir;
}

#[cfg(not(windows))]
fn key() -> Result<[u8; 32]> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    static KEY: std::sync::OnceLock<[u8; 32]> = std::sync::OnceLock::new();
    if let Some(k) = KEY.get() {
        return Ok(*k);
    }
    let dir = KEY_DIR.get().cloned().unwrap_or_else(crate::paths::Paths::default_root);
    let path = dir.join(".secret-key");
    let k = match std::fs::read(&path) {
        Ok(b) if b.len() == 32 => {
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
            let mut k = [0u8; 32];
            k.copy_from_slice(&b);
            k
        }
        _ => {
            use aes_gcm::aead::{OsRng, rand_core::RngCore};
            let mut k = [0u8; 32];
            OsRng.fill_bytes(&mut k);
            std::fs::create_dir_all(&dir)?;
            // create_new: không bao giờ ghi đè khoá đang có (đè = mất mọi token đã lưu).
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path)?;
            f.write_all(&k)?;
            f.sync_all()?;
            k
        }
    };
    Ok(*KEY.get_or_init(|| k))
}

/// Định dạng: nonce 12 byte + bản mã (kèm tag 16 byte).
#[cfg(not(windows))]
fn protect(data: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    use aes_gcm::{
        Aes256Gcm, KeyInit, Nonce,
        aead::{Aead, AeadCore, OsRng},
    };
    let cipher = Aes256Gcm::new(&key()?.into());
    if encrypt {
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let mut out = nonce.to_vec();
        out.extend(cipher.encrypt(&nonce, data).map_err(|_| Error::msg("Không mã hoá được token"))?);
        Ok(out)
    } else {
        if data.len() < 12 + 16 {
            return Err(Error::msg("Token lưu bị hỏng"));
        }
        let (nonce, body) = data.split_at(12);
        cipher
            .decrypt(Nonce::from_slice(nonce), body)
            .map_err(|_| Error::msg("Không giải mã được token (khoá .secret-key đã đổi?) — hãy đăng nhập lại"))
    }
}

pub fn seal(plain: &str) -> Result<String> {
    Ok(STANDARD.encode(protect(plain.as_bytes(), true)?))
}

pub fn open(sealed: &str) -> Result<String> {
    let raw = STANDARD.decode(sealed).map_err(|e| Error::msg(format!("Token lưu bị hỏng: {e}")))?;
    String::from_utf8(protect(&raw, false)?).map_err(|e| Error::msg(e.to_string()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn roundtrip() {
        super::set_key_dir(&std::env::temp_dir().join("luna-secret-test"));
        let sealed = super::seal("bí mật").unwrap();
        assert_ne!(sealed, "bí mật");
        assert_eq!(super::open(&sealed).unwrap(), "bí mật");
    }
}
