//! Cho server biết người chơi đang dùng LunaClient (plugin `luna-detector`, placeholder `%lunaclient_using%`) — cùng
//! cách mod Java (`Hello.java`):
//! 1. Vào thế giới của server (gói `Login` lúc chơi, cả khi đổi server sau proxy Velocity): client báo kênh
//!    `lunaclient:hello` trong `minecraft:register` → plugin nhận `PlayerRegisterChannelEvent`.
//! 2. Server báo lại kênh đó (plugin đã cài): gửi một gói JSON `{brand, brandName, version, mc}` (chuỗi UTF-8 có độ dài
//!    VarInt đứng trước). Server không cài plugin thì chỉ nhận lời đăng ký kênh, không có gói JSON nào.

/// Kênh của plugin.
pub const CHANNEL: &str = "lunaclient:hello";
/// Kênh danh sách đăng ký (Bukkit `StandardMessenger`, Velocity).
pub const REGISTER: &str = "minecraft:register";
/// Bản game của Horizon (Minecraft Java 26.3).
const MC: &str = "26.3";

/// Thân gói `minecraft:register` của client: chỉ kênh Luna.
pub fn register_body() -> Vec<u8> {
    CHANNEL.as_bytes().to_vec()
}

/// Server có báo kênh Luna trong gói `minecraft:register` này không (danh sách tách bằng NUL).
pub fn announces(channel: &str, data: &[u8]) -> bool {
    channel == REGISTER && data.split(|&b| b == 0).any(|c| c.eq_ignore_ascii_case(CHANNEL.as_bytes()))
}

/// Thân gói `lunaclient:hello`: VarInt độ dài + JSON UTF-8.
pub fn hello_body(brand_id: &str, brand_name: &str, version: &str) -> Vec<u8> {
    let json = serde_json::json!({
        "brand": brand_id,
        "brandName": brand_name,
        "version": version,
        "mc": MC,
        "engine": "horizon",
    })
    .to_string();
    let mut out = Vec::with_capacity(json.len() + 5);
    let mut n = json.len() as u32;
    loop {
        let b = (n & 0x7F) as u8;
        n >>= 7;
        if n == 0 {
            out.push(b);
            break;
        }
        out.push(b | 0x80);
    }
    out.extend_from_slice(json.as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nhan_kenh_trong_danh_sach() {
        assert!(announces(REGISTER, b"bungeecord:main\0lunaclient:hello"));
        assert!(announces(REGISTER, b"LunaClient:Hello"));
        assert!(!announces(REGISTER, b"lunaclient:hello2"));
        assert!(!announces("minecraft:unregister", b"lunaclient:hello"));
    }

    #[test]
    fn goi_hello_co_do_dai_varint() {
        let b = hello_body("tachyon", "TachyonClient", "0.5.0");
        let (len, rest) = if b[0] & 0x80 == 0 { (b[0] as usize, &b[1..]) } else { ((b[0] & 0x7F) as usize | (b[1] as usize) << 7, &b[2..]) };
        assert_eq!(len, rest.len());
        let v: serde_json::Value = serde_json::from_slice(rest).unwrap();
        assert_eq!(v["brand"], "tachyon");
        assert_eq!(v["brandName"], "TachyonClient");
        assert_eq!(v["mc"], "26.3");
    }
}
