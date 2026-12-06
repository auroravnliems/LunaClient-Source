// LUNA: cape LunaClient độ phân giải cao. Ô skin của Horizon chỉ 64×64 (cape 64×32 → cape 1024×512 của Luna nhoè hết),
// nên atlas có thêm `hud::LUNA_CAPE_SLOTS` ô 512×256 (`horizon/lunacape<i>`) riêng cho cape Luna. Mô hình cape đọc UV
// theo tỉ lệ trong sprite, nên ô lớn hơn vẫn khớp hình, chỉ nét hơn ×8. Hết ô (nhiều hơn số ô người dùng Luna cùng
// hiện) → cape đó dùng ô skin 64×64 như cũ (`luna::capes::low`).
use super::Game;
use horizon_client::hud::{LUNA_CAPE_H, LUNA_CAPE_SLOTS, LUNA_CAPE_W};
use std::cell::RefCell;
use std::collections::HashSet;

thread_local! {
    /// Khoá cape đang nằm ở từng ô HD (None = trống).
    static SLOTS: RefCell<[Option<String>; LUNA_CAPE_SLOTS]> = const { RefCell::new([const { None }; LUNA_CAPE_SLOTS]) };
}

fn slot_of(key: &str) -> Option<usize> {
    SLOTS.with(|s| s.borrow().iter().position(|k| k.as_deref() == Some(key)))
}

impl Game<'_> {
    /// Cape Luna `key` (ảnh HD `LUNA_CAPE_W`×`LUNA_CAPE_H`) vào atlas: ô HD nếu còn (hoặc ô của cape không còn ai đeo
    /// trong `in_use`), không thì ô skin 64×64.
    pub(super) fn luna_store_cape(&mut self, key: &str, hd: &[u8], in_use: &HashSet<String>) {
        if hd.len() != (LUNA_CAPE_W * LUNA_CAPE_H * 4) as usize {
            return;
        }
        let slot = slot_of(key).or_else(|| {
            SLOTS.with(|s| {
                let mut s = s.borrow_mut();
                let i = s.iter().position(|k| k.as_ref().is_none_or(|k| !in_use.contains(k)))?;
                if let Some(old) = s[i].replace(key.to_owned()) {
                    self.gui.atlas.sprites.remove(&old);
                }
                Some(i)
            })
        });
        let rect = slot.and_then(|i| self.gui.atlas.sprites.get(&format!("horizon/lunacape{i}")).copied());
        let Some(rect) = rect else {
            // Hết ô HD (hoặc atlas không có ô HD): ô skin thường.
            if let Some(i) = slot {
                SLOTS.with(|s| s.borrow_mut()[i] = None);
            }
            self.store_skin(key.to_owned(), horizon_client::luna::capes::low(hd));
            return;
        };
        let (w, h) = (self.gui.atlas.width as f32, self.gui.atlas.height as f32);
        self.map_patches.push(horizon_client::font::Patch {
            x: (rect.u0 * w).round() as u32,
            y: (rect.v0 * h).round() as u32,
            width: LUNA_CAPE_W,
            height: LUNA_CAPE_H,
            rgba: hd.to_vec(),
        });
        self.gui.atlas.sprites.insert(key.to_owned(), rect);
    }

    /// Cape Luna đang ở ô HD và có trong atlas (để `again_skin` cho vẽ).
    pub(super) fn luna_cape_ready(&self, location: &str) -> bool {
        location.starts_with("capes/luna/")
            && slot_of(location).is_some()
            && self.gui.atlas.sprites.contains_key(location)
    }
}
