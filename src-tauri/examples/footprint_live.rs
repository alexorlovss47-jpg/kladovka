//! Живой прогон 0.2.5 на настоящей машине: след программы.
//!
//! Проверяет на реальном ~/Library и реальном бандле, что:
//! - `app_footprint` считает размер бандла и находит хвосты;
//! - кэш `app-sizes.json` пишется и читается обратно;
//! - `list_apps` отдаёт размеры из кэша (а не None у всех).
//!
//! Запуск: cargo run --example footprint_live -- "/Applications/Safari.app"

use std::path::Path;
use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "/Applications/Safari.app".into());
    let p = Path::new(&path);
    if !p.exists() {
        eprintln!("нет такого бандла: {path}");
        std::process::exit(2);
    }
    // bundle_id и имя — из Info.plist, как это делает list_apps.
    let plist_path = p.join("Contents/Info.plist");
    let mut bid = None;
    let mut name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    if let Ok(v) = plist::Value::from_file(&plist_path) {
        if let Some(d) = v.into_dictionary() {
            if let Some(plist::Value::String(s)) = d.get("CFBundleIdentifier") {
                bid = Some(s.clone());
            }
            for key in ["CFBundleDisplayName", "CFBundleName"] {
                if let Some(plist::Value::String(s)) = d.get(key) {
                    name = s.clone();
                    break;
                }
            }
        }
    }

    let t0 = Instant::now();
    let fp = file_manager_lib::apps::app_footprint(&path, bid.as_deref(), &name);
    let elapsed = t0.elapsed();

    println!("программа: {name} ({bid:?})");
    println!("бандл: {:?} байт ({:.1} МБ)", fp.size_bytes, fp.size_bytes.unwrap_or(0) as f64 / 1e6);
    println!("хвосты: {} шт., {} байт ({:.1} МБ)", fp.leftovers_count, fp.leftovers_bytes, fp.leftovers_bytes as f64 / 1e6);
    println!("protected: {}", fp.protected);
    println!("заняло: {:.0} мс", elapsed.as_secs_f64() * 1000.0);
    for l in fp.leftovers.iter().take(8) {
        println!("  - {:?} {:?} risk={:?} bytes={} {}", l.kind, l.source, l.risk, l.bytes,
            if l.size_unknown { "(размер неизвестен)" } else { "" });
    }

    // Кэш реально записан?
    let cache_dir = dirs::home_dir().unwrap().join("Library/Caches/com.kladovka.desktop");
    let sizes = file_manager_lib::apps::read_app_sizes_from(&cache_dir);
    match sizes.get(&path) {
        Some(e) => println!("кэш: запись есть, bytes={:?}, хвостов={}", e.bytes, e.leftovers_count),
        None => {
            eprintln!("ОШИБКА: записи кэша для {path} нет");
            std::process::exit(1);
        }
    }

    // list_apps видит размер из кэша?
    let apps = file_manager_lib::apps::list_apps();
    let listed = apps.iter().find(|a| a.path == path);
    match listed {
        Some(a) => println!("list_apps: size_bytes={:?}, хвостов={}, protected={}", a.size_bytes, a.leftovers_count, a.protected),
        None => {
            eprintln!("ОШИБКА: {path} не в списке list_apps");
            std::process::exit(1);
        }
    }
    let counted = apps.iter().filter(|a| a.size_bytes.is_some()).count();
    println!("list_apps: размер из кэша есть у {counted} из {}", apps.len());
}
