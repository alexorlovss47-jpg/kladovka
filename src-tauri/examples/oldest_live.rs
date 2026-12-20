//! Живой прогон «самых старых больших» (0.2.9): те же параметры, что у
//! команды oldest_files по умолчанию. Запуск: cargo run --release --example oldest_live -- <путь>

use std::path::PathBuf;
use std::time::Instant;

use file_manager_lib::search::{now_unix, oldest_large_files};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = PathBuf::from(args.get(1).map(String::as_str).unwrap_or("~").replacen('~', &std::env::var("HOME").unwrap_or_default(), 1));
    let cutoff = now_unix() - 365 * 86_400;
    let t0 = Instant::now();
    let out = oldest_large_files(&root, 20, 10 * 1024 * 1024, cutoff, false);
    let ms = t0.elapsed().as_millis();
    println!("{}: {} файлов старше года и крупнее 10 МиБ за {} мс", root.display(), out.len(), ms);
    for e in out.iter().take(10) {
        let mbi = e.size.unwrap_or(0) as f64 / 1_048_576.0;
        let age_days = (now_unix() - e.modified.unwrap_or(0)) / 86_400;
        println!("  {:>8.1} МБ · {} дн. · {}", mbi, age_days, e.path);
    }
}
