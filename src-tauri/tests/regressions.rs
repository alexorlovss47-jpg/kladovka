//! Регрессии: сценарии, в которых раньше терялись данные.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

/// `tauri::test::mock_app()` не потокобезопасен: при параллельном запуске тестов
/// (~4 потока) около 10% прогонов падают на ровном месте. Сериализуем доступ.
static TAURI_LOCK: Mutex<()> = Mutex::new(());

use file_manager_lib::extras::{create_archive, extract_archive};
use file_manager_lib::search::find_duplicates;
use file_manager_lib::{ops, ConflictPolicy, OpStatus, OpsState, Signal};

fn sandbox(tag: &str) -> PathBuf {
    // PID недостаточно: два тест-бинаря, запущенные параллельно (например shrink-anything
    // прогоняет проверку несколько раз), делят один PID-набор и затирают файлы друг друга.
    // Уникальный счётчик в рамках процесса + наносекунды делают папку неповторимой.
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "kladovka-reg-{tag}-{}-{seq}-{nanos}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(kind: &str, src: &[PathBuf], dst: &PathBuf, policy: ConflictPolicy) -> OpStatus {
    let _guard = TAURI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let app = tauri::test::mock_app();
    let st = OpsState::new();
    let sources = src.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    let id = ops::enqueue(&st, kind, sources, dst.to_string_lossy().into_owned(), policy);
    let job = ops::try_start(&st).unwrap();
    ops::execute(app.handle(), &st, job);
    ops::get_info(&st, id).unwrap().status
}

#[test]
fn move_removes_source() {
    let d = sandbox("move");
    fs::create_dir_all(d.join("b")).unwrap();
    fs::write(d.join("f"), b"x").unwrap();
    assert_eq!(run("move", &[d.join("f")], &d.join("b"), ConflictPolicy::Rename), OpStatus::Finished);
    assert!(!d.join("f").exists() && d.join("b/f").exists());
}

#[test]
fn move_into_same_folder_keeps_file() {
    let d = sandbox("same");
    fs::write(d.join("f"), b"x").unwrap();
    run("move", &[d.join("f")], &d, ConflictPolicy::Overwrite);
    assert_eq!(fs::read(d.join("f")).unwrap(), b"x");
}

#[test]
fn failed_overwrite_does_not_delete_replaced_file() {
    let d = sandbox("rollback");
    fs::create_dir_all(d.join("b")).unwrap();
    fs::write(d.join("f"), b"new").unwrap();
    fs::write(d.join("b/f"), b"old").unwrap();
    let missing = d.join("missing");
    let status = run("copy", &[d.join("f"), missing], &d.join("b"), ConflictPolicy::Overwrite);
    assert_eq!(status, OpStatus::Failed);
    assert!(d.join("b/f").exists());
}

#[test]
fn overwrite_folder_merges() {
    let d = sandbox("merge");
    fs::create_dir_all(d.join("a/dir")).unwrap();
    fs::create_dir_all(d.join("b/dir")).unwrap();
    fs::write(d.join("a/dir/new"), b"n").unwrap();
    fs::write(d.join("b/dir/keep"), b"k").unwrap();
    assert_eq!(run("copy", &[d.join("a/dir")], &d.join("b"), ConflictPolicy::Overwrite), OpStatus::Finished);
    assert!(d.join("b/dir/new").exists() && d.join("b/dir/keep").exists());
}

#[test]
fn paused_queued_operation_does_not_start() {
    let st = OpsState::new();
    let a = ops::enqueue(&st, "copy", vec!["/a".into()], "/d".into(), ConflictPolicy::Rename);
    ops::signal(&st, a, Signal::Pause);
    assert!(ops::try_start(&st).is_none());
    ops::signal(&st, a, Signal::Run);
    assert_eq!(ops::try_start(&st).unwrap().id, a);
    assert_eq!(ops::get_info(&st, a).unwrap().status, OpStatus::Running);
}

#[test]
fn difference_in_the_middle_is_not_a_duplicate() {
    let d = sandbox("dup");
    let mut data = vec![1u8; 300 * 1024];
    fs::write(d.join("a"), &data).unwrap();
    data[150 * 1024] = 2;
    fs::write(d.join("b"), &data).unwrap();
    assert!(find_duplicates(&d, 10).is_empty());
}

#[test]
fn extract_does_not_overwrite() {
    let d = sandbox("extract");
    fs::write(d.join("n"), b"zip").unwrap();
    create_archive(&[d.join("n")], &d.join("a.zip"), None).unwrap();
    fs::write(d.join("n"), b"mine").unwrap();
    assert!(extract_archive(&d.join("a.zip"), &d).is_err());
    assert_eq!(fs::read(d.join("n")).unwrap(), b"mine");
}

#[test]
fn extract_does_not_follow_symlink_outside() {
    let d = sandbox("link");
    fs::create_dir_all(d.join("src/sub")).unwrap();
    fs::create_dir_all(d.join("out")).unwrap();
    fs::create_dir_all(d.join("outside")).unwrap();
    fs::write(d.join("src/sub/f"), b"x").unwrap();
    create_archive(&[d.join("src/sub")], &d.join("a.zip"), None).unwrap();
    std::os::unix::fs::symlink(d.join("outside"), d.join("out/sub")).unwrap();
    assert!(extract_archive(&d.join("a.zip"), &d.join("out")).is_err());
    assert!(!d.join("outside/f").exists());
}

#[test]
fn archive_does_not_overwrite_existing_file() {
    let d = sandbox("arch");
    fs::write(d.join("a.zip"), b"important").unwrap();
    assert!(create_archive(&[d.join("a.zip")], &d.join("a.zip"), None).is_err());
    assert_eq!(fs::read(d.join("a.zip")).unwrap(), b"important");
}
