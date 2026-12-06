use thiserror::Error;

/// Lỗi của lõi launcher. Thông điệp viết bằng tiếng Việt vì được hiện thẳng lên giao diện.
#[derive(Debug, Error)]
pub enum Error {
    #[error("Lỗi mạng: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Lỗi đọc/ghi file: {0}")]
    Io(#[from] std::io::Error),
    #[error("Dữ liệu JSON không hợp lệ: {0}")]
    Json(#[from] serde_json::Error),
    #[error("File nén bị hỏng: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("File NBT không hợp lệ: {0}")]
    Nbt(#[from] fastnbt::error::Error),
    #[error("File tải về bị sai checksum: {0}")]
    Checksum(String),
    #[error("Đăng nhập thất bại: {0}")]
    Auth(String),
    #[error("{0}")]
    Msg(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn msg(s: impl Into<String>) -> Self {
        Error::Msg(s.into())
    }
}
