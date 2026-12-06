//! Server cài sẵn: ghi vào `servers.dat` của instance và hỏi trạng thái (Server List Ping).

use std::{collections::HashMap, path::Path, time::Duration};

use fastnbt::Value;
use serde::Serialize;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

use crate::{Error, Result, brand::PresetServer, paths::write_atomic};

fn str_field<'a>(v: &'a Value, key: &str) -> &'a str {
    match v {
        Value::Compound(m) => match m.get(key) {
            Some(Value::String(s)) => s,
            _ => "",
        },
        _ => "",
    }
}

/// Server cài sẵn đã nằm đúng thứ tự trên cùng, đúng tên chưa (để khỏi ghi file thừa).
fn is_pinned(existing: &[Value], presets: &[PresetServer]) -> bool {
    presets.len() <= existing.len()
        && presets.iter().zip(existing).all(|(p, v)| {
            str_field(v, "ip").eq_ignore_ascii_case(p.address.trim()) && str_field(v, "name") == p.name
        })
}

/// Ghim server cài sẵn lên đầu danh sách Multiplayer, giữ nguyên server người chơi tự thêm.
/// Trả về `true` nếu phải ghi lại file (người chơi đã kéo xuống, xoá hoặc đổi tên).
pub async fn sync_servers_dat(game_dir: &Path, presets: &[PresetServer]) -> Result<bool> {
    if presets.is_empty() {
        return Ok(false);
    }
    let path = game_dir.join("servers.dat");
    let existing: Vec<Value> = match tokio::fs::read(&path).await {
        Ok(bytes) => match fastnbt::from_bytes::<Value>(&bytes) {
            Ok(Value::Compound(mut root)) => match root.remove("servers") {
                Some(Value::List(list)) => list,
                _ => Vec::new(),
            },
            _ => Vec::new(),
        },
        Err(_) => Vec::new(),
    };
    if is_pinned(&existing, presets) {
        return Ok(false);
    }
    let ip_of = |v: &Value| str_field(v, "ip").to_ascii_lowercase();

    let mut servers = Vec::new();
    for p in presets {
        let addr = p.address.trim().to_ascii_lowercase();
        // Giữ icon/tuỳ chọn resource pack mà game đã lưu cho server này.
        let mut entry = match existing.iter().find(|v| ip_of(v) == addr) {
            Some(Value::Compound(m)) => m.clone(),
            _ => HashMap::new(),
        };
        entry.insert("name".into(), Value::String(p.name.clone()));
        entry.insert("ip".into(), Value::String(p.address.trim().to_owned()));
        servers.push(Value::Compound(entry));
    }
    let preset_ips: Vec<String> = presets.iter().map(|p| p.address.trim().to_ascii_lowercase()).collect();
    servers.extend(existing.into_iter().filter(|v| !preset_ips.contains(&ip_of(v))));

    let mut root = HashMap::new();
    root.insert("servers".to_owned(), Value::List(servers));
    write_atomic(&path, &fastnbt::to_bytes(&Value::Compound(root))?).await?;
    Ok(true)
}

/// Tìm địa chỉ thật: có ghi cổng thì dùng luôn, không thì tra bản ghi SRV `_minecraft._tcp.<host>`
/// (giống cách game làm), không có SRV thì cổng 25565.
pub async fn resolve(address: &str) -> (String, u16) {
    let explicit = address.trim().rsplit_once(':').is_some_and(|(h, p)| !h.contains(':') && p.parse::<u16>().is_ok());
    let (host, port) = split_address(address);
    if explicit || host.parse::<std::net::IpAddr>().is_ok() {
        return (host, port);
    }
    let lookup = async {
        let resolver = hickory_resolver::Resolver::builder_tokio().ok()?.build().ok()?;
        let srv = resolver.srv_lookup(format!("_minecraft._tcp.{host}.")).await.ok()?;
        // Bản ghi ưu tiên thấp nhất thắng (RFC 2782).
        let rec = srv
            .answers()
            .iter()
            .filter_map(|r| match &r.data {
                hickory_resolver::proto::rr::RData::SRV(s) => Some(s),
                _ => None,
            })
            .min_by_key(|s| s.priority)?;
        Some((rec.target.to_utf8().trim_end_matches('.').to_owned(), rec.port))
    };
    tokio::time::timeout(Duration::from_secs(3), lookup).await.ok().flatten().unwrap_or((host, port))
}

pub fn split_address(addr: &str) -> (String, u16) {
    let addr = addr.trim();
    match addr.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => (h.to_owned(), p.parse().unwrap_or(25565)),
        _ => (addr.to_owned(), 25565),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub online: u64,
    pub max: u64,
    pub version: String,
    /// MOTD đã bỏ mã màu.
    pub motd: String,
    /// Icon dạng data URI PNG.
    pub favicon: Option<String>,
    pub latency_ms: u64,
}

fn write_varint(buf: &mut Vec<u8>, mut v: i32) {
    loop {
        let mut b = (v & 0x7f) as u8;
        v = ((v as u32) >> 7) as i32;
        if v != 0 {
            b |= 0x80;
        }
        buf.push(b);
        if v == 0 {
            break;
        }
    }
}

async fn read_varint(s: &mut TcpStream) -> Result<i32> {
    let mut result = 0i32;
    for i in 0..5 {
        let b = s.read_u8().await?;
        result |= ((b & 0x7f) as i32) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(result);
        }
    }
    Err(Error::msg("VarInt quá dài"))
}

fn packet(id: i32, body: &[u8]) -> Vec<u8> {
    let mut inner = Vec::new();
    write_varint(&mut inner, id);
    inner.extend_from_slice(body);
    let mut out = Vec::new();
    write_varint(&mut out, inner.len() as i32);
    out.extend(inner);
    out
}

fn strip_formatting(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

fn component_text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Object(o) => {
            let mut s = o.get("text").and_then(|t| t.as_str()).unwrap_or_default().to_owned();
            if let Some(extra) = o.get("extra").and_then(|e| e.as_array()) {
                for e in extra {
                    s.push_str(&component_text(e));
                }
            }
            s
        }
        serde_json::Value::Array(a) => a.iter().map(component_text).collect(),
        _ => String::new(),
    }
}

async fn ping_inner(host: &str, port: u16) -> Result<ServerStatus> {
    let start = std::time::Instant::now();
    let mut s = TcpStream::connect((host, port)).await?;
    let latency_ms = start.elapsed().as_millis() as u64;

    let mut hs = Vec::new();
    write_varint(&mut hs, 767); // số protocol bất kỳ: server vẫn trả trạng thái
    write_varint(&mut hs, host.len() as i32);
    hs.extend_from_slice(host.as_bytes());
    hs.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut hs, 1); // trạng thái tiếp theo: status
    s.write_all(&packet(0, &hs)).await?;
    s.write_all(&packet(0, &[])).await?;

    let _len = read_varint(&mut s).await?;
    let _id = read_varint(&mut s).await?;
    let str_len = read_varint(&mut s).await?;
    if !(0..=1_048_576).contains(&str_len) {
        return Err(Error::msg("Phản hồi trạng thái không hợp lệ"));
    }
    let mut json = vec![0u8; str_len as usize];
    s.read_exact(&mut json).await?;
    let v: serde_json::Value = serde_json::from_slice(&json)?;
    Ok(ServerStatus {
        online: v["players"]["online"].as_u64().unwrap_or(0),
        max: v["players"]["max"].as_u64().unwrap_or(0),
        version: strip_formatting(v["version"]["name"].as_str().unwrap_or_default()),
        motd: strip_formatting(&component_text(&v["description"])),
        favicon: v["favicon"].as_str().map(str::to_owned),
        latency_ms,
    })
}

/// Hỏi trạng thái server (số người chơi, MOTD, icon), có tra bản ghi SRV.
pub async fn ping(address: &str) -> Result<ServerStatus> {
    let (host, port) = resolve(address).await;
    tokio::time::timeout(Duration::from_secs(6), ping_inner(&host, port))
        .await
        .map_err(|_| Error::msg("Server không phản hồi"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_split() {
        assert_eq!(split_address("play.example.com"), ("play.example.com".into(), 25565));
        assert_eq!(split_address("1.2.3.4:25570"), ("1.2.3.4".into(), 25570));
    }

    #[test]
    fn varint_encoding() {
        let mut b = Vec::new();
        write_varint(&mut b, 300);
        assert_eq!(b, vec![0xac, 0x02]);
        let mut b = Vec::new();
        write_varint(&mut b, -1);
        assert_eq!(b, vec![0xff, 0xff, 0xff, 0xff, 0x0f]);
    }

    #[test]
    fn detects_server_pushed_down() {
        let entry = |name: &str, ip: &str| {
            let mut m = HashMap::new();
            m.insert("name".to_owned(), Value::String(name.into()));
            m.insert("ip".to_owned(), Value::String(ip.into()));
            Value::Compound(m)
        };
        let presets = vec![PresetServer {
            name: "Luna Network".into(),
            address: "lunanw.online".into(),
            description: String::new(),
            featured: true,
            ..Default::default()
        }];
        assert!(is_pinned(&[entry("Luna Network", "lunanw.online"), entry("Khác", "x.y")], &presets));
        // Bị kéo xuống, bị đổi tên hoặc bị xoá đều phải ghim lại.
        assert!(!is_pinned(&[entry("Khác", "x.y"), entry("Luna Network", "lunanw.online")], &presets));
        assert!(!is_pinned(&[entry("Tên khác", "lunanw.online")], &presets));
        assert!(!is_pinned(&[entry("Khác", "x.y")], &presets));
    }

    /// Cần mạng: `cargo test -p luna-core live_ -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn live_srv_and_ping() {
        let (host, port) = resolve("lunanw.online").await;
        println!("SRV → {host}:{port}");
        assert_ne!(port, 25565);
        let st = ping("lunanw.online").await.expect("ping");
        println!("{}/{} · {} · {}ms · {}", st.online, st.max, st.version, st.latency_ms, st.motd);
    }

    #[tokio::test]
    async fn servers_dat_keeps_user_entries() {
        let dir = std::env::temp_dir().join(format!("luna-test-{}", uuid::Uuid::new_v4().simple()));
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let mut user = HashMap::new();
        user.insert("name".to_owned(), Value::String("Của tôi".into()));
        user.insert("ip".to_owned(), Value::String("mine.example".into()));
        let mut root = HashMap::new();
        root.insert("servers".to_owned(), Value::List(vec![Value::Compound(user)]));
        tokio::fs::write(dir.join("servers.dat"), fastnbt::to_bytes(&Value::Compound(root)).unwrap()).await.unwrap();

        let presets = vec![PresetServer {
            name: "Luna".into(),
            address: "play.luna.example".into(),
            description: String::new(),
            featured: true,
            ..Default::default()
        }];
        assert!(sync_servers_dat(&dir, &presets).await.unwrap(), "lần đầu phải ghim");
        assert!(!sync_servers_dat(&dir, &presets).await.unwrap(), "đã ghim thì không ghi lại");

        let v: Value = fastnbt::from_bytes(&tokio::fs::read(dir.join("servers.dat")).await.unwrap()).unwrap();
        let Value::Compound(root) = v else { panic!() };
        let Some(Value::List(list)) = root.get("servers") else { panic!() };
        assert_eq!(list.len(), 2);
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
