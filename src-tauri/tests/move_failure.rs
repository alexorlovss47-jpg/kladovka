//! Move, когда один из источников не удаётся удалить (иммутабельный флаг
//! `uchg` на macOS). Копия обязана пройти полностью, а отчёт — явно сказать,
//! какой источник остался, не «съев» единственную копию данных.
//!
//! Использует `chflags` (только macOS). На остальных платформах пропускается.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use file_manager_lib::{ops, ConflictPolicy, OpsState};

struct Sandbox(PathBuf);
impl Sandbox {
    fn new(tag: &str) -> Self {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "kladovka-movefail-{}-{}-{}",
            tag,
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        Sandbox(p)
    }
    fn join(&self, s: &str) -> PathBuf {
        self.0.join(s)
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn is_macos() -> bool {
    std::env::consts::OS == "macos"
}

fn set_immutable(p: &Path) -> bool {
    Command::new("chflags")
        .arg("uchg")
        .arg(p)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn clear_immutable(p: &Path) {
    let _ = Command::new("chflags").arg("nouchg").arg(p).status();
}

fn spawn_move<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    st: &Arc<OpsState>,
    src: &Path,
    dst: &Path,
) -> (u64, std::thread::JoinHandle<()>) {
    let id = ops::enqueue(
        st,
        "move",
        vec![src.to_string_lossy().to_string()],
        dst.to_string_lossy().to_string(),
        ConflictPolicy::Rename,
    );
    let job = ops::try_start(st).expect("слот свободен");
    let st2 = st.clone();
    let handle = app.clone();
    let t = std::thread::spawn(move || {
        ops::execute(&handle, &st2, job);
    });
    (id, t)
}

#[test]
fn move_with_undeletable_source_keeps_copy_and_reports_clearly() {
    if !is_macos() {
        eprintln!("не macOS — пропуск");
        return;
    }
    let app = tauri::test::mock_app();
    let sb = Sandbox::new("movefail");
    let src = sb.join("src");
    let dst = sb.join("dst");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(&dst).unwrap();
    fs::write(src.join("ok.txt"), b"payload").unwrap();
    fs::write(src.join("locked.txt"), b"locked").unwrap();

    // Блокируем один файл от удаления.
    let locked = src.join("locked.txt");
    assert!(set_immutable(&locked), "не удалось поставить uchg");

    let st = Arc::new(OpsState::new());
    let (id, t) = spawn_move(app.handle(), &st, &src, &dst);
    t.join().unwrap();
    let info = ops::get_info(&st, id).unwrap();

    // Копия прошла целиком — оба файла в назначении.
    assert!(dst.join("src").join("ok.txt").exists(), "ok.txt не скопирован");
    assert!(dst.join("src").join("locked.txt").exists(), "locked.txt не скопирован");
    assert_eq!(
        fs::read(dst.join("src").join("locked.txt")).unwrap(),
        b"locked",
        "данные повреждены"
    );

    // Удаляемый источник убран, заблокированный — остался.
    assert!(!src.join("ok.txt").exists(), "ok.txt не удалён из источника");
    assert!(locked.exists(), "заблокированный источник обязан остаться");

    // Статус Failed с явным сообщением, что данные не потеряны.
    assert_eq!(info.status, ops::OpStatus::Failed, "статус: {:?}", info.status);
    let err = info.error.as_deref().unwrap_or("");
    assert!(
        err.contains("скопированы") && err.contains("источник"),
        "ошибка не объясняет ситуацию: {err:?}"
    );

    // Слот освобождён.
    clear_immutable(&locked);
    let _ = fs::remove_dir_all(&src);
}