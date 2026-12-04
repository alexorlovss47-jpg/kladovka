//! Тесты на реальных смонтированных томах (hdiutil): внешний диск,
//! нехватка места, отключение диска во время операции.
//!
//! Образы создаются и монтируются сами — тестам не нужен физический диск.
//! Если hdiutil недоступен (не-macOS), тесты пропускаются.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use file_manager_lib::{ops, ConflictPolicy, OpsState};

struct Sandbox(PathBuf);

impl Sandbox {
    fn new(tag: &str) -> Self {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "kladovka-vol-{}-{}-{}",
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

/// Смонтированный образ: держим путь, при выходе отмонтируем и удаляем.
struct Volume {
    dmg: PathBuf,
    mount: PathBuf,
}

impl Volume {
    fn create(tag: &str, size_mb: u32) -> Option<Volume> {
        let sb = Sandbox::new(&format!("vol-{tag}"));
        let dmg = sb.join("disk.dmg");
        let mount = sb.join("mnt");
        fs::create_dir_all(&mount).unwrap();
        // Sandbox удалится при drop — забираем пути, чтобы не удалил монтированное.
        let (dmg, mount) = (dmg, mount);
        std::mem::forget(sb);

        let ok = Command::new("hdiutil")
            .args(["create", "-quiet", "-size", &format!("{size_mb}m"), "-fs", "APFS"])
            .arg(&dmg)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            return None;
        }
        let ok = Command::new("hdiutil")
            .args(["attach", "-quiet", "-nobrowse", "-mountpoint"])
            .arg(&mount)
            .arg(&dmg)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            let _ = fs::remove_file(&dmg);
            return None;
        }
        Some(Volume { dmg, mount })
    }

    fn path(&self) -> &Path {
        &self.mount
    }

    /// Отмонтировать (после этого Volume нельзя использовать, только drop).
    fn detach(&self) {
        let _ = Command::new("hdiutil")
            .args(["detach", "-force"])
            .arg(&self.mount)
            .status();
    }
}

impl Drop for Volume {
    fn drop(&mut self) {
        self.detach();
        let _ = fs::remove_file(&self.dmg);
        let _ = fs::remove_dir_all(self.mount.parent().unwrap());
        let _ = fs::remove_dir_all(&self.mount);
    }
}

fn hdiutil_available() -> bool {
    // `hdiutil version` выходит с ненулевым кодом, хотя утилита рабочая —
    // для проверки доступности нужен `hdiutil info`.
    Command::new("hdiutil")
        .arg("info")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Записать файл чанками (вектор на гигабайты в память не годится).
fn make_file(path: &Path, size: u64, byte: u8) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut f = fs::File::create(path).unwrap();
    let chunk = vec![byte; 1024 * 1024];
    let mut left = size;
    while left > 0 {
        let n = left.min(chunk.len() as u64) as usize;
        f.write_all(&chunk[..n]).unwrap();
        left -= n as u64;
    }
}

use std::io::Write;

fn count_files(root: &Path) -> usize {
    let mut n = 0;
    for e in fs::read_dir(root).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            n += count_files(&p);
        } else {
            n += 1;
        }
    }
    n
}

fn wait_until<F: FnMut() -> bool>(mut f: F, timeout: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

/// Прогон копирования в отдельном потоке (mock_app держит вызывающий тест).
fn spawn_copy<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    st: &Arc<OpsState>,
    src: &Path,
    dst: &Path,
) -> (u64, std::thread::JoinHandle<()>) {
    let id = ops::enqueue(
        st,
        "copy",
        vec![src.to_string_lossy().to_string()],
        dst.to_string_lossy().to_string(),
        ConflictPolicy::Rename,
    );
    let job = ops::try_start(st).expect("слот должен быть свободен");
    let st2 = st.clone();
    let handle = app.clone();
    let t = std::thread::spawn(move || {
        ops::execute(&handle, &st2, job);
    });
    (id, t)
}

// --------------------------------------------------- внешний диск: туда и обратно

#[test]
fn copy_to_external_volume_and_back() {
    if !hdiutil_available() {
        eprintln!("hdiutil недоступен — пропуск");
        return;
    }
    let app = tauri::test::mock_app();
    let vol = match Volume::create("ext", 100) {
        Some(v) => v,
        None => {
            eprintln!("не удалось создать образ — пропуск");
            return;
        }
    };
    let sb = Sandbox::new("ext");
    let src = sb.join("payload");
    fs::create_dir_all(&src).unwrap();
    for i in 0..20 {
        fs::write(src.join(format!("f{i:03}.bin")), vec![i as u8; 32 * 1024]).unwrap();
    }

    // Туда: локальный каталог → том.
    let st = Arc::new(OpsState::new());
    let (id, t) = spawn_copy(app.handle(), &st, &src, vol.path());
    t.join().unwrap();
    let info = ops::get_info(&st, id).unwrap();
    assert_eq!(
        info.status,
        ops::OpStatus::Finished,
        "копия на том: {:?}",
        info.error
    );
    assert_eq!(count_files(&vol.path().join("payload")), 20, "на томе не все файлы");
    // Содержимое не искажено.
    let probe = fs::read(vol.path().join("payload").join("f007.bin")).unwrap();
    assert_eq!(probe.len(), 32 * 1024);
    assert!(probe.iter().all(|&b| b == 7), "содержимое файла исказилось");

    // Обратно: том → локальный каталог (вторая панель).
    let back = sb.join("back");
    fs::create_dir_all(&back).unwrap();
    let st2 = Arc::new(OpsState::new());
    let (id2, t2) = spawn_copy(app.handle(), &st2, &vol.path().join("payload"), &back);
    t2.join().unwrap();
    let info2 = ops::get_info(&st2, id2).unwrap();
    assert_eq!(
        info2.status,
        ops::OpStatus::Finished,
        "копия с тома: {:?}",
        info2.error
    );
    assert_eq!(count_files(&back.join("payload")), 20, "обратно не все файлы");
    let probe2 = fs::read(back.join("payload").join("f019.bin")).unwrap();
    assert!(probe2.iter().all(|&b| b == 19), "обратная копия повреждена");
}

// ------------------------------------------- нехватка места: ошибка, не зависание

#[test]
fn out_of_space_fails_operation_and_keeps_source() {
    if !hdiutil_available() {
        eprintln!("hdiutil недоступен — пропуск");
        return;
    }
    let app = tauri::test::mock_app();
    // Том на 10 MiB, копируем 64 MiB — гарантированный ENOSPC.
    let vol = match Volume::create("nospace", 10) {
        Some(v) => v,
        None => {
            eprintln!("не удалось создать образ — пропуск");
            return;
        }
    };
    let sb = Sandbox::new("nospace");
    let src = sb.join("big.bin");
    make_file(&src, 64 << 20, 0x5A);

    let st = Arc::new(OpsState::new());
    let (id, t) = spawn_copy(app.handle(), &st, &src, vol.path());
    t.join().unwrap();

    let info = ops::get_info(&st, id).unwrap();
    assert_eq!(
        info.status,
        ops::OpStatus::Failed,
        "ожидалась ошибка нехватки места, статус: {:?}",
        info.status
    );
    assert!(info.error.is_some(), "текст ошибки должен быть записан");

    // Источник цел и полон.
    assert_eq!(fs::metadata(&src).unwrap().len(), 64 << 20, "источник повреждён");
    // Слот освобождён: следующая операция стартует.
    let dst2 = sb.join("dst2");
    fs::create_dir_all(&dst2).unwrap();
    let small = sb.join("small.bin");
    fs::write(&small, b"ok").unwrap();
    let id2 = ops::enqueue(
        &st,
        "copy",
        vec![small.to_string_lossy().to_string()],
        dst2.to_string_lossy().to_string(),
        ConflictPolicy::Rename,
    );
    let job = ops::try_start(&st).expect("слот не освободился после ENOSPC");
    ops::execute(app.handle(), &st, job);
    assert_eq!(
        ops::get_info(&st, id2).unwrap().status,
        ops::OpStatus::Finished,
        "операция после ENOSPC не прошла"
    );
}

// ------------------------------------- отключение диска во время операции

#[test]
fn detach_during_copy_fails_cleanly_without_hanging() {
    if !hdiutil_available() {
        eprintln!("hdiutil недоступен — пропуск");
        return;
    }
    let app = tauri::test::mock_app();
    // Том больше источника: падение будет из-за отключения, а не ENOSPC.
    let vol = match Volume::create("detach", 400) {
        Some(v) => v,
        None => {
            eprintln!("не удалось создать образ — пропуск");
            return;
        }
    };
    let sb = Sandbox::new("detach");
    let src = sb.join("many");
    fs::create_dir_all(&src).unwrap();
    // 4000 мелких файлов: копирование занимает секунды даже на SSD,
    // окно для отключения достаточно широкое.
    for i in 0..4000 {
        fs::write(src.join(format!("f{i:04}.bin")), vec![i as u8; 4096]).unwrap();
    }

    let st = Arc::new(OpsState::new());
    let (id, t) = spawn_copy(app.handle(), &st, &src, vol.path());

    // Ждём, пока операция реально начнёт писать, и отмонтировываем том.
    let progressing = wait_until(
        || ops::get_info(&st, id).is_some_and(|i| i.done > 0),
        Duration::from_secs(30),
    );
    if !progressing {
        // Копирование закончилось раньше отключения — проверять нечего.
        t.join().unwrap();
        eprintln!("операция завершилась до отключения — пропуск");
        return;
    }
    vol.detach();

    // Операция обязана ЗАВЕРШИТЬСЯ (с ошибкой), а не зависнуть навсегда.
    let finished = wait_until(
        || {
            ops::get_info(&st, id).is_some_and(|i| {
                matches!(
                    i.status,
                    ops::OpStatus::Finished | ops::OpStatus::Failed | ops::OpStatus::Cancelled
                )
            })
        },
        Duration::from_secs(30),
    );
    assert!(finished, "операция зависла после отключения тома");
    t.join().unwrap();

    let info = ops::get_info(&st, id).unwrap();
    assert_eq!(
        info.status,
        ops::OpStatus::Failed,
        "ожидалась ошибка ввода-вывода, статус: {:?} ({:?})",
        info.status,
        info.error
    );
    // Источник не тронут.
    assert_eq!(count_files(&src), 4000, "источник повреждён");
    // Слот освобождён.
    let dst2 = sb.join("dst2");
    fs::create_dir_all(&dst2).unwrap();
    let small = sb.join("small.bin");
    fs::write(&small, b"ok").unwrap();
    let id2 = ops::enqueue(
        &st,
        "copy",
        vec![small.to_string_lossy().to_string()],
        dst2.to_string_lossy().to_string(),
        ConflictPolicy::Rename,
    );
    let job = ops::try_start(&st).expect("слот не освободился после отключения тома");
    ops::execute(app.handle(), &st, job);
    assert_eq!(
        ops::get_info(&st, id2).unwrap().status,
        ops::OpStatus::Finished,
        "операция после отключения тома не прошла"
    );
}
