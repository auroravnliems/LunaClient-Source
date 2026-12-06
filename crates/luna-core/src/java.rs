//! Tải Java runtime chính chủ Mojang (cùng nguồn với launcher chính thức), đúng bản mỗi phiên bản game cần.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::{
    Error, Result,
    download::{self, ProgressFn, Task},
    paths::Paths,
};

pub const RUNTIME_INDEX: &str =
    "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

/// Bản rất cũ không khai báo `javaVersion` → Java 8.
pub const LEGACY_COMPONENT: &str = "jre-legacy";

fn platform_key() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "aarch64") => "windows-arm64",
        ("windows", "x86") => "windows-x86",
        ("windows", _) => "windows-x64",
        ("macos", "aarch64") => "mac-os-arm64",
        ("macos", _) => "mac-os",
        ("linux", "x86") => "linux-i386",
        _ => "linux",
    }
}

fn java_exe_name() -> &'static str {
    if cfg!(windows) { "javaw.exe" } else { "java" }
}

/// Tìm file chạy Java trong một thư mục runtime (macOS nằm trong `jre.bundle/Contents/Home`).
pub fn find_java(dir: &Path) -> Option<PathBuf> {
    [dir.join("bin").join(java_exe_name()), dir.join("jre.bundle/Contents/Home/bin").join(java_exe_name())]
        .into_iter()
        .find(|p| p.is_file())
}

/// Đảm bảo runtime `component` đã tải và trả về đường dẫn `javaw.exe`/`java`.
pub async fn ensure_runtime(
    http: &reqwest::Client,
    paths: &Paths,
    component: &str,
    progress: &ProgressFn,
) -> Result<PathBuf> {
    let dir = paths.runtimes_dir().join(component);
    let marker = dir.join(".luna-version");

    let index: Value = match crate::http::get_json(http, RUNTIME_INDEX).await {
        Ok(v) => v,
        Err(e) => {
            // Mất mạng mà đã có Java từ trước thì vẫn chơi được.
            if let Some(java) = find_java(&dir) {
                log::warn!("Không kiểm tra được bản Java mới ({e}), dùng bản đã cài");
                return Ok(java);
            }
            return Err(e);
        }
    };
    let entry = index.get(platform_key()).and_then(|p| p.get(component)).and_then(|c| c.get(0)).ok_or_else(|| {
        Error::msg(format!(
            "Mojang không phát hành Java \"{component}\" cho máy này. Hãy chọn Java thủ công trong Cài đặt."
        ))
    })?;
    let version_name = entry["version"]["name"].as_str().unwrap_or_default().to_owned();
    let manifest_url =
        entry["manifest"]["url"].as_str().ok_or_else(|| Error::msg("Danh sách Java của Mojang bị lỗi"))?;

    let installed = tokio::fs::read_to_string(&marker).await.unwrap_or_default();
    if installed.trim() == version_name
        && let Some(java) = find_java(&dir)
    {
        return Ok(java);
    }

    let manifest: Value = crate::http::get_json(http, manifest_url).await?;
    let files = manifest["files"].as_object().ok_or_else(|| Error::msg("Manifest Java không có danh sách file"))?;
    let mut tasks = Vec::new();
    let mut executables = Vec::new();
    for (rel, info) in files {
        let target = dir.join(rel);
        match info["type"].as_str() {
            Some("directory") => tokio::fs::create_dir_all(&target).await?,
            Some("file") => {
                let raw = &info["downloads"]["raw"];
                let Some(url) = raw["url"].as_str() else { continue };
                tasks.push(Task {
                    url: url.to_owned(),
                    path: target.clone(),
                    sha1: raw["sha1"].as_str().map(str::to_owned),
                    size: raw["size"].as_u64(),
                });
                if info["executable"].as_bool().unwrap_or(false) {
                    executables.push(target);
                }
            }
            _ => {} // Liên kết mềm chỉ có trên macOS/Linux và không cần cho việc chạy game.
        }
    }
    download::download_all(http, tasks, "java", download::DEFAULT_CONCURRENCY, progress).await?;

    #[cfg(unix)]
    for exe in &executables {
        use std::os::unix::fs::PermissionsExt;
        let _ = tokio::fs::set_permissions(exe, std::fs::Permissions::from_mode(0o755)).await;
    }
    let _ = executables;

    tokio::fs::write(&marker, &version_name).await?;
    find_java(&dir).ok_or_else(|| Error::msg(format!("Đã tải Java {component} nhưng không thấy file chạy")))
}
