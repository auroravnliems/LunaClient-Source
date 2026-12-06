// LUNA: tính năng nhỏ phần D của LunaClient (trạng thái + chữ ở `horizon_client::luna::extras`): phím Bấm giờ (J bắt
// đầu / dừng, K đặt lại) và Đếm Totem (nổ Totem: `totem_event` — mọi đường đều qua đó, cả chơi đơn nơi Totem của mình
// do "nửa server" trong máy xử lý; chết: sự kiện thực thể 3 của server). Bầu trời Luna nối ở
// `frame_geometry.rs`, Motion blur ở `screen_backgrounds.rs` (`requested_post_effects`), ô HUD ở `luna_menu.rs`.
use super::{Game, Screen};
use horizon_client::luna::{self, extras};
use horizon_client::text::Text;
use winit::keyboard::KeyCode;

const STOPWATCH_TOGGLE: KeyCode = KeyCode::KeyJ;
const STOPWATCH_RESET: KeyCode = KeyCode::KeyK;

/// Màu chữ dòng chat Đếm Totem (như mod Java: tím nhạt, trắng, xám).
const PURPLE: u32 = 0xFF55FF;
const WHITE: u32 = 0xFFFFFF;
const GRAY: u32 = 0xAAAAAA;

impl Game<'_> {
    /// Phím Bấm giờ lúc đang chơi (chỉ khi bật thẻ Bấm giờ). True = đã dùng.
    pub(super) fn luna_extras_key(&mut self, raw: KeyCode) -> bool {
        if self.screen != Screen::Playing || self.player.is_none() || luna::active().is_none() || !extras::stopwatch_on()
        {
            return false;
        }
        match raw {
            STOPWATCH_TOGGLE => extras::stopwatch_toggle(),
            STOPWATCH_RESET => extras::stopwatch_reset(),
            _ => return false,
        }
        true
    }

    /// Sự kiện thực thể 3 (chết) từ server: xoá số Totem của người đó.
    pub(super) fn luna_entity_event(&mut self, id: i32, event: i8) {
        if event != 3 || luna::active().is_none() {
            return;
        }
        if let Some(uuid) = self.remote_player_uuid(id as u32) {
            extras::entity_event(uuid, "", 3);
        }
    }

    /// Một Totem vừa nổ (`totem_event`): đếm cho người chơi đó (cả mình), báo trong chat khi là đối thủ.
    pub(super) fn luna_totem(&mut self, target: horizon_client::particles::TrackingTarget) {
        use horizon_client::particles::TrackingTarget;
        if luna::active().is_none() {
            return;
        }
        let own_id = self.own_entity_id();
        let (uuid, name, own) = match target {
            TrackingTarget::LocalPlayer => (self.own_uuid(), self.own_profile_name(), true),
            TrackingTarget::Entity(id) if id == own_id => (self.own_uuid(), self.own_profile_name(), true),
            TrackingTarget::Entity(id) => {
                let Some(uuid) = self.remote_player_uuid(id as u32) else {
                    return;
                };
                (uuid, self.remote_player_name(id as u32).map_or_else(|| "?".to_owned(), str::to_owned), false)
            }
        };
        if uuid == 0 {
            return;
        }
        let Some(count) = extras::entity_event(uuid, &name, 35) else {
            return;
        };
        if !own && extras::totems_on() && extras::totem_chat() {
            let line = Text::colored("☾ ", PURPLE)
                .append(Text::colored(name, WHITE))
                .append(Text::colored(format!(" đã nổ {count} Totem"), GRAY));
            self.chat_line(line);
        }
    }
}
