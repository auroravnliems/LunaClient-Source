use std::{
    collections::HashMap,
    sync::{Arc, atomic::AtomicBool},
};

use luna_core::{Core, auth::microsoft::DeviceCode};
use tokio::sync::{Mutex, oneshot};

use crate::{bridge::Bridge, presence::Presence};

pub struct AppState {
    pub core: Arc<Core>,
    /// Instance đang chạy → kênh để yêu cầu tắt game.
    pub running: Mutex<HashMap<String, oneshot::Sender<()>>>,
    /// Instance đang trong bước chuẩn bị (tải file), tránh bấm Chơi hai lần.
    pub preparing: Mutex<Vec<String>>,
    pub login_cancel: Arc<AtomicBool>,
    /// Huỷ đăng nhập tài khoản LunaClient (Discord) đang chờ.
    pub luna_login_cancel: Arc<AtomicBool>,
    pub pending_login: Mutex<Option<DeviceCode>>,
    pub presence: Arc<Presence>,
    /// Cầu nối với mod trong game (Radio, Media player); None nếu không mở được cổng.
    pub bridge: Option<Bridge>,
}

impl AppState {
    pub fn new(core: Arc<Core>, bridge: Option<Bridge>) -> Self {
        Self {
            bridge,
            presence: Arc::new(Presence::new(core.clone())),
            core,
            running: Mutex::new(HashMap::new()),
            preparing: Mutex::new(Vec::new()),
            login_cancel: Arc::new(AtomicBool::new(false)),
            luna_login_cancel: Arc::new(AtomicBool::new(false)),
            pending_login: Mutex::new(None),
        }
    }
}
