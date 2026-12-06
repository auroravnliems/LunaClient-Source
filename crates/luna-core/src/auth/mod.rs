//! Tài khoản: Microsoft (bản quyền) và offline.

pub mod microsoft;
pub mod offline;
pub mod secret;
pub mod store;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    #[default]
    Offline,
    Microsoft,
}

/// Kiểu dáng nhân vật: `classic` = Steve (tay 4px, "nam"), `slim` = Alex (tay 3px, "nữ").
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SkinModel {
    #[default]
    Classic,
    Slim,
}

impl SkinModel {
    pub fn api_name(self) -> &'static str {
        match self {
            SkinModel::Classic => "classic",
            SkinModel::Slim => "slim",
        }
    }
}

/// Thông tin tài khoản gửi lên giao diện (không bao giờ chứa token).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    /// UUID không gạch nối.
    pub id: String,
    pub name: String,
    pub kind: AccountKind,
    pub skin_model: SkinModel,
    /// Link ảnh skin hiện tại (chỉ tài khoản Microsoft).
    pub skin_url: Option<String>,
    pub selected: bool,
}

/// Thông tin truyền vào game khi chạy.
#[derive(Debug, Clone)]
pub struct LaunchAuth {
    pub name: String,
    pub uuid: String,
    pub access_token: String,
    pub xuid: String,
    pub user_type: &'static str,
}

impl LaunchAuth {
    /// Định dạng UUID có gạch nối như game cần.
    pub fn dashed_uuid(&self) -> String {
        let u = &self.uuid;
        if u.len() == 32 {
            format!("{}-{}-{}-{}-{}", &u[..8], &u[8..12], &u[12..16], &u[16..20], &u[20..])
        } else {
            u.clone()
        }
    }
}
