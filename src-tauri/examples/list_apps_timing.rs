//! Замер `list_apps` (гейт 0.2.5): размеры не считаются при старте,
//! поэтому список должен укладываться в секунду.
//!
//! Запуск: cargo run --release --example list_apps_timing

use std::time::Instant;

fn main() {
    let t0 = Instant::now();
    let apps = file_manager_lib::apps::list_apps();
    let first = t0.elapsed();

    let t1 = Instant::now();
    let apps2 = file_manager_lib::apps::list_apps();
    let second = t1.elapsed();

    println!("list_apps: {} программ", apps.len());
    println!("первый вызов (холодный): {:.0} мс", first.as_secs_f64() * 1000.0);
    println!("второй вызов: {:.0} мс", second.as_secs_f64() * 1000.0);
    println!("размеров из кэша: {} / {}", apps.iter().filter(|a| a.size_bytes.is_some()).count(), apps.len());
    println!("второй прогон совпал: {}", apps.len() == apps2.len());

    if first.as_secs_f64() >= 1.0 {
        eprintln!("ГЕЙТ ПРОВАЛЕН: list_apps дольше 1 с ({:.2} с)", first.as_secs_f64());
        std::process::exit(1);
    }
    println!("гейт (< 1 с): ПРОЙДЕН");
}
