//! Quét mod độc hại (tĩnh, không chạy code): dò chuỗi hằng trong file `.class`,
//! file chạy được nhúng trong jar, jar lồng nhau (Fabric "jar-in-jar").
//!
//! Không thể chặn được 100% mã độc. Mục tiêu là bắt các mẫu đã biết
//! (fractureiser, trộm token Discord/trình duyệt/launcher, tự khởi động cùng Windows)
//! và cảnh báo những hành vi hiếm khi mod bình thường cần.

use std::{
    io::{Cursor, Read, Seek},
    path::Path,
};

use memchr::memmem;
use serde::Serialize;

use crate::Result;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Safe,
    Suspicious,
    Dangerous,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub severity: Severity,
    pub title: String,
    /// File trong jar nơi phát hiện.
    pub location: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub file: String,
    pub verdict: Verdict,
    pub findings: Vec<Finding>,
    /// Nguồn đã xác minh (Modrinth/CurseForge) nếu file khớp bản phát hành chính thức.
    pub verified_source: Option<String>,
}

/// Một mẫu: tất cả chuỗi trong `all` phải xuất hiện trong cùng một file class.
struct Signature {
    severity: Severity,
    title: &'static str,
    all: &'static [&'static [u8]],
}

const SIGNATURES: &[Signature] = &[
    // --- fractureiser (06/2023): IOC công bố bởi nhóm điều tra ---
    Signature {
        severity: Severity::Critical,
        title: "Mã độc fractureiser (địa chỉ máy chủ điều khiển)",
        all: &[b"85.217.144.130"],
    },
    Signature {
        severity: Severity::Critical,
        title: "Mã độc fractureiser (địa chỉ máy chủ điều khiển)",
        all: &[b"107.189.3.101"],
    },
    Signature {
        severity: Severity::Critical,
        title: "Mã độc fractureiser (máy chủ tải payload)",
        all: &[b"files-8ie.pages.dev"],
    },
    Signature {
        severity: Severity::Critical,
        title: "Mã độc fractureiser (lớp nekoclient)",
        all: &[b"dev/neko/nekoclient"],
    },
    Signature {
        severity: Severity::Critical,
        title: "Mã độc fractureiser (lớp nekoinjector)",
        all: &[b"dev/neko/nekoinjector"],
    },
    // --- Trộm thông tin ---
    Signature {
        severity: Severity::High,
        title: "Gửi dữ liệu tới webhook Discord",
        all: &[b"discord.com/api/webhooks"],
    },
    Signature {
        severity: Severity::High,
        title: "Gửi dữ liệu tới webhook Discord",
        all: &[b"discordapp.com/api/webhooks"],
    },
    Signature {
        severity: Severity::High, title: "Gửi dữ liệu qua bot Telegram", all: &[b"api.telegram.org/bot"]
    },
    Signature { severity: Severity::High, title: "Đọc token Discord (leveldb)", all: &[b"leveldb", b"discord"] },
    Signature {
        severity: Severity::High,
        title: "Đọc mật khẩu trình duyệt (Login Data)",
        all: &[b"Login Data", b"Local State"],
    },
    Signature {
        severity: Severity::High,
        title: "Đọc khoá mã hoá của trình duyệt",
        all: &[b"os_crypt", b"encrypted_key"],
    },
    Signature {
        severity: Severity::High,
        title: "Đọc tài khoản của launcher chính thức",
        all: &[b"launcher_accounts"],
    },
    Signature {
        severity: Severity::High,
        title: "Đọc tài khoản Lunar Client",
        all: &[b".lunarclient", b"accounts.json"],
    },
    Signature { severity: Severity::High, title: "Đọc ví tiền điện tử", all: &[b"wallet.dat"] },
    // --- Bám trụ trên máy ---
    Signature {
        severity: Severity::High,
        title: "Tự chạy cùng Windows (thư mục Startup)",
        all: &[b"Start Menu", b"Startup"],
    },
    Signature {
        severity: Severity::High,
        title: "Tự chạy cùng Windows (registry Run)",
        all: &[b"CurrentVersion\\Run"],
    },
    Signature { severity: Severity::High, title: "Tạo tác vụ hẹn giờ của Windows", all: &[b"schtasks"] },
    // --- Hành vi hiếm gặp ở mod bình thường ---
    Signature {
        severity: Severity::Medium,
        title: "Tải code từ Internet rồi nạp vào bộ nhớ",
        all: &[b"defineClass", b"java/net/URL"],
    },
    Signature {
        severity: Severity::Medium,
        title: "Giải mã rồi nạp code ẩn",
        all: &[b"defineClass", b"javax/crypto/Cipher"],
    },
    Signature { severity: Severity::Medium, title: "Gọi PowerShell", all: &[b"powershell"] },
    Signature { severity: Severity::Medium, title: "Gọi cmd.exe", all: &[b"cmd.exe"] },
    Signature {
        severity: Severity::Medium, title: "Lấy payload từ trang dán văn bản", all: &[b"pastebin.com/raw"]
    },
    Signature {
        severity: Severity::Low, title: "Chạy chương trình bên ngoài", all: &[b"java/lang/ProcessBuilder"]
    },
    Signature { severity: Severity::Low, title: "Chạy lệnh hệ thống", all: &[b"java/lang/Runtime", b"exec"] },
];

const MAX_ENTRIES: usize = 60_000;
const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 768 * 1024 * 1024;
const MAX_DEPTH: u8 = 3;

struct Budget {
    total: u64,
}

fn contains_all(hay: &[u8], needles: &[&[u8]]) -> bool {
    needles.iter().all(|n| memmem::find(hay, n).is_some())
}

fn push(findings: &mut Vec<Finding>, severity: Severity, title: &str, location: &str) {
    // Gộp phát hiện trùng tiêu đề để báo cáo gọn.
    if findings.iter().any(|f| f.title == title) {
        return;
    }
    findings.push(Finding { severity, title: title.to_owned(), location: location.to_owned() });
}

fn scan_zip<R: Read + Seek>(
    reader: R,
    prefix: &str,
    depth: u8,
    budget: &mut Budget,
    findings: &mut Vec<Finding>,
) -> Result<()> {
    let mut zip = zip::ZipArchive::new(reader)?;
    if zip.len() > MAX_ENTRIES {
        push(findings, Severity::Medium, "File nén có số lượng file bất thường (có thể là zip bomb)", prefix);
        return Ok(());
    }
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().map(|n| n.into_owned()).unwrap_or_else(|_| format!("#{i}"));
        let lower = name.to_ascii_lowercase();
        let location = if prefix.is_empty() { name.clone() } else { format!("{prefix} → {name}") };

        if [".exe", ".bat", ".cmd", ".ps1", ".vbs", ".scr", ".msi"].iter().any(|e| lower.ends_with(e)) {
            push(findings, Severity::Medium, "Có file chạy được của Windows bên trong", &location);
            continue;
        }
        if [".dll", ".so", ".dylib"].iter().any(|e| lower.ends_with(e)) {
            push(findings, Severity::Info, "Có thư viện native (thường gặp ở mod đồ hoạ/âm thanh)", &location);
            continue;
        }
        let is_class = lower.ends_with(".class");
        let is_jar = lower.ends_with(".jar") && depth < MAX_DEPTH;
        if !is_class && !is_jar {
            continue;
        }
        if entry.size() > MAX_ENTRY_BYTES || budget.total + entry.size() > MAX_TOTAL_BYTES {
            push(findings, Severity::Medium, "File bên trong quá lớn bất thường", &location);
            continue;
        }
        let mut buf = Vec::with_capacity(entry.size() as usize);
        entry.by_ref().take(MAX_ENTRY_BYTES).read_to_end(&mut buf)?;
        budget.total += buf.len() as u64;

        if is_jar {
            if let Err(e) = scan_zip(Cursor::new(buf), &location, depth + 1, budget, findings) {
                push(findings, Severity::Low, &format!("Jar lồng bên trong bị hỏng: {e}"), &location);
            }
            continue;
        }
        for sig in SIGNATURES {
            if contains_all(&buf, sig.all) {
                push(findings, sig.severity, sig.title, &location);
            }
        }
    }
    Ok(())
}

/// Quét một file jar/zip. Chạy trên luồng riêng vì đọc và giải nén nhiều.
pub async fn scan_file(path: &Path) -> Result<ScanReport> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || -> Result<ScanReport> {
        let file = std::fs::File::open(&path)?;
        let mut findings = Vec::new();
        let mut budget = Budget { total: 0 };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if path.is_file()
            && let Err(e) = scan_zip(std::io::BufReader::new(file), "", 0, &mut budget, &mut findings)
        {
            push(&mut findings, Severity::Medium, &format!("Không đọc được file nén: {e}"), &name);
        }
        findings.sort_by_key(|f| std::cmp::Reverse(f.severity));
        Ok(ScanReport { file: name, verdict: Verdict::Safe, findings, verified_source: None })
    })
    .await
    .map_err(|e| crate::Error::msg(format!("Lỗi khi quét: {e}")))?
}

/// Kết luận cuối cùng, có xét nguồn đã xác minh:
/// - Critical → luôn nguy hiểm (fractureiser từng lây qua chính file trên CurseForge).
/// - High → nguy hiểm nếu không rõ nguồn, đáng ngờ nếu đã xác minh.
/// - Medium → đáng ngờ nếu không rõ nguồn.
pub fn finalize(r: &mut ScanReport) {
    let worst = r.findings.iter().map(|f| f.severity).max().unwrap_or(Severity::Info);
    let verified = r.verified_source.is_some();
    r.verdict = match worst {
        Severity::Critical => Verdict::Dangerous,
        Severity::High if !verified => Verdict::Dangerous,
        Severity::High => Verdict::Suspicious,
        Severity::Medium if !verified => Verdict::Suspicious,
        _ => Verdict::Safe,
    };
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn jar(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in entries {
            w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    fn scan(bytes: Vec<u8>, verified: bool) -> ScanReport {
        let mut findings = Vec::new();
        scan_zip(Cursor::new(bytes), "", 0, &mut Budget { total: 0 }, &mut findings).unwrap();
        let mut r = ScanReport {
            file: "t.jar".into(),
            verdict: Verdict::Safe,
            findings,
            verified_source: verified.then(|| "Modrinth".into()),
        };
        finalize(&mut r);
        r
    }

    #[test]
    fn clean_mod_is_safe() {
        let r = scan(jar(&[("a/B.class", b"\xca\xfe\xba\xbe net/minecraft/client")]), false);
        assert_eq!(r.verdict, Verdict::Safe);
    }

    #[test]
    fn webhook_is_dangerous_unless_verified() {
        let data = jar(&[("x/Y.class", b"https://discord.com/api/webhooks/123/abc")]);
        assert_eq!(scan(data.clone(), false).verdict, Verdict::Dangerous);
        assert_eq!(scan(data, true).verdict, Verdict::Suspicious);
    }

    #[test]
    fn fractureiser_in_nested_jar_always_dangerous() {
        let inner = jar(&[("dev/neko/nekoclient/Client.class", b"dev/neko/nekoclient")]);
        let outer = jar(&[("META-INF/jars/lib.jar", &inner)]);
        let r = scan(outer, true);
        assert_eq!(r.verdict, Verdict::Dangerous);
        assert!(r.findings[0].location.contains("lib.jar"));
    }
}
