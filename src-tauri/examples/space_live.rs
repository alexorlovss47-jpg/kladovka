//! Живой прогон карты места (0.2.7): печатает дерево и время обхода.
//! Запуск: cargo run --release --example space_live -- <путь> [depth]

use std::path::PathBuf;
use std::time::Instant;

use file_manager_lib::extras::{space_report, SpaceNode};

fn print_node(n: &SpaceNode, indent: usize, max_bytes: u64) {
    if n.bytes < max_bytes {
        return;
    }
    let pad = "  ".repeat(indent);
    let mb = n.bytes as f64 / 1_048_576.0;
    println!(
        "{pad}{} {} {} ({}ф, {}д)",
        if n.is_dir { "📁" } else { "📄" },
        n.name,
        if mb >= 1.0 { format!("{mb:.1} МБ") } else { format!("{} Б", n.bytes) },
        n.files,
        n.dirs
    );
    for c in &n.children {
        print_node(c, indent + 1, max_bytes);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = PathBuf::from(
        args.get(1)
            .cloned()
            .unwrap_or_else(|| {
                dirs::home_dir()
                    .map(|h| h.to_string_lossy().into_owned())
                    .unwrap_or_default()
            }),
    );
    let depth: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(2);

    let t0 = Instant::now();
    let rep = match space_report(&root, depth, None) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("ошибка: {e}");
            std::process::exit(1);
        }
    };
    let elapsed = t0.elapsed();

    println!("Корень: {}", rep.root);
    println!(
        "Всего: {} файлов, {} каталогов, {} байт (incomplete={}, truncated={})",
        rep.total_files, rep.total_dirs, rep.total_bytes, rep.incomplete, rep.truncated
    );
    if rep.disk_total > 0 {
        println!(
            "Диск: всего {} ГБ, свободно {} ГБ",
            rep.disk_total / 1_073_741_824,
            rep.disk_free / 1_073_741_824
        );
    }
    println!("\nДерево (узлы >= 1 МБ):");
    // Порог 1 МБ, чтобы не печатать мелочь.
    print_node(&rep.tree, 0, 1_048_576);
    println!("\nЗаняло {:.1} мс", elapsed.as_secs_f64() * 1000.0);
}