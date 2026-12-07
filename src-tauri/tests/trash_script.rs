//! Тест: сгенерированный привилегированный скрипт должен быть ВАЛИДНЫМ для
//! osascript и корректно обрабатывать спецсимволы в именах.
//!
//! Пробел, который я сам отметил Клоду в брифе: скрипт с `do shell script`
//! и тремя слоями экранирования — самый хрупкий кусок кода, и у него не было
//! ни одного теста на «скрипт вообще запускается».
//!
//! Тест НЕ требует прав администратора: в скрипте `with administrator
//! privileges` заменяется на обычный запуск, а пути подставляются в
//! фейковый HOME.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Каталог для тестовых файлов — внутри temp, чтобы не трогать реальный диск.
fn sandbox(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kladovka_trash_script_{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Сгенерировать скрипт для переноса и запустить его БЕЗ повышения прав.
///
/// `home` — подставляется вместо реального домашнего каталога, чтобы
/// проверка шла в песочнице.
fn run_script(paths: &[PathBuf], home: &Path) -> (String, String, bool) {
    let script = file_manager_lib::apps::privileged_trash_script(paths);
    // Заменяем реальную корзину на тестовую и снимаем повышение прав.
    let real_trash = dirs::home_dir().unwrap().join(".Trash");
    let plain = script
        .replace(
            &real_trash.to_string_lossy().to_string(),
            &home.join(".Trash").to_string_lossy().to_string(),
        )
        .replace(" with administrator privileges", "");
    let out = Command::new("osascript")
        .arg("-e")
        .arg(&plain)
        .output()
        .expect("osascript запустился");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.success(),
    )
}

/// Подготовить исходный каталог с содержимым.
fn make_source(parent: &Path, name: &str) -> PathBuf {
    let src = parent.join(name);
    fs::create_dir_all(src.join("Data")).unwrap();
    fs::write(src.join("Data/file.bin"), b"payload").unwrap();
    src
}

#[test]
fn скрипт_переносит_каталог_целиком_в_корзину() {
    let sb = sandbox("basic");
    let home = sb.join("home");
    fs::create_dir_all(home.join(".Trash")).unwrap();
    let src = make_source(&sb, "com.example.app");

    let (_stdout, stderr, ok) = run_script(&[src.clone()], &home);
    assert!(ok, "osascript упал: {stderr}");
    assert!(!src.exists(), "источник должен исчезнуть");
    assert!(
        home.join(".Trash/com.example.app").exists(),
        "каталог должен оказаться в корзине, содержимое: {:?}",
        fs::read_dir(home.join(".Trash")).unwrap().map(|e| e.unwrap().file_name()).collect::<Vec<_>>()
    );
}

#[test]
fn скрипт_не_ломается_на_спецсимволах_в_имени() {
    // Кавычки, пробел, доллар, обратная кавычка, точка с запятой, амперсанд.
    // Имя НЕ должно выполнить ничего постороннего и НЕ должно рвать скрипт.
    let sb = sandbox("special");
    let home = sb.join("home");
    fs::create_dir_all(home.join(".Trash")).unwrap();
    let name = "com.example.app $HOME `id` \"q\" 'sq' ; & | >";
    let src = make_source(&sb, name);

    let (stdout, stderr, ok) = run_script(&[src.clone()], &home);
    assert!(ok, "osascript упал на спецсимволах: {stderr}");
    assert!(!src.exists(), "источник должен исчезнуть");
    // Перенос должен состояться в корзину (путь может быть с любым именем).
    let moved: Vec<_> = fs::read_dir(home.join(".Trash"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(moved.len(), 1, "в корзине должен быть один элемент: {moved:?}");
    assert!(
        moved[0].contains("com.example.app"),
        "перенесён не тот элемент: {moved:?}"
    );
    // Никаких побочных файлов не должно появиться.
    assert!(!sb.join("id").exists(), "не должно выполняться `id`");
}

#[test]
fn скрипт_подбирает_уникальное_имя_при_коллизии() {
    // В корзине уже лежит каталог с тем же именем — `mv` без уникализации
    // падает с «Directory not empty», и хвост остаётся на диске.
    let sb = sandbox("collision");
    let home = sb.join("home");
    fs::create_dir_all(home.join(".Trash")).unwrap();
    let stale = home.join(".Trash/se.oblador.Hush");
    fs::create_dir_all(&stale).unwrap();
    fs::write(stale.join("old"), b"old").unwrap();

    let src = make_source(&sb, "se.oblador.Hush");
    let (stdout, stderr, ok) = run_script(&[src.clone()], &home);
    assert!(ok, "osascript упал: {stderr}");
    assert!(!src.exists(), "источник должен исчезнуть");
    assert!(stdout.contains("se.oblador.Hush"), "в выводе нет пути: {stdout}");
    // Старый остался нетронутым, новый уехал рядом.
    assert!(stale.exists(), "старый элемент корзины не должен пострадать");
    let moved: Vec<_> = fs::read_dir(home.join(".Trash"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(moved.len(), 2, "в корзине должно быть два элемента: {moved:?}");
}

#[test]
fn скрипт_сообщает_об_отказе_через_failed() {
    // Несуществующий путь: скрипт обязан напечатать FAILED, а не молча
    // преуспеть — иначе фронт покажет «удалено», а файл на месте.
    let sb = sandbox("missing");
    let home = sb.join("home");
    fs::create_dir_all(home.join(".Trash")).unwrap();
    let missing = sb.join("com.gone.app");

    let (stdout, _stderr, ok) = run_script(&[missing.clone()], &home);
    assert!(ok, "osascript должен завершиться успешно (сам скрипт не упал)");
    assert!(
        stdout.contains(&format!("FAILED {}", missing.to_string_lossy())),
        "ожидался FAILED в выводе, получено: {stdout:?}"
    );
}
