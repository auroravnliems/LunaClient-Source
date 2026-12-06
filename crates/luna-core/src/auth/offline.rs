//! Tài khoản offline: UUID sinh giống hệt server chạy `online-mode=false`
//! (`UUID.nameUUIDFromBytes("OfflinePlayer:" + tên)`), để dữ liệu người chơi khớp với server.

use md5::{Digest, Md5};

use crate::{Error, Result};

pub fn offline_uuid(name: &str) -> String {
    let mut hash: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}").as_bytes()).into();
    hash[6] = (hash[6] & 0x0f) | 0x30; // phiên bản 3
    hash[8] = (hash[8] & 0x3f) | 0x80; // biến thể IETF
    hex::encode(hash)
}

/// Tên hợp lệ theo luật Minecraft: 3–16 ký tự, chỉ chữ Latin không dấu, số và `_`.
pub fn validate_name(name: &str) -> Result<()> {
    let ok = (3..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if ok {
        Ok(())
    } else {
        Err(Error::msg("Tên phải dài 3–16 ký tự, chỉ gồm chữ không dấu, số và dấu gạch dưới"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_java_name_uuid() {
        // Giá trị tham chiếu tính bằng Java: UUID.nameUUIDFromBytes("OfflinePlayer:Notch".getBytes(UTF_8))
        assert_eq!(offline_uuid("Notch"), "b50ad385829d3141a2167e7d7539ba7f");
    }

    #[test]
    fn name_rules() {
        assert!(validate_name("Luna_123").is_ok());
        assert!(validate_name("ab").is_err());
        assert!(validate_name("Tên có dấu").is_err());
    }
}
