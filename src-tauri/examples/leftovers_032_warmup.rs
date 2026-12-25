//! Проверка фонового прогрева LaunchServices: как в приложении.
//!
//! Приложение при старте в отдельном потоке опрашивает реестр (~3 с).
//! Здесь тот же сценарий: прогрев, затем замер показа хвостов.
//!
//! Запуск: `cargo run --release --example leftovers_032_warmup`

use file_manager_lib::{apps, launchservices};
use std::time::Instant;

fn main() {
    // Шаг 1: прогрев в фоне (как в `run()` приложения).
    let t0 = Instant::now();
    let ids = launchservices::registered_bundle_ids();
    println!("прогрев: {} id за {:?}", ids.len(), t0.elapsed());

    // Шаг 2: показ хвостов — теперь из кэша.
    let t1 = Instant::now();
    let found = apps::find_leftovers_named_with_installed_apps("com.apple.Safari", "");
    println!("хвостов после прогрева: {} за {:?}", found.len(), t1.elapsed());
}
