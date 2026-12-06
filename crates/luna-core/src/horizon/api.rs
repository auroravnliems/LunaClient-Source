//! Launch API của Horizon: đọc kết quả `horizon-client --launch-api` / `horizon-prepare --launch-api`.
//!
//! Chỉ truyền cho Horizon những option có trong danh sách `options` (option lạ bị từ chối với exit code 2).

use std::{path::Path, process::Stdio, time::Duration};

use serde::Deserialize;

use crate::{Error, Result};

/// Dòng Launch API mà launcher này hiểu. Trong cùng dòng (0.1.x) bản mới chỉ thêm, nên chấp nhận mọi 0.1.*.
pub const SUPPORTED_LINE: &str = "0.1.";

/// Dòng cuối stderr khi game ghi báo cáo lỗi, nếu build không khai báo `crash_report_line`.
pub const DEFAULT_CRASH_LINE: &str = "Horizon: crash report saved to ";

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ApiOption {
    pub name: String,
    #[serde(default)]
    pub value: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClientApi {
    pub launch_api: String,
    #[serde(default)]
    pub horizon: String,
    pub minecraft: String,
    #[serde(default)]
    pub options: Vec<ApiOption>,
    #[serde(default)]
    pub exit_codes: Vec<i32>,
    #[serde(default)]
    pub crash_report_line: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrepareApi {
    pub launch_api: String,
    #[serde(default)]
    pub horizon: String,
    /// Bản Minecraft mà `horizon-prepare` cần file game.
    pub minecraft: String,
    /// Bản Java (`--java-home` phải trỏ tới Java này).
    pub java_major: u32,
    #[serde(default)]
    pub schema: u32,
    #[serde(default)]
    pub output_version: u32,
    #[serde(default)]
    pub options: Vec<ApiOption>,
    #[serde(default)]
    pub exit_codes: Vec<i32>,
}

pub trait HasOptions {
    fn options(&self) -> &[ApiOption];
    fn has(&self, name: &str) -> bool {
        self.options().iter().any(|o| o.name == name)
    }
}

impl HasOptions for ClientApi {
    fn options(&self) -> &[ApiOption] {
        &self.options
    }
}
impl HasOptions for PrepareApi {
    fn options(&self) -> &[ApiOption] {
        &self.options
    }
}

impl ClientApi {
    pub fn crash_prefix(&self) -> &str {
        self.crash_report_line.as_deref().filter(|s| !s.is_empty()).unwrap_or(DEFAULT_CRASH_LINE)
    }
}

/// Bản Launch API có nằm trong dòng launcher hiểu không.
pub fn check_line(launch_api: &str) -> Result<()> {
    if launch_api.starts_with(SUPPORTED_LINE) {
        Ok(())
    } else {
        Err(Error::msg(format!(
            "Bản Horizon này dùng Launch API {launch_api}, mới hơn bản {SUPPORTED_LINE}x mà launcher hiểu. Hãy cập nhật launcher."
        )))
    }
}

/// Bản Minecraft/thư mục chỉ chứa ký tự an toàn để làm tên thư mục.
pub fn is_safe_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

pub fn parse_client(json: &str) -> Result<ClientApi> {
    let api: ClientApi = serde_json::from_str(json)
        .map_err(|e| Error::msg(format!("horizon-client --launch-api trả về dữ liệu lạ: {e}")))?;
    check_line(&api.launch_api)?;
    if !is_safe_name(&api.minecraft) {
        return Err(Error::msg("horizon-client khai báo bản Minecraft không hợp lệ"));
    }
    Ok(api)
}

pub fn parse_prepare(json: &str) -> Result<PrepareApi> {
    let api: PrepareApi = serde_json::from_str(json)
        .map_err(|e| Error::msg(format!("horizon-prepare --launch-api trả về dữ liệu lạ: {e}")))?;
    check_line(&api.launch_api)?;
    if !is_safe_name(&api.minecraft) {
        return Err(Error::msg("horizon-prepare khai báo bản Minecraft không hợp lệ"));
    }
    Ok(api)
}

/// Chạy `exe --launch-api` (nhanh, in một đối tượng JSON rồi thoát 0) với thư mục làm việc là thư mục build.
pub async fn query(exe: &Path, cwd: &Path) -> Result<String> {
    let mut cmd = tokio::process::Command::new(exe);
    cmd.arg("--launch-api")
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    let name = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let child = cmd.spawn().map_err(|e| Error::msg(format!("Không chạy được {name}: {e}")))?;
    let out = tokio::time::timeout(Duration::from_secs(30), child.wait_with_output())
        .await
        .map_err(|_| Error::msg(format!("{name} --launch-api không trả lời sau 30 giây")))??;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(Error::msg(format!(
            "{name} --launch-api thất bại: {}",
            err.lines().last().unwrap_or("không rõ lỗi")
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENT: &str = include_str!("../../tests/fixtures/horizon/client-launch-api.json");
    const PREPARE: &str = include_str!("../../tests/fixtures/horizon/prepare-launch-api.json");

    #[test]
    fn doc_launch_api_that_cua_client() {
        let api = parse_client(CLIENT).unwrap();
        assert_eq!(api.minecraft, "26.3");
        assert_eq!(api.launch_api, "0.1.1");
        assert_eq!(api.crash_prefix(), "Horizon: crash report saved to ");
        assert!(api.has("--session-stdin") && api.has("--quickPlayMultiplayer") && api.has("--resources"));
        assert!(!api.has("--khong-co"));
        assert!(api.exit_codes.contains(&101));
    }

    #[test]
    fn doc_launch_api_that_cua_prepare() {
        let api = parse_prepare(PREPARE).unwrap();
        assert_eq!((api.minecraft.as_str(), api.java_major), ("26.3", 25));
        assert!(api.has("--complete") && api.has("--progress") && api.has("--java-home") && api.has("--server-jar"));
        assert!(api.schema > 0 && api.output_version > 0);
    }

    #[test]
    fn tu_choi_dong_api_moi_va_ten_la() {
        assert!(check_line("0.1.9").is_ok());
        assert!(check_line("0.2.0").is_err());
        assert!(check_line("1.0.0").is_err());
        assert!(parse_client(&CLIENT.replace("\"0.1.1\"", "\"0.2.0\"")).is_err());
        assert!(parse_client(&CLIENT.replace("\"minecraft\": \"26.3\"", "\"minecraft\": \"../x\"")).is_err());
        assert!(parse_prepare("{}").is_err());
    }
}
