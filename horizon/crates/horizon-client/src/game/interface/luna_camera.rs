// LUNA: Zoom (giữ C) + Freelook (giữ Alt trái) của LunaClient — cài đặt + phép tính ở `horizon_client::luna::camera`.
// Zoom cấp giá trị cho `native_zoom_now` (đường zoom của mod native trong engine: FOV, mượt, độ nhạy chuột); freelook
// chuyển sang góc nhìn thứ ba khi giữ, chuột xoay camera chứ không xoay người, thả ra thì về góc nhìn cũ.
use super::{Game, Screen};
use horizon_client::camera::{CameraEntity, CameraType};
use horizon_client::luna::{self, camera};
use std::cell::Cell;
use winit::keyboard::KeyCode;

const ZOOM_KEY: KeyCode = KeyCode::KeyC;
const FREELOOK_KEY: KeyCode = KeyCode::AltLeft;

thread_local! {
    /// Freelook: góc nhìn trước khi bật (None = đang tắt) và độ lệch (yaw, pitch).
    static FREELOOK: Cell<Option<(CameraType, (f32, f32))>> = const { Cell::new(None) };
}

impl Game<'_> {
    fn luna_can_look(&self) -> bool {
        self.screen == Screen::Playing && self.player.is_some() && self.title.is_none() && luna::active().is_some()
    }
    /// Phím zoom/freelook lúc đang chơi: nuốt để không làm việc gốc (C = lưu thanh công cụ ở chế độ sáng tạo).
    pub(super) fn luna_camera_key(&self, raw: KeyCode) -> bool {
        self.luna_can_look()
            && ((raw == ZOOM_KEY && camera::zoom_on()) || (raw == FREELOOK_KEY && camera::freelook_on()))
    }
    fn luna_zoom_held(&self) -> bool {
        self.luna_can_look() && camera::zoom_on() && self.physical_keys.contains(&ZOOM_KEY)
    }
    /// Zoom Luna cho `native_zoom_now` khi không mod nào zoom.
    pub(super) fn luna_zoom(&self) -> Option<mod_api::Zoom> {
        if !self.luna_zoom_held() {
            return None;
        }
        let factor = camera::zoom_factor();
        Some(mod_api::Zoom { factor, smooth: camera::smooth_zoom(), turn: camera::zoom_turn(factor) })
    }
    /// Bánh xe khi đang giữ zoom: đổi mức phóng (không đổi ô thanh công cụ). True = đã dùng.
    pub(super) fn luna_zoom_scroll(&mut self, amount: f32) -> bool {
        if amount == 0.0 || !self.luna_zoom_held() {
            return false;
        }
        camera::set_zoom_factor(camera::zoom_step(camera::zoom_factor(), amount > 0.0));
        true
    }
    /// Mỗi khung: bật/tắt freelook theo phím Alt trái.
    pub(super) fn luna_freelook_update(&mut self) {
        let want = self.luna_can_look() && camera::freelook_on() && self.physical_keys.contains(&FREELOOK_KEY);
        match (FREELOOK.get(), want) {
            (None, true) => {
                let before = self.camera_type;
                if before.is_first_person() {
                    self.apply_camera_type(CameraType::ThirdPersonBack);
                }
                FREELOOK.set(Some((before, (0.0, 0.0))));
            }
            (Some((before, _)), false) => {
                FREELOOK.set(None);
                if self.camera_type != before {
                    self.apply_camera_type(before);
                }
            }
            _ => {}
        }
    }
    /// Chuột khi đang freelook: xoay camera, không xoay người. True = đã dùng.
    pub(super) fn luna_freelook_turn(&mut self, x: f64, y: f64) -> bool {
        let Some((before, offset)) = FREELOOK.get() else {
            return false;
        };
        let pitch = self.player.as_ref().map_or(0.0, |p| p.pitch);
        FREELOOK.set(Some((before, camera::freelook_turn(offset, pitch, x, y))));
        true
    }
    /// Thực thể camera với độ lệch freelook (góc nhìn thứ ba quanh nhân vật, có va chạm như game gốc).
    pub(super) fn luna_freelook_entity(&self, mut entity: CameraEntity) -> CameraEntity {
        if let Some((_, (yaw, pitch))) = FREELOOK.get() {
            entity.y_rot += yaw;
            entity.y_rot_o += yaw;
            entity.x_rot = (entity.x_rot + pitch).clamp(-90.0, 90.0);
            entity.x_rot_o = (entity.x_rot_o + pitch).clamp(-90.0, 90.0);
        }
        entity
    }
}
