//! Живой прогон разбивки папки (0.2.6): печатает категории, топ-5 и мёртвые.
//! Запуск: cargo run --release --example breakdown_live -- <путь> [stale_days]

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = PathBuf::from(
        args.get(1)
            .cloned()
            .unwrap_or_else(|| dirs::home_dir().map(|h| h.join("Documents")).unwrap_or_default().to_string_lossy().into_owned()),
    );
    let days: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(90);

    let t0 = std::time::Instant::now();
    let bd = match file_manager_lib::extras::kind_breakdown(&root, days) {
        Ok(bd) => bd,
        Err(e) => {
            eprintln!("ошибка: {e}");
            std::process::exit(1);
        }
    };
    let elapsed = t0.elapsed();

    println!("Папка: {}", bd.root);
    println!("Всего: {} файлов, {} байт, incomplete={}", bd.total_files, bd.total_bytes, bd.incomplete);
    println!("Мёртвые ({days}+ дней): {} шт., {} байт", bd.stale_files, bd.stale_bytes);
    println!("\nКатегории:");
    for r in &bd.rows {
        let pct = if bd.total_bytes > 0 {
            (r.bytes as f64 / bd.total_bytes as f64 * 100.0).round() as u32
        } else {
            0
        };
        println!("  {:?}: {} байт, {} файлов, {}%", r.kind, r.bytes, r.files, pct);
    }
    println!("\nТоп-{} самых крупных:", file_manager_lib::extras::BIG_FILES_LIMIT);
    for b in &bd.big {
        println!("  {} байт{} — {}", b.bytes, if b.is_old { " (старый)" } else { "" }, b.path);
    }
    println!("\nЗаняло {:.1} мс", elapsed.as_secs_f64() * 1000.0);
}