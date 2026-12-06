fn main() {
    let dir = std::env::args().nth(1).expect("cần đường dẫn thư mục mods");
    let mut entries: Vec<_> = std::fs::read_dir(&dir).expect("không đọc được thư mục").flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    let (mut ok, mut bad) = (0, 0);
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".jar") {
            continue;
        }
        match luna_core::anticheat::inspect_jar(&e.path()) {
            Ok(Some(r)) => {
                bad += 1;
                println!("CHẶN  {name}: {r}");
            }
            Ok(None) => ok += 1,
            Err(err) => println!("LỖI   {name}: {err}"),
        }
    }
    println!("{ok} mod sạch, {bad} mod gian lận");
}
