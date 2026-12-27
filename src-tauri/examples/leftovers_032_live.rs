//! Живая проверка модели 0.3.2: реальные хвосты программы с новыми полями.
//!
//! Запуск: `cargo run --release --example leftovers_032_live`

use file_manager_lib::apps;

fn main() {
    // Программа с богатым следом на этой машине.
    let target = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "com.apple.Safari".to_string());
    let name = std::env::args().nth(2).unwrap_or_default();

    let t0 = std::time::Instant::now();
    let found = apps::find_leftovers_named_with_installed_apps(&target, &name);
    let elapsed = t0.elapsed();

    println!("хвостов: {} за {:?}", found.len(), elapsed);
    println!(
        "{:<46} {:>10} {:>6} {:<9} {:<10} {:<10} {:<20}",
        "путь", "размер", "дни", "владелец", "удаляемо", "риск", "вернётся"
    );
    for l in &found {
        println!(
            "{:<46} {:>10} {:>6} {:<9} {:<10} {:<10} {:<20}",
            l.path.chars().rev().take(46).collect::<Vec<_>>().into_iter().rev().collect::<String>(),
            if l.size_unknown {
                "?".to_string()
            } else {
                l.bytes.to_string()
            },
            l.idle_days
                .map(|d| d.to_string())
                .unwrap_or_else(|| "?".to_string()),
            format!("{:?}", l.ownership),
            format!("{:?}", l.removability),
            format!("{:?}", l.risk),
            format!("{:?}", l.will_return),
        );
    }

    // Сколько хвостов реально удаляемо, а сколько защищено системой.
    let protected = found.iter().filter(|l| l.removability == apps::Removability::Protected).count();
    let privilege = found.iter().filter(|l| l.removability == apps::Removability::NeedsPrivilege).count();
    let normal = found.iter().filter(|l| l.removability == apps::Removability::Normal).count();
    let other = found.iter().filter(|l| l.ownership == apps::Ownership::OtherApp).count();
    println!("\nудаляемо сразу: {normal}, нужен пароль: {privilege}, защищено: {protected}");
    println!("чужих живых приложений: {other}");
}
