//! Kiểm tra Microsoft Edge WebView2 Runtime TRƯỚC khi Tauri tạo cửa sổ (chỉ Windows).
//!
//! Khi thiếu WebView2, Tauri chỉ hiện hộp lỗi tiếng Anh "Could not find the WebView2 Runtime" rồi thoát. Người chơi
//! làm theo link trong hộp lỗi (bộ cài dạng tải nhỏ) thường vẫn hỏng: máy chạy tool "debloat" xoá Edge, hoặc khoá
//! đăng ký báo "đã cài" mà thư mục runtime đã mất → bộ cài nhỏ bỏ qua. Ở đây launcher tự tải bản **Evergreen
//! Standalone** (bản đầy đủ, tự sửa được bản hỏng), chạy với quyền quản trị, rồi kiểm tra lại.

use std::path::{Path, PathBuf};

use webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNO, MESSAGEBOX_STYLE, MessageBoxW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

const TITLE: &str = "LunaClient";

/// Trang hướng dẫn chính thức của Microsoft (có nút tải bản Standalone).
const GUIDE_URL: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// Bản Evergreen Standalone theo kiến trúc máy (link fwlink chính thức của Microsoft, đã thử 28/11/2026).
fn standalone_url() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "https://go.microsoft.com/fwlink/?linkid=2099616",
        "x86" => "https://go.microsoft.com/fwlink/?linkid=2099617",
        _ => "https://go.microsoft.com/fwlink/?linkid=2124701",
    }
}

/// Phiên bản WebView2 đang dùng được, `None` nếu không có (hoặc có mà hỏng).
fn installed_version() -> Option<String> {
    let mut out = PWSTR::null();
    // SAFETY: tham số đầu null = hỏi bản Evergreen; `out` do hàm cấp phát bằng CoTaskMemAlloc, giải phóng ngay sau khi chép.
    let res = unsafe { GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut out) };
    if res.is_err() || out.is_null() {
        return None;
    }
    // SAFETY: `out` khác null và là chuỗi UTF-16 kết thúc bằng 0 do WebView2Loader trả về.
    let v = unsafe { out.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(out.as_ptr() as *const _)) };
    v.filter(|s| !s.is_empty())
}

fn message(text: &str, style: MESSAGEBOX_STYLE) -> windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_RESULT {
    // SAFETY: HSTRING sống tới hết lời gọi; không có cửa sổ cha.
    unsafe { MessageBoxW(Some(HWND::default()), &HSTRING::from(text), &HSTRING::from(TITLE), style) }
}

fn open_guide() {
    let _ = shell_execute("open", Path::new(GUIDE_URL), "", false);
}

/// Chạy một tệp/URL. `wait` = chờ tiến trình kết thúc và trả mã thoát.
fn shell_execute(verb: &str, file: &Path, params: &str, wait: bool) -> Result<u32, String> {
    let verb = HSTRING::from(verb);
    let file = HSTRING::from(file.as_os_str());
    let params = HSTRING::from(params);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: if wait { SEE_MASK_NOCLOSEPROCESS } else { Default::default() },
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: 1, // SW_SHOWNORMAL
        ..Default::default()
    };
    // SAFETY: mọi chuỗi trỏ vào HSTRING sống tới hết hàm; `info` là cấu trúc hợp lệ cbSize đúng.
    unsafe { ShellExecuteExW(&mut info) }.map_err(|e| e.message())?;
    if !wait || info.hProcess.is_invalid() {
        return Ok(0);
    }
    let mut code = 0u32;
    // SAFETY: hProcess hợp lệ nhờ SEE_MASK_NOCLOSEPROCESS; đóng đúng một lần.
    unsafe {
        WaitForSingleObject(info.hProcess, INFINITE);
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
    }
    Ok(code)
}

fn download_installer() -> Result<PathBuf, String> {
    let dest = std::env::temp_dir().join("LunaClient-WebView2-Standalone.exe");
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async {
        use tokio::io::AsyncWriteExt;
        let http = luna_core::http::client().map_err(|e| e.to_string())?;
        let mut resp = http
            .get(standalone_url())
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| format!("không tải được bộ cài WebView2: {e}"))?;
        let mut f = tokio::fs::File::create(&dest).await.map_err(|e| e.to_string())?;
        let mut total = 0u64;
        while let Some(chunk) = resp.chunk().await.map_err(|e| format!("tải bị ngắt giữa chừng: {e}"))? {
            total += chunk.len() as u64;
            f.write_all(&chunk).await.map_err(|e| e.to_string())?;
        }
        f.flush().await.map_err(|e| e.to_string())?;
        // Bản Standalone ~180 MB; nhận được vài KB nghĩa là bị chặn/trang lỗi chứ không phải bộ cài.
        if total < 10 * 1024 * 1024 {
            return Err(format!("tệp tải về quá nhỏ ({total} byte) — mạng hoặc tường lửa đang chặn máy chủ Microsoft"));
        }
        Ok(dest.clone())
    })
}

/// `true` = WebView2 dùng được, cứ chạy launcher. `false` = thoát (đã báo người chơi).
pub fn ensure() -> bool {
    if installed_version().is_some() {
        return true;
    }
    let ask = "Máy bạn đang thiếu (hoặc hỏng) Microsoft Edge WebView2 Runtime — thành phần của Windows mà launcher \
               dùng để hiện giao diện.\n\n\
               Bấm Yes: launcher tự tải bản cài đầy đủ của Microsoft (khoảng 180 MB, mất 1–3 phút, không có thanh tiến \
               trình), sau đó Windows hỏi quyền quản trị — hãy bấm Có.\n\
               Bấm No: mở trang hướng dẫn của Microsoft để tự cài.";
    if message(ask, MB_YESNO | MB_ICONWARNING) != IDYES {
        open_guide();
        return false;
    }
    let installer = match download_installer() {
        Ok(p) => p,
        Err(e) => {
            message(
                &format!("{e}.\n\nHãy tải \"Evergreen Standalone Installer\" (x64) ở trang sắp mở, bấm chuột phải → Run as administrator."),
                MB_OK | MB_ICONERROR,
            );
            open_guide();
            return false;
        }
    };
    // "runas" = xin quyền quản trị: bản cài cho cả máy là bản ổn định nhất và ghi đè được bản hỏng.
    let run = shell_execute("runas", &installer, "/silent /install", true);
    let _ = std::fs::remove_file(&installer);
    if let Err(e) = run {
        message(
            &format!("Không chạy được bộ cài WebView2 ({e}). Nếu bạn bấm Không ở hộp xin quyền, hãy mở lại launcher và bấm Có."),
            MB_OK | MB_ICONERROR,
        );
        return false;
    }
    if installed_version().is_some() {
        message("Đã cài xong WebView2. Launcher sẽ mở ngay bây giờ.", MB_OK | MB_ICONINFORMATION);
        return true;
    }
    message(
        "Đã chạy bộ cài nhưng Windows vẫn chưa nhận WebView2. Thử lần lượt:\n\n\
         1. Cài đặt → Ứng dụng → gỡ \"Microsoft Edge WebView2 Runtime\" (nếu có), rồi mở lại launcher.\n\
         2. Khởi động lại máy rồi mở lại launcher.\n\
         3. Nếu máy từng chạy tool tối ưu/\"debloat\" Windows, tool đó có thể đang chặn Edge/WebView2 — hãy hoàn tác nó.",
        MB_OK | MB_ICONERROR,
    );
    open_guide();
    false
}
