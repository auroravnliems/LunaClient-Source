// LUNA: menu mod LunaClient trong thế giới (Right Shift) — giao diện + danh mục ở `horizon_client::luna::menu`;
// tệp này chỉ nối nó với vòng game: mở/đóng, chuột, bánh xe, phím, chữ gõ vào ô tìm. Chỉ có khi chạy từ launcher
// LunaClient (`luna::active()`), không thì Right Shift vẫn như Horizon gốc.
use super::{Game, Screen};
use horizon_client::{
    extras_hud::Corners,
    hud::HudBatch,
    luna::{self, menu::Outcome, widgets},
    pvp_hud::{self, Icon, Line, WidgetId},
};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use winit::event::KeyEvent;
use winit::keyboard::{KeyCode, PhysicalKey};

thread_local! {
    /// Chữ ô RAM và lúc đọc (đọc bộ nhớ tiến trình mỗi giây một lần, không phải mỗi khung).
    static MEMORY: RefCell<Option<(Instant, String)>> = const { RefCell::new(None) };
}

/// Phím mở menu mod (giống mod Java).
const MENU_KEY: KeyCode = KeyCode::ShiftRight;

impl Game<'_> {
    /// Right Shift lúc đang chơi: mở menu mod Luna. True = phím đã dùng.
    pub(super) fn luna_menu_key_press(&mut self, raw: KeyCode) -> bool {
        if raw != MENU_KEY || self.screen != Screen::Playing || luna::active().is_none() {
            return false;
        }
        self.open_luna_menu();
        self.screen == Screen::LunaMods
    }
    pub(super) fn open_luna_menu(&mut self) {
        if self.player.is_none() || self.title.is_some() {
            return;
        }
        self.native_input.mappings.release_all();
        self.keys.clear();
        luna::menu::open();
        self.screen = Screen::LunaMods;
        self.capture(false);
    }
    pub(super) fn close_luna_menu(&mut self) {
        luna::menu::forget();
        self.settings.save(&Self::options_path());
        self.screen = Screen::Playing;
        self.capture(true);
    }
    pub(super) fn draw_luna_menu(&mut self, batch: &mut HudBatch) {
        let Some(cfg) = luna::active() else {
            return;
        };
        luna::menu::draw(&cfg, &self.gui.atlas, batch, self.cursor, &self.settings);
    }
    /// Chuột trái / phải.
    pub(super) fn luna_menu_press(&mut self, right: bool) {
        let out = luna::menu::press(self.cursor.0, self.cursor.1, right, &mut self.settings);
        self.luna_menu_outcome(out);
    }
    pub(super) fn luna_menu_scroll(&mut self, amount: f32) {
        luna::menu::scroll(amount);
    }
    /// Một phím khi menu đang mở (màn hình `takes_presses`): Esc, Backspace, Enter, Right Shift đóng; chữ vào ô tìm.
    pub(super) fn luna_menu_key(&mut self, event: &KeyEvent) {
        let PhysicalKey::Code(code) = event.physical_key else {
            return;
        };
        self.luna_menu_code(code, event.text.as_deref());
    }
    /// Phím `code` (kèm chữ của nó, nếu có) khi menu đang mở — từ cửa sổ hoặc `horizon-ctl key`.
    pub(super) fn luna_menu_code(&mut self, code: KeyCode, text: Option<&str>) {
        let key = match code {
            KeyCode::Escape => Some(luna::menu::Key::Escape),
            KeyCode::Backspace => Some(luna::menu::Key::Backspace),
            KeyCode::Enter | KeyCode::NumpadEnter => Some(luna::menu::Key::Enter),
            MENU_KEY if !luna::menu::typing() => {
                self.close_luna_menu();
                return;
            }
            _ => None,
        };
        if let Some(key) = key {
            let out = luna::menu::key(key);
            self.luna_menu_outcome(out);
        } else if luna::menu::typing()
            && self.types_text()
            && let Some(text) = text
        {
            luna::menu::type_text(text);
        }
    }
    /// Ô tìm đang nhận chữ (cho bộ gõ / ký tự không kèm phím).
    pub(super) fn luna_menu_typing(&self) -> bool {
        self.screen == Screen::LunaMods && luna::menu::typing()
    }
    pub(super) fn luna_menu_type(&mut self, text: &str) {
        luna::menu::type_text(text);
    }
    /// Trình chỉnh HUD đóng: mở từ menu thì quay lại menu.
    pub(super) fn luna_menu_after_hud_editor(&mut self) -> bool {
        if !luna::menu::take_back_from_hud() || luna::active().is_none() {
            return false;
        }
        self.screen = Screen::Playing;
        self.open_luna_menu();
        self.screen == Screen::LunaMods
    }
    /// Ép tắt tính năng chủ server/brand khoá (gọi mỗi khung HUD; danh sách trống thì không làm gì).
    pub(super) fn luna_enforce(&mut self) {
        if let Some(cfg) = luna::active() {
            luna::menu::enforce(&cfg, &mut self.settings);
        }
    }
    fn luna_menu_outcome(&mut self, out: Outcome) {
        match out {
            Outcome::None => {}
            Outcome::Click => self.audio.play_button_click(),
            Outcome::Saved => {
                self.audio.play_button_click();
                self.settings.save(&Self::options_path());
            }
            Outcome::Close => {
                self.audio.play_button_click();
                self.close_luna_menu();
            }
            Outcome::HudEditor => {
                self.audio.play_button_click();
                luna::menu::forget();
                self.screen = Screen::Playing;
                self.open_hud_editor(false);
            }
            Outcome::HorizonOptions => {
                self.audio.play_button_click();
                luna::menu::forget();
                self.settings.save(&Self::options_path());
                self.open_options_at(false, horizon_client::options_ui::Page::Pvp);
            }
        }
    }

    /// Ô HUD riêng của Luna, sau các ô của Horizon; vị trí kéo thả dùng chung `Layout` → trình chỉnh HUD gốc kéo được.
    pub(super) fn draw_luna_widgets(
        &mut self,
        batch: &mut HudBatch,
        corners: &mut Corners,
        style: &super::pvp::Style,
        boxes: &mut Vec<(WidgetId, [f32; 4])>,
        screen: (f32, f32),
    ) {
        if !widgets::any() {
            return;
        }
        let editing = self.hud_editing();
        let layout = self.settings.extras.pvp.layout;
        for d in widgets::ALL {
            if !widgets::on(d.id) {
                continue;
            }
            let Some(p) = self.player.as_ref() else {
                return;
            };
            let text = match d.id {
                "direction" => Some(widgets::direction(self.yaw)),
                "memory" => Some(Self::luna_memory_text()),
                "daycounter" => Some(widgets::day(self.world.day_time as i64)),
                "packdisplay" => Some(widgets::pack(&self.settings.resource_packs)),
                "food" => Some(widgets::food(p.health.food.food, p.health.food.saturation)),
                "sprint" => widgets::movement(
                    p.sprinting,
                    p.local_crouching,
                    p.flying,
                    self.settings.toggle_sprint,
                    self.settings.toggle_crouch,
                ),
                _ => None,
            };
            // Đếm Totem nhiều dòng, Bấm giờ ẩn khi đang ở 0 (`luna::extras`).
            let mut texts: Vec<String> = match d.id {
                "totempops" => luna::extras::totem_lines(),
                "stopwatch" => luna::extras::stopwatch_text().into_iter().collect(),
                // Radio / Media player: ẩn khi không phát gì (`luna::media`, hỏi launcher mỗi 2 giây ở luồng nền).
                "mediaplayer" => luna::media::track_lines(&luna::media::track()),
                "radio" => luna::media::radio_line(&luna::media::radio()).into_iter().collect(),
                _ => text.into_iter().collect(),
            };
            if texts.is_empty() {
                if !editing {
                    continue;
                }
                texts.push(widgets::stand_in(d.id).to_owned());
            }
            let atlas = &self.gui.atlas;
            let width = |s: &str| HudBatch::text_width(atlas, s);
            let lines: Vec<Line> = texts.into_iter().map(|t| Line::new(Icon::None, t, &width)).collect();
            let size = pvp_hud::size(&lines);
            let corner = widgets::corner(d.id);
            if let Some(rect) = self.widget_rect(corners, layout.get(d.widget), corner, size, screen) {
                self.paint_widget(batch, rect, &lines, size, style);
                boxes.push((d.widget, rect));
            }
        }
    }
    fn luna_memory_text() -> String {
        MEMORY.with(|m| {
            let mut m = m.borrow_mut();
            if let Some((at, text)) = m.as_ref()
                && at.elapsed() < Duration::from_secs(1)
            {
                return text.clone();
            }
            let text = horizon_system::rss_bytes(std::process::id()).map_or_else(|| "RAM —".to_owned(), widgets::memory);
            *m = Some((Instant::now(), text.clone()));
            text
        })
    }

    /// Menu mod đang mở dạng lớp phủ trên màn hình chính (nút "Menu mod" ở cột phải).
    pub(super) fn luna_title_menu(&self) -> bool {
        self.title.is_some() && self.screen != Screen::Options && luna::menu::over_title()
    }
    pub(super) fn luna_title_press(&mut self, right: bool) {
        let out = luna::menu::press(self.cursor.0, self.cursor.1, right, &mut self.settings);
        self.luna_title_outcome(out);
    }
    pub(super) fn luna_title_code(&mut self, code: KeyCode, text: Option<&str>) {
        let key = match code {
            KeyCode::Escape => Some(luna::menu::Key::Escape),
            KeyCode::Backspace => Some(luna::menu::Key::Backspace),
            KeyCode::Enter | KeyCode::NumpadEnter => Some(luna::menu::Key::Enter),
            MENU_KEY if !luna::menu::typing() => {
                luna::menu::close_over_title();
                return;
            }
            _ => None,
        };
        if let Some(key) = key {
            let out = luna::menu::key(key);
            self.luna_title_outcome(out);
        } else if luna::menu::typing()
            && self.types_text()
            && let Some(text) = text
        {
            luna::menu::type_text(text);
        }
    }
    fn luna_title_outcome(&mut self, out: Outcome) {
        match out {
            Outcome::None => {}
            Outcome::Click => self.audio.play_button_click(),
            Outcome::Saved => {
                self.audio.play_button_click();
                self.settings.save(&Self::options_path());
            }
            Outcome::Close | Outcome::HudEditor => {
                self.audio.play_button_click();
                luna::menu::close_over_title();
            }
            Outcome::HorizonOptions => {
                self.audio.play_button_click();
                luna::menu::close_over_title();
                self.settings.save(&Self::options_path());
                self.open_options_at(true, horizon_client::options_ui::Page::Pvp);
            }
        }
    }
}
