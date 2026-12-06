//! Dựng lệnh chạy Java từ version JSON và khởi động game.

use std::{collections::HashMap, process::Stdio};

use crate::{
    Error, LAUNCHER_NAME, LAUNCHER_VERSION, Result,
    auth::LaunchAuth,
    install::Prepared,
    mojang::{ArgValue, Argument},
    paths::Paths,
    rules::{self, Features},
};

#[derive(Debug, Clone, Default)]
pub struct LaunchOptions {
    pub memory_mb: u32,
    pub extra_jvm_args: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// `host[:port]` để vào thẳng server khi game mở.
    pub join_server: Option<String>,
}

pub fn classpath_separator() -> &'static str {
    if cfg!(windows) { ";" } else { ":" }
}

fn expand(arg: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = arg.to_owned();
    for (k, v) in vars {
        let key = format!("${{{k}}}");
        if out.contains(&key) {
            out = out.replace(&key, v);
        }
    }
    out
}

fn collect(args: &[Argument], features: &Features, vars: &HashMap<&str, String>) -> Vec<String> {
    let mut out = Vec::new();
    for a in args {
        match a {
            Argument::Plain(s) => out.push(expand(s, vars)),
            Argument::Ruled { rules: r, value } => {
                if rules::allowed(r, features) {
                    out.extend(value.values().iter().map(|s| expand(s, vars)));
                }
            }
        }
    }
    out
}

fn supports_quick_play(p: &Prepared) -> bool {
    p.version.arguments.as_ref().is_some_and(|a| {
        a.game.iter().any(|g| match g {
            Argument::Ruled { value: ArgValue::Many(v), .. } => v.iter().any(|s| s == "--quickPlayMultiplayer"),
            Argument::Ruled { value: ArgValue::One(s), .. } | Argument::Plain(s) => s == "--quickPlayMultiplayer",
        })
    })
}

/// Tách tham số JVM người dùng nhập, có hỗ trợ dấu ngoặc kép.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in s.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Flags G1 bật sẵn mỗi lần chơi, ưu tiên khung hình đều (18/11/2026, thay bộ "trả RAM về hệ điều hành" cũ).
///
/// Bộ cũ ép heap co lại sau mỗi GC (`MaxHeapFreeRatio=30` + GC định kỳ 15 s) → heap liên tục co/giãn, GC chạy dày hơn,
/// đặc biệt lúc tải resource pack lớn của server (Wynncraft). Bộ mới theo hướng các client PvP: heap cố định (`-Xms` = `-Xmx`,
/// xem `build_args`), young gen rộng cho rác ngắn hạn của game, mixed GC gọn, tắt `System.gc()` của mod, tắt file
/// hsperfdata (gây khựng khi ổ đĩa bận), bỏ String Deduplication (ăn thêm luồng nền — máy 4 nhân thiệt nhất).
/// Mọi flag đều có từ Java 8 tới 25 (không flag nào bị gỡ) nên bản game cũ chạy Java 8 vẫn khởi động.
/// Người chơi tự chọn GC khác (`-XX:+Use…GC`) thì bỏ qua cả bộ, vì hai GC cùng lúc làm JVM không khởi động.
pub fn memory_flags(_java_major: u32, extra_jvm_args: &str, memory_mb: u32) -> Vec<String> {
    let user_gc = split_args(extra_jvm_args).iter().any(|a| a.starts_with("-XX:+Use") && a.ends_with("GC"));
    if user_gc {
        return Vec::new();
    }
    // Vùng G1: heap nhỏ dùng vùng nhỏ để young gen chia đủ mịn; heap lớn dùng vùng lớn để bớt vùng "humongous"
    // (mảng texture/atlas lớn khi nạp pack).
    let region = match memory_mb {
        0..=4096 => 8,
        4097..=12288 => 16,
        _ => 32,
    };
    let mut flags: Vec<String> = [
        "-XX:+UseG1GC",
        "-XX:+ParallelRefProcEnabled",
        "-XX:MaxGCPauseMillis=40",
        "-XX:+UnlockExperimentalVMOptions",
        "-XX:+DisableExplicitGC",
        "-XX:G1NewSizePercent=30",
        "-XX:G1MaxNewSizePercent=40",
        "-XX:G1ReservePercent=20",
        "-XX:G1MixedGCCountTarget=4",
        "-XX:InitiatingHeapOccupancyPercent=15",
        "-XX:G1MixedGCLiveThresholdPercent=90",
        "-XX:SurvivorRatio=32",
        "-XX:MaxTenuringThreshold=1",
        "-XX:+PerfDisableSharedMem",
        // Modpack trăm mod sinh rất nhiều mã JIT; bộ đệm mặc định 240 MB đầy thì JIT ngừng biên dịch → tụt FPS dần.
        "-XX:ReservedCodeCacheSize=400M",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    flags.push(format!("-XX:G1HeapRegionSize={region}M"));
    flags
}

/// `-Xms`: bằng `-Xmx` để heap không phải giãn dần (mỗi lần giãn là một lần GC + khựng), trừ khi cấp quá nhiều so với
/// mức game thật cần thì giữ sàn 4 GB, phần còn lại để JVM tự giãn.
fn initial_heap_mb(memory_mb: u32) -> u32 {
    let max = memory_mb.max(512);
    max.min(4096.max(max / 2))
}

/// Trả về danh sách tham số (không gồm đường dẫn Java).
pub fn build_args(paths: &Paths, p: &Prepared, auth: &LaunchAuth, opts: &LaunchOptions) -> Result<Vec<String>> {
    let main_class = p.version.main_class.clone().ok_or_else(|| Error::msg("Phiên bản không có mainClass"))?;
    let sep = classpath_separator();
    let classpath: Vec<String> = p.classpath.iter().map(|c| c.to_string_lossy().into_owned()).collect();

    let quick_play = supports_quick_play(p);
    let features = Features {
        custom_resolution: opts.width.is_some() && opts.height.is_some(),
        quick_play_multiplayer: quick_play && opts.join_server.is_some(),
    };

    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("auth_player_name", auth.name.clone());
    vars.insert("auth_uuid", auth.dashed_uuid());
    vars.insert("auth_access_token", auth.access_token.clone());
    vars.insert("auth_session", format!("token:{}:{}", auth.access_token, auth.uuid));
    vars.insert("auth_xuid", auth.xuid.clone());
    vars.insert("clientid", String::new());
    vars.insert("user_type", auth.user_type.to_owned());
    vars.insert("user_properties", "{}".to_owned());
    vars.insert("version_name", p.version.id.clone());
    vars.insert("version_type", p.version.kind.clone().unwrap_or_else(|| "release".into()));
    vars.insert("game_directory", p.game_dir.to_string_lossy().into_owned());
    vars.insert("assets_root", p.assets.root.to_string_lossy().into_owned());
    vars.insert("game_assets", p.assets.game_assets.to_string_lossy().into_owned());
    vars.insert("assets_index_name", p.assets.index_name.clone());
    vars.insert("natives_directory", p.natives_dir.to_string_lossy().into_owned());
    vars.insert("library_directory", paths.libraries_dir().to_string_lossy().into_owned());
    vars.insert("classpath_separator", sep.to_owned());
    vars.insert("classpath", classpath.join(sep));
    vars.insert("launcher_name", LAUNCHER_NAME.to_owned());
    vars.insert("launcher_version", LAUNCHER_VERSION.to_owned());
    vars.insert("resolution_width", opts.width.unwrap_or(854).to_string());
    vars.insert("resolution_height", opts.height.unwrap_or(480).to_string());
    if let Some(s) = &opts.join_server {
        vars.insert("quickPlayMultiplayer", s.clone());
    }

    let mut args = vec![
        format!("-Xmx{}M", opts.memory_mb.max(512)),
        format!("-Xms{}M", initial_heap_mb(opts.memory_mb)),
        // Chặn Log4Shell ở bản cũ ngay cả khi không có file log của Mojang.
        "-Dlog4j2.formatMsgNoLookups=true".to_owned(),
    ];
    if let Some(l) = &p.logging_arg {
        args.push(l.clone());
    }
    let java_major = p.version.java_version.as_ref().map_or(8, |j| j.major_version);
    args.extend(memory_flags(java_major, &opts.extra_jvm_args, opts.memory_mb));
    // Tham số người chơi đứng sau để ghi đè được flags mặc định.
    args.extend(split_args(&opts.extra_jvm_args));

    match p.version.arguments.as_ref().filter(|a| !a.jvm.is_empty()) {
        Some(a) => args.extend(collect(&a.jvm, &features, &vars)),
        None => {
            args.push(expand("-Djava.library.path=${natives_directory}", &vars));
            args.push("-cp".into());
            args.push(vars["classpath"].clone());
        }
    }
    args.push(main_class);

    if let Some(a) = p.version.arguments.as_ref().filter(|a| !a.game.is_empty()) {
        args.extend(collect(&a.game, &features, &vars));
    } else if let Some(legacy) = &p.version.minecraft_arguments {
        args.extend(legacy.split_whitespace().map(|s| expand(s, &vars)));
        if features.custom_resolution {
            args.extend([
                "--width".into(),
                vars["resolution_width"].clone(),
                "--height".into(),
                vars["resolution_height"].clone(),
            ]);
        }
    }
    // Bản cũ (trước 1.20) chưa có Quick Play: dùng --server/--port.
    if let (Some(s), false) = (&opts.join_server, quick_play) {
        let (host, port) = crate::servers::split_address(s);
        args.extend(["--server".into(), host, "--port".into(), port.to_string()]);
    }
    Ok(args)
}

/// Che token khỏi dòng log trước khi đưa lên giao diện.
pub fn redact(line: &str, auth: &LaunchAuth) -> String {
    if auth.access_token.len() > 8 && line.contains(&auth.access_token) {
        line.replace(&auth.access_token, "••••••")
    } else {
        line.to_owned()
    }
}

pub fn spawn(p: &Prepared, args: &[String]) -> Result<tokio::process::Child> {
    let mut cmd = tokio::process::Command::new(&p.java);
    cmd.args(args)
        .current_dir(&p.game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Biến này làm hỏng tham số JVM của launcher nếu người dùng lỡ đặt.
        .env_remove("JAVA_TOOL_OPTIONS")
        .env_remove("_JAVA_OPTIONS")
        .kill_on_drop(false);
    // Ưu tiên "trên mức thường": luồng vẽ của game ít bị trình duyệt/Discord/OneDrive giành CPU (máy 4 nhân thấy rõ nhất).
    // Không dùng HIGH — game treo thì cả máy ì theo.
    #[cfg(windows)]
    cmd.creation_flags(
        windows_sys::Win32::System::Threading::CREATE_NO_WINDOW
            | windows_sys::Win32::System::Threading::ABOVE_NORMAL_PRIORITY_CLASS,
    );
    cmd.spawn().map_err(|e| Error::msg(format!("Không khởi động được Java ({}): {e}", p.java.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_quoted_args() {
        assert_eq!(split_args(r#"-Da=1  "-Db=hai ba" -XX:+UseZGC"#), vec!["-Da=1", "-Db=hai ba", "-XX:+UseZGC"]);
    }

    #[test]
    fn flags_ram() {
        let f = memory_flags(21, "", 4096);
        assert!(f.contains(&"-XX:+UseG1GC".to_owned()) && f.contains(&"-XX:G1HeapRegionSize=8M".to_owned()));
        assert!(!f.iter().any(|a| a.contains("Periodic") || a.contains("HeapFreeRatio")));
        assert!(memory_flags(8, "", 8192).contains(&"-XX:G1HeapRegionSize=16M".to_owned()));
        assert!(memory_flags(21, "-XX:+UseZGC -XX:+ZGenerational", 4096).is_empty());
        assert!(!memory_flags(21, "-Xss2m", 4096).is_empty());
    }

    #[test]
    fn heap_ban_dau() {
        assert_eq!(initial_heap_mb(4096), 4096);
        assert_eq!(initial_heap_mb(2048), 2048);
        assert_eq!(initial_heap_mb(6144), 4096);
        assert_eq!(initial_heap_mb(16384), 8192);
        assert_eq!(initial_heap_mb(100), 512);
    }
}
