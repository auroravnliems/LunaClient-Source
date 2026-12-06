use std::time::Duration;

use crate::{LAUNCHER_NAME, LAUNCHER_VERSION, Result};

/// HTTP client dùng chung. Modrinth bắt buộc User-Agent nhận diện được ứng dụng.
pub fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(format!("{LAUNCHER_NAME}/{LAUNCHER_VERSION} (Minecraft launcher)"))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .build()?)
}

/// GET rồi đọc JSON, báo lỗi kèm mã HTTP khi server trả về thất bại.
pub async fn get_json<T: serde::de::DeserializeOwned>(http: &reqwest::Client, url: &str) -> Result<T> {
    let res = http.get(url).send().await?.error_for_status()?;
    Ok(res.json().await?)
}
