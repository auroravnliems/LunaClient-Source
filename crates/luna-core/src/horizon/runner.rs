//! Chạy `horizon-prepare` / `horizon-client`: dựng tham số, đọc tiến độ `--progress json`, đưa phiên đăng nhập
//! qua stdin (không bao giờ qua dòng lệnh hay log), phân loại mã thoát.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
};

use serde::Serialize;
use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, Command},
};

use super::api::{ClientApi, HasOptions, PrepareApi};
use crate::{
    Error, Result,
    auth::LaunchAuth,
    download::{Progress, ProgressFn},
};

/// Tên giai đoạn tiến độ của `horizon-prepare` trên giao diện (`launch-progress`).
pub const STAGE_PREPARE: &str = "horizon-prepare";
/// Thanh tiến độ của `horizon-prepare` chia 1000 nấc (fraction 0..1).
pub const PREPARE_TOTAL: u64 = 1000;

// ───────────────────────── tiến độ `--progress json` ─────────────────────────

/// Một dòng stdout của `horizon-prepare --progress json`.
#[derive(Debug, Clone, PartialEq)]
pub enum ProgressLine {
    Message(String),
    Fraction(f64),
    Error(String),
    /// Dòng không có khoá nào mình biết (hoặc không phải JSON): bỏ qua.
    Ignored,
}

/// Mỗi dòng là một đối tượng JSON: `{"message"}`, `{"fraction"}` 0..1, `{"error"}` (dòng cuối khi lỗi).
/// Khoá lạ bị bỏ qua; dòng nhiều khoá thì lỗi thắng, rồi thông điệp, rồi tỷ lệ.
pub fn parse_progress_line(line: &str) -> ProgressLine {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(line.trim()) else { return ProgressLine::Ignored };
    if let Some(e) = map.get("error").and_then(Value::as_str) {
        return ProgressLine::Error(e.to_owned());
    }
    if let Some(m) = map.get("message").and_then(Value::as_str) {
        return ProgressLine::Message(m.to_owned());
    }
    if let Some(f) = map.get("fraction").and_then(Value::as_f64)
        && f.is_finite()
    {
        return ProgressLine::Fraction(f.clamp(0.0, 1.0));
    }
    ProgressLine::Ignored
}

// ───────────────────────── tham số ─────────────────────────

/// Đường dẫn đưa cho `horizon-prepare --prepare`.
#[derive(Debug, Clone)]
pub struct PrepareInputs {
    pub server_jar: PathBuf,
    pub version_json: PathBuf,
    pub client_jar: PathBuf,
    pub libraries_dir: PathBuf,
    pub assets_dir: PathBuf,
    pub java_home: PathBuf,
    pub output: PathBuf,
}

fn require(api: &impl HasOptions, name: &str) -> Result<()> {
    if api.has(name) {
        Ok(())
    } else {
        Err(Error::msg(format!(
            "Bản Horizon này không hỗ trợ tuỳ chọn {name} (Launch API đã đổi). Hãy cập nhật LunaClient."
        )))
    }
}

fn path_arg(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// `horizon-prepare --prepare …`: chỉ gồm option có trong `--launch-api` của build; thiếu option bắt buộc thì báo lỗi.
pub fn prepare_args(api: &PrepareApi, i: &PrepareInputs) -> Result<Vec<String>> {
    for name in [
        "--prepare",
        "--server-jar",
        "--version-json",
        "--client-jar",
        "--libraries-dir",
        "--assets-dir",
        "--java-home",
        "--output",
        "--complete",
        "--progress",
    ] {
        require(api, name)?;
    }
    let mut a = vec!["--prepare".to_owned()];
    for (name, path) in [
        ("--server-jar", &i.server_jar),
        ("--version-json", &i.version_json),
        ("--client-jar", &i.client_jar),
        ("--libraries-dir", &i.libraries_dir),
        ("--assets-dir", &i.assets_dir),
        ("--java-home", &i.java_home),
        ("--output", &i.output),
    ] {
        a.push(name.to_owned());
        a.push(path_arg(path));
    }
    a.extend(["--complete".to_owned(), "--progress".to_owned(), "json".to_owned()]);
    Ok(a)
}

pub fn check_args(api: &PrepareApi, output: &Path) -> Result<Vec<String>> {
    require(api, "--check")?;
    require(api, "--output")?;
    Ok(vec!["--check".into(), "--output".into(), path_arg(output)])
}

/// Tuỳ chọn mỗi lần chạy game.
#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    pub resources: PathBuf,
    pub game_dir: PathBuf,
    pub home: PathBuf,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// `host[:port]`, vào thẳng server khi game mở.
    pub join_server: Option<String>,
    /// Chế độ thử nghiệm vào server cũ hơn 26.3 (biến môi trường `HORIZON_OLDER_SERVERS=1`).
    pub older_servers: bool,
    /// Cầu nối launcher (cổng, token) cho Radio / Media player của bản Luna (`LUNACLIENT_BRIDGE_PORT/TOKEN`).
    /// Exe chính thức bỏ qua hai biến này.
    pub bridge: Option<(u16, String)>,
}

/// Tham số `horizon-client`. KHÔNG chứa token: phiên đăng nhập đi qua `--session-stdin`.
pub fn client_args(api: &ClientApi, o: &RunOptions) -> Result<Vec<String>> {
    // Không có cách đưa phiên đăng nhập an toàn thì không chạy (không bao giờ hạ xuống tham số dòng lệnh).
    for name in ["--resources", "--game-dir", "--home", "--session-stdin"] {
        require(api, name)?;
    }
    let mut a = vec![
        "--resources".to_owned(),
        path_arg(&o.resources),
        "--game-dir".to_owned(),
        path_arg(&o.game_dir),
        "--home".to_owned(),
        path_arg(&o.home),
    ];
    if let (Some(w), Some(h)) = (o.width, o.height)
        && api.has("--width")
        && api.has("--height")
    {
        a.extend(["--width".to_owned(), w.to_string(), "--height".to_owned(), h.to_string()]);
    }
    if let Some(s) = &o.join_server
        && api.has("--quickPlayMultiplayer")
    {
        a.extend(["--quickPlayMultiplayer".to_owned(), s.clone()]);
    }
    a.push("--session-stdin".into());
    Ok(a)
}

/// Biến môi trường thêm cho game: tắt Discord riêng của Horizon (launcher đã có Rich Presence), tuỳ chọn server cũ.
/// Biến môi trường của `horizon-client`. Có token cầu nối → đừng in ra log.
pub fn client_env(o: &RunOptions) -> Vec<(&'static str, String)> {
    let mut env = vec![("HORIZON_NO_DISCORD", "1".to_owned())];
    if o.older_servers {
        env.push(("HORIZON_OLDER_SERVERS", "1".to_owned()));
    }
    if let Some((port, token)) = &o.bridge {
        env.push(("LUNACLIENT_BRIDGE_PORT", port.to_string()));
        env.push(("LUNACLIENT_BRIDGE_TOKEN", token.clone()));
    }
    env
}

// ───────────────────────── phiên đăng nhập ─────────────────────────

#[derive(Serialize)]
struct SessionJson<'a> {
    name: &'a str,
    uuid: &'a str,
    access_token: &'a str,
    user_type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    xuid: Option<&'a str>,
}

/// Phiên đăng nhập JSON ghi vào stdin của game. Chứa token: chỉ được ghi vào stdin, không log, không in.
pub fn session_json(auth: &LaunchAuth) -> Result<String> {
    owner_gate(auth)?;
    let xuid = Some(auth.xuid.as_str()).filter(|x| !x.is_empty() && *x != "0");
    Ok(serde_json::to_string(&SessionJson {
        name: &auth.name,
        uuid: &auth.uuid,
        access_token: &auth.access_token,
        user_type: "msa",
        xuid,
    })?)
}

/// Cổng chủ sở hữu bắt buộc của Horizon: chỉ tài khoản Microsoft sở hữu Minecraft Java Edition.
/// (Tài khoản Microsoft của launcher chỉ tồn tại khi hồ sơ Minecraft lấy được, nghĩa là đã sở hữu bản quyền.)
pub fn owner_gate(auth: &LaunchAuth) -> Result<()> {
    if auth.user_type == "msa" && !auth.access_token.is_empty() {
        Ok(())
    } else {
        Err(Error::msg(
            "Horizon chỉ chạy với tài khoản Microsoft sở hữu Minecraft: Java Edition (theo quy định của Horizon và EULA của Mojang). \
             Tài khoản offline không dùng được: hãy đăng nhập Microsoft ở mục Tài khoản rồi chọn tài khoản đó.",
        ))
    }
}

// ───────────────────────── mã thoát / báo cáo lỗi ─────────────────────────

/// Kết cục khi game kết thúc, theo bảng mã thoát của Launch API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitOutcome {
    /// Mã 0: người chơi thoát bình thường.
    Normal,
    /// Mã 1 hoặc 101: game dừng vì lỗi; `report` là đường dẫn báo cáo lỗi (dòng stderr cuối).
    Crashed { code: i32, report: Option<String> },
    /// Mã 2: dòng lệnh bị từ chối — lỗi của launcher.
    BadArgs { stderr: String },
    /// Mã khác (hoặc bị hệ điều hành kết thúc).
    Abnormal { code: Option<i32> },
    /// Launcher chủ động tắt game.
    Killed,
}

/// Đường dẫn báo cáo lỗi: phần sau `prefix` ở dòng khớp CUỐI CÙNG của stderr.
pub fn parse_crash_report(stderr: &[String], prefix: &str) -> Option<String> {
    stderr
        .iter()
        .rev()
        .find_map(|l| l.trim().strip_prefix(prefix.trim_end()).map(|rest| rest.trim().to_owned()))
        .filter(|p| !p.is_empty())
}

pub fn classify_exit(code: Option<i32>, killed: bool, stderr: &[String], crash_prefix: &str) -> ExitOutcome {
    if killed {
        return ExitOutcome::Killed;
    }
    match code {
        Some(0) => ExitOutcome::Normal,
        Some(c @ (1 | 101)) => ExitOutcome::Crashed { code: c, report: parse_crash_report(stderr, crash_prefix) },
        Some(2) => {
            ExitOutcome::BadArgs { stderr: stderr.iter().rev().take(5).rev().cloned().collect::<Vec<_>>().join(" | ") }
        }
        other => ExitOutcome::Abnormal { code: other },
    }
}

impl ExitOutcome {
    /// Thông điệp tiếng Việt cho người chơi; `None` khi không có gì cần báo.
    pub fn message(&self) -> Option<String> {
        match self {
            ExitOutcome::Normal | ExitOutcome::Killed => None,
            ExitOutcome::Crashed { code, report } => Some(match report {
                Some(p) => format!("Horizon bị lỗi và dừng (mã {code}). Báo cáo lỗi đã lưu tại: {p}"),
                None => format!("Horizon bị lỗi và dừng (mã {code}), không thấy đường dẫn báo cáo lỗi trong log."),
            }),
            ExitOutcome::BadArgs { stderr } => Some(format!(
                "Horizon từ chối tham số khởi động (lỗi của launcher, hãy báo cho nhà phát triển): {stderr}"
            )),
            ExitOutcome::Abnormal { code } => Some(match code {
                Some(c) => format!("Horizon đã tắt bất thường (mã {c})."),
                None => "Horizon đã tắt bất thường.".to_owned(),
            }),
        }
    }
}

// ───────────────────────── chạy tiến trình ─────────────────────────

fn base_command(exe: &Path, cwd: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.current_dir(cwd).kill_on_drop(false);
    #[cfg(windows)]
    cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    cmd
}

/// `horizon-prepare --check`: `true` khi tài nguyên đầy đủ và còn mới (mã 0); mã 1 = còn thiếu, cần chuẩn bị lại.
pub async fn run_check(exe: &Path, cwd: &Path, api: &PrepareApi, output: &Path) -> Result<bool> {
    let args = check_args(api, output)?;
    let out = base_command(exe, cwd)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| Error::msg(format!("Không chạy được horizon-prepare --check: {e}")))?;
    match out.status.code() {
        Some(0) => Ok(true),
        Some(1) => {
            let gaps = String::from_utf8_lossy(&out.stdout);
            log::info!(
                "Tài nguyên Horizon chưa đủ/chưa mới, cần chuẩn bị lại: {}",
                gaps.lines().take(5).collect::<Vec<_>>().join(" | ")
            );
            Ok(false)
        }
        Some(2) => Err(Error::msg(format!(
            "horizon-prepare từ chối tham số --check (lỗi của launcher): {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))),
        other => Err(Error::msg(format!("horizon-prepare --check thoát bất thường (mã {other:?})"))),
    }
}

/// `horizon-prepare --prepare … --complete --progress json`: đẩy `message`/`fraction` lên `progress`.
pub async fn run_prepare(exe: &Path, cwd: &Path, args: &[String], progress: &ProgressFn) -> Result<()> {
    let mut child = base_command(exe, cwd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error::msg(format!("Không chạy được horizon-prepare: {e}")))?;
    let stdout = child.stdout.take().expect("stdout đã pipe");
    let stderr = child.stderr.take().expect("stderr đã pipe");
    // stderr là chữ cho người đọc: gom đuôi để báo lỗi (phải đọc song song kẻo đầy ống làm tiến trình đứng).
    let err_task = tokio::spawn(async move {
        let mut tail: Vec<String> = Vec::new();
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            log::debug!("[horizon-prepare] {l}");
            tail.push(l);
            if tail.len() > 30 {
                tail.remove(0);
            }
        }
        tail
    });

    let mut fraction = 0.0f64;
    let mut last_error: Option<String> = None;
    let report = |done: u64, detail: Option<String>| {
        progress(Progress { stage: STAGE_PREPARE.to_owned(), done, total: PREPARE_TOTAL, detail });
    };
    report(0, None);
    let mut lines = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        match parse_progress_line(&line) {
            ProgressLine::Message(m) => {
                log::info!("[horizon-prepare] {m}");
                report((fraction * PREPARE_TOTAL as f64) as u64, Some(m));
            }
            // Tỷ lệ không bao giờ giảm.
            ProgressLine::Fraction(f) => {
                fraction = fraction.max(f);
                report((fraction * PREPARE_TOTAL as f64) as u64, None);
            }
            ProgressLine::Error(e) => last_error = Some(e),
            ProgressLine::Ignored => {}
        }
    }
    let status = child.wait().await?;
    let tail = err_task.await.unwrap_or_default();
    match status.code() {
        Some(0) => {
            report(PREPARE_TOTAL, None);
            Ok(())
        }
        Some(2) => Err(Error::msg(format!(
            "horizon-prepare từ chối tham số (lỗi của launcher): {}",
            tail.iter().rev().take(3).rev().cloned().collect::<Vec<_>>().join(" | ")
        ))),
        code => Err(Error::msg(format!(
            "Chuẩn bị tài nguyên Horizon thất bại (mã {code:?}): {}",
            last_error
                .or_else(|| tail.last().cloned())
                .unwrap_or_else(|| "horizon-prepare không nói rõ lý do".to_owned())
        ))),
    }
}

/// Tiến trình game Horizon đang chạy.
pub struct RunningClient {
    pub child: Child,
}

/// Mở `horizon-client`, ghi phiên đăng nhập vào stdin rồi đóng stdin. stdout/stderr để người gọi đọc.
pub async fn spawn_client(
    exe: &Path,
    cwd: &Path,
    api: &ClientApi,
    o: &RunOptions,
    auth: &LaunchAuth,
) -> Result<RunningClient> {
    let session = session_json(auth)?; // chặn tài khoản offline ngay tại đây, trước mọi việc khác
    let args = client_args(api, o)?;
    let mut cmd = base_command(exe, cwd);
    cmd.args(&args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for (k, v) in client_env(o) {
        cmd.env(k, v);
    }
    let mut child =
        cmd.spawn().map_err(|e| Error::msg(format!("Không khởi động được Horizon ({}): {e}", exe.display())))?;
    let mut stdin = child.stdin.take().expect("stdin đã pipe");
    let write = async {
        stdin.write_all(session.as_bytes()).await?;
        stdin.shutdown().await
    };
    if let Err(e) = write.await {
        let _ = child.kill().await;
        return Err(Error::msg(format!("Không gửi được phiên đăng nhập cho Horizon: {e}")));
    }
    drop(stdin);
    Ok(RunningClient { child })
}

/// Giữ ~N dòng stderr cuối để tìm dòng báo cáo lỗi khi game thoát.
#[derive(Clone, Default)]
pub struct StderrTail(pub Arc<std::sync::Mutex<Vec<String>>>);

impl StderrTail {
    pub fn push(&self, line: &str) {
        if let Ok(mut v) = self.0.lock() {
            v.push(line.to_owned());
            if v.len() > 60 {
                v.remove(0);
            }
        }
    }
    pub fn snapshot(&self) -> Vec<String> {
        self.0.lock().map(|v| v.clone()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::horizon::api::{parse_client, parse_prepare};

    const CLIENT: &str = include_str!("../../tests/fixtures/horizon/client-launch-api.json");
    const PREPARE: &str = include_str!("../../tests/fixtures/horizon/prepare-launch-api.json");

    fn auth(user_type: &'static str) -> LaunchAuth {
        LaunchAuth {
            name: "Alex".into(),
            uuid: "069a79f444e94726a5befca90e38aaf5".into(),
            access_token: "TOKEN-BI-MAT-1234567890".into(),
            xuid: "2535428000000000".into(),
            user_type,
        }
    }

    #[test]
    fn phan_tich_dong_tien_do() {
        assert_eq!(
            parse_progress_line(r#"{"message":"Đang xuất thanh ghi"}"#),
            ProgressLine::Message("Đang xuất thanh ghi".into())
        );
        assert_eq!(parse_progress_line(r#"{"fraction":0.25}"#), ProgressLine::Fraction(0.25));
        assert_eq!(parse_progress_line(r#"{"fraction":1.7}"#), ProgressLine::Fraction(1.0));
        assert_eq!(parse_progress_line(r#"{"error":"thiếu file"}"#), ProgressLine::Error("thiếu file".into()));
        // Khoá lạ / dòng không phải JSON / mảng: bỏ qua.
        assert_eq!(parse_progress_line(r#"{"khac":1}"#), ProgressLine::Ignored);
        assert_eq!(parse_progress_line("đây là chữ thường"), ProgressLine::Ignored);
        assert_eq!(parse_progress_line("[1,2]"), ProgressLine::Ignored);
        assert_eq!(parse_progress_line(""), ProgressLine::Ignored);
        // Nhiều khoá: lỗi thắng; khoá lạ đi kèm không làm hỏng.
        assert_eq!(parse_progress_line(r#"{"message":"a","error":"b"}"#), ProgressLine::Error("b".into()));
        assert_eq!(parse_progress_line(r#"{"fraction":0.5,"moi":true}"#), ProgressLine::Fraction(0.5));
        assert_eq!(parse_progress_line(r#"{"fraction":"x"}"#), ProgressLine::Ignored);
    }

    fn opts() -> RunOptions {
        RunOptions {
            resources: "R".into(),
            game_dir: "G".into(),
            home: "G".into(),
            width: Some(1280),
            height: Some(720),
            join_server: Some("lunanw.online:23313".into()),
            older_servers: false,
            bridge: None,
        }
    }

    #[test]
    fn tham_so_chay_game_khong_chua_token() {
        let api = parse_client(CLIENT).unwrap();
        let args = client_args(&api, &opts()).unwrap();
        assert_eq!(
            args,
            vec![
                "--resources",
                "R",
                "--game-dir",
                "G",
                "--home",
                "G",
                "--width",
                "1280",
                "--height",
                "720",
                "--quickPlayMultiplayer",
                "lunanw.online:23313",
                "--session-stdin"
            ]
        );
        let a = auth("msa");
        let joined = args.join(" ");
        assert!(!joined.contains(&a.access_token) && !joined.contains(&a.uuid) && !joined.contains("access_token"));
        // Chỉ truyền option có trong danh sách: bỏ --quickPlayMultiplayer khỏi API thì không truyền nữa.
        let mut api2 = api.clone();
        api2.options.retain(|o| o.name != "--quickPlayMultiplayer" && o.name != "--width");
        let args2 = client_args(&api2, &opts()).unwrap();
        assert!(!args2.contains(&"--quickPlayMultiplayer".to_owned()) && !args2.contains(&"--width".to_owned()));
        // Không có --session-stdin thì không chạy.
        let mut api3 = api.clone();
        api3.options.retain(|o| o.name != "--session-stdin");
        assert!(client_args(&api3, &opts()).is_err());
    }

    #[test]
    fn tham_so_prepare() {
        let api = parse_prepare(PREPARE).unwrap();
        let i = PrepareInputs {
            server_jar: "S".into(),
            version_json: "V".into(),
            client_jar: "C".into(),
            libraries_dir: "L".into(),
            assets_dir: "A".into(),
            java_home: "J".into(),
            output: "O".into(),
        };
        let args = prepare_args(&api, &i).unwrap();
        assert_eq!(args[0], "--prepare");
        assert_eq!(&args[args.len() - 3..], ["--complete", "--progress", "json"]);
        let pos = args.iter().position(|a| a == "--java-home").unwrap();
        assert_eq!(args[pos + 1], "J");
        assert_eq!(check_args(&api, Path::new("O")).unwrap(), vec!["--check", "--output", "O"]);
        let mut thieu = api.clone();
        thieu.options.retain(|o| o.name != "--complete");
        assert!(prepare_args(&thieu, &i).is_err());
    }

    #[test]
    fn moi_truong_game() {
        let mut o = opts();
        assert_eq!(client_env(&o), vec![("HORIZON_NO_DISCORD", "1".to_owned())]);
        o.older_servers = true;
        assert!(client_env(&o).contains(&("HORIZON_OLDER_SERVERS", "1".to_owned())));
        o.bridge = Some((4321, "abc".into()));
        let env = client_env(&o);
        assert!(env.contains(&("LUNACLIENT_BRIDGE_PORT", "4321".to_owned())));
        assert!(env.contains(&("LUNACLIENT_BRIDGE_TOKEN", "abc".to_owned())));
    }

    #[test]
    fn phien_dang_nhap_va_cong_chu_so_huu() {
        let a = auth("msa");
        let json: Value = serde_json::from_str(&session_json(&a).unwrap()).unwrap();
        assert_eq!(json["name"], "Alex");
        assert_eq!(json["uuid"], "069a79f444e94726a5befca90e38aaf5");
        assert_eq!(json["access_token"], "TOKEN-BI-MAT-1234567890");
        assert_eq!(json["user_type"], "msa");
        assert_eq!(json["xuid"], "2535428000000000");
        // xuid "0" (không đọc được từ token) thì bỏ trường.
        let mut b = auth("msa");
        b.xuid = "0".into();
        assert!(serde_json::from_str::<Value>(&session_json(&b).unwrap()).unwrap().get("xuid").is_none());
        // Tài khoản offline bị từ chối bằng thông báo tiếng Việt.
        let err = session_json(&auth("legacy")).unwrap_err().to_string();
        assert!(err.contains("Microsoft") && err.contains("offline"), "{err}");
        assert!(owner_gate(&auth("legacy")).is_err());
    }

    #[test]
    fn phan_tich_stderr_va_ma_thoat() {
        let prefix = "Horizon: crash report saved to ";
        let stderr: Vec<String> = [
            "Horizon: not signed in: x",
            "Horizon: crash report saved to C:\\a\\crash-old.txt",
            "thread 'main' panicked",
            "Horizon: crash report saved to C:\\a b\\crash-2026-11-18_10.00.00-client.txt",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        assert_eq!(
            parse_crash_report(&stderr, prefix).as_deref(),
            Some("C:\\a b\\crash-2026-11-18_10.00.00-client.txt")
        );
        assert_eq!(parse_crash_report(&["không có gì".to_owned()], prefix), None);
        assert_eq!(parse_crash_report(&["Horizon: crash report saved to ".to_owned()], prefix), None);

        assert_eq!(classify_exit(Some(0), false, &stderr, prefix), ExitOutcome::Normal);
        assert_eq!(classify_exit(None, true, &stderr, prefix), ExitOutcome::Killed);
        for c in [1, 101] {
            let o = classify_exit(Some(c), false, &stderr, prefix);
            assert!(
                matches!(&o, ExitOutcome::Crashed { code, report: Some(p) } if *code == c && p.ends_with("client.txt")),
                "{o:?}"
            );
            assert!(o.message().unwrap().contains("Báo cáo lỗi đã lưu tại"));
        }
        let bad = classify_exit(Some(2), false, &["Horizon: --width: not a number".to_owned()], prefix);
        assert!(bad.message().unwrap().contains("--width"));
        assert!(matches!(classify_exit(Some(-1073741819), false, &[], prefix), ExitOutcome::Abnormal { .. }));
        assert!(ExitOutcome::Normal.message().is_none());
    }
}
