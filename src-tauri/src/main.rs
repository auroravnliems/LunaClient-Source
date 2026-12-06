// Bản release không mở cửa sổ console đen phía sau.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod webview_check;

fn main() {
    // Thiếu/hỏng WebView2 → tự tải bản cài đầy đủ thay vì để Tauri báo lỗi tiếng Anh rồi thoát.
    #[cfg(windows)]
    if !webview_check::ensure() {
        return;
    }
    // WebKitGTK + driver NVIDIA/Wayland hay hiện cửa sổ trắng với renderer DMA-BUF; tắt nó là cách
    // các app Tauri trên Linux thường làm. Người dùng tự đặt biến này thì giữ nguyên lựa chọn của họ.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: đặt trước khi tạo bất kỳ luồng nào (đầu main), không có ai đọc biến môi trường song song.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }
    luna_client_lib::run();
}
