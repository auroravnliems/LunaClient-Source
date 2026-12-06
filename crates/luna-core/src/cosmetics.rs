//! Tủ đồ cosmetics phía launcher: danh mục (công khai) + đồ sở hữu / đang mặc (cần tài khoản LunaClient).
//! Máy chủ: `services/badge-api/src/cosmetics.rs`. Mod trong game thấy đồ người khác qua `/v1/lookup`, tự tải gói.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::{Core, Error, Result};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticItem {
    pub id: String,
    pub name: String,
    /// cape | head | back | shoulder
    pub kind: String,
    /// free | plus | grant
    pub access: String,
    pub version: i64,
    pub size: i64,
    pub animated: bool,
    /// Ảnh xem trước (điền ở launcher từ gốc dịch vụ, không do máy chủ gửi).
    #[serde(default)]
    pub preview_url: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Wardrobe {
    pub owned: Vec<String>,
    pub equipped: BTreeMap<String, String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WardrobeView {
    pub catalog: Vec<CosmeticItem>,
    /// None = chưa đăng nhập tài khoản LunaClient (chỉ xem được danh mục).
    pub wardrobe: Option<Wardrobe>,
}

#[derive(Deserialize)]
struct CatalogRes {
    cosmetics: Vec<CosmeticItem>,
}

impl Core {
    fn badge_base(&self) -> Option<String> {
        let base = self.brand.ingame.badge_api.trim().trim_end_matches('/').to_owned();
        (!base.is_empty()).then_some(base)
    }

    pub async fn cosmetics_view(&self) -> Result<WardrobeView> {
        let base = self.badge_base().ok_or_else(|| Error::msg("Bản launcher này chưa có dịch vụ cosmetics"))?;
        let res = self.http.get(format!("{base}/v1/cosmetics/catalog")).send().await?;
        if !res.status().is_success() {
            return Err(Error::msg(format!("Không tải được danh mục cosmetics ({})", res.status().as_u16())));
        }
        let mut catalog = res.json::<CatalogRes>().await?.cosmetics;
        for c in &mut catalog {
            c.preview_url = format!("{base}/v1/cosmetics/file/{}-{}.png", c.id, c.version);
        }
        let wardrobe = match self.luna_token().await {
            Some(token) => {
                let r = self.http.get(format!("{base}/v1/account/cosmetics")).bearer_auth(token).send().await?;
                match r.status().as_u16() {
                    200 => Some(r.json::<Wardrobe>().await?),
                    401 => None,
                    s => return Err(Error::msg(format!("Không tải được tủ đồ ({s})"))),
                }
            }
            None => None,
        };
        Ok(WardrobeView { catalog, wardrobe })
    }

    /// Mặc (`id = Some`) / tháo (`None`) một ô: cape | head | back | shoulder.
    pub async fn cosmetics_equip(&self, slot: &str, id: Option<&str>) -> Result<Wardrobe> {
        let base = self.badge_base().ok_or_else(|| Error::msg("Bản launcher này chưa có dịch vụ cosmetics"))?;
        let token = self.luna_token().await.ok_or_else(|| Error::msg("Hãy đăng nhập tài khoản LunaClient (tab Tài khoản)"))?;
        let r = self
            .http
            .post(format!("{base}/v1/account/cosmetics/equip"))
            .bearer_auth(token)
            .json(&serde_json::json!({ "slot": slot, "id": id }))
            .send()
            .await?;
        match r.status().as_u16() {
            200 => Ok(r.json().await?),
            401 => Err(Error::msg("Phiên LunaClient đã hết hạn, hãy đăng nhập lại")),
            403 => Err(Error::msg("Bạn chưa sở hữu món này")),
            s => Err(Error::msg(format!("Không mặc được ({s})"))),
        }
    }
}
