// LUNA: cosmetics mô hình LunaClient (mũ, áo choàng, trượng, sách… — `horizon_client::luna::worn`) vẽ lên người chơi
// qua hook người chơi của Horizon, độc lập với cosmetics/cửa hàng của Horizon (`cosmetics/mod.rs`): luôn bật như mod
// Java, không phụ thuộc cài đặt "cosmetics người khác" của Horizon. Mũ ẩn khi đội mũ giáp; ẩn khi tàng hình.
// Texture mỗi lớp vào một ô 64×64 của atlas (id sprite riêng của Luna, `worn::SPRITE_BASE`).
use horizon_client::luna::worn;
use horizon_hooks::players::{Frame, Light, Look, PlayerDraw, PlayerModel, SpriteStore};
use std::sync::Mutex;

struct Hooks;
static HOOKS: Hooks = Hooks;

/// Sprite vẽ thiếu ở khung trước → đưa vào atlas ở khung sau (như cosmetics của Horizon).
static WANTED: Mutex<Vec<u64>> = Mutex::new(Vec::new());

pub(super) fn register() -> Result<(), horizon_hooks::TooLate> {
    horizon_hooks::register(&HOOKS)
}

impl horizon_hooks::Hooks for Hooks {
    fn frame(&self, _frame: &Frame, sprites: &mut dyn SpriteStore) {
        let wanted: Vec<u64> = std::mem::take(&mut *WANTED.lock().unwrap_or_else(|e| e.into_inner()));
        for id in wanted {
            if !sprites.has(id)
                && let Some(rgba) = worn::sprite_image(id)
            {
                sprites.put(id, rgba.as_ref().clone());
            }
        }
    }

    fn player_layers(&self, m: &PlayerModel, draw: &mut dyn PlayerDraw) {
        // Góc nhìn thứ nhất không có xương nào (`bone` trả None) nên tự bỏ qua.
        if m.invisible {
            return;
        }
        let Some(uuid) = m.uuid else { return };
        for item in worn::worn(uuid) {
            if item.slot == "head" && m.gear.head {
                continue;
            }
            let Some(matrix) = draw.bone(item.bone) else { continue };
            for layer in &item.layers {
                let Some(uv) = draw.sprite(layer.sprite) else {
                    let mut w = WANTED.lock().unwrap_or_else(|e| e.into_inner());
                    if !w.contains(&layer.sprite) {
                        w.push(layer.sprite);
                    }
                    continue;
                };
                let look = if layer.glow { Look::new(uv).lit(Light::Full) } else { Look::new(uv) };
                draw.draw(&layer.mesh, matrix, look, &mut |_| {});
            }
        }
    }
}
