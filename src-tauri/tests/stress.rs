//! Стресс-тесты очереди: большие файлы, десятки тысяч мелких, отмена по
//! процентам и параллельное исполнение (сценарий двух окон).
//!
//! Отличие от queue_e2e.rs: там операции выполняются последовательно в одном
//! потоке, здесь — реальная параллельная работа двух копий и отмена на
//! заданной доле прогресса.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use file_manager_lib::{ops, ConflictPolicy, OpsState};

struct Sandbox(PathBuf);

impl Sandbox {
    fn new(tag: &str) -> Self {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "kladovka-stress-{}-{}-{}",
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

/// Записать файл чанками — вектор на гигабайты в память не годится.
fn make_big_file(path: &Path, size: u64) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut f = fs::File::create(path).unwrap();
    let chunk = vec![0xA5u8; 4 * 1024 * 1024];
    let mut left = size;
    while left > 0 {
        let n = left.min(chunk.len() as u64) as usize;
        f.write_all(&chunk[..n]).unwrap();
        left -= n as u64;
    }
}

/// Сравнить два файла чанками: размер + содержимое байт в байт.
fn files_equal(a: &Path, b: &Path) -> bool {
    let (ma, mb) = (fs::metadata(a).unwrap(), fs::metadata(b).unwrap());
    if ma.len() != mb.len() {
        return false;
    }
    let (mut ra, mut rb) = (fs::File::open(a).unwrap(), fs::File::open(b).unwrap());
    let (mut ba, mut bb) = (vec![0u8; 1024 * 1024], vec![0u8; 1024 * 1024]);
    loop {
        let na = read_full(&mut ra, &mut ba);
        let nb = read_full(&mut rb, &mut bb);
        if na != nb {
            return false;
        }
        if na == 0 {
            return true;
        }
        if &ba[..na] != &bb[..nb] {
            return false;
        }
    }
}

fn read_full(r: &mut fs::File, buf: &mut [u8]) -> usize {
    let mut off = 0;
    while off < buf.len() {
        match r.read(&mut buf[off..]) {
            Ok(0) => break,
            Ok(n) => off += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => panic!("чтение: {e}"),
        }
    }
    off
}

/// Сколько файлов (не каталогов) в дереве.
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

/// Прогон операции в отдельном потоке: возвращает id и handle потока.
/// `app` держит вызывающий тест — mock_app не потокобезопасен, на тест один.
/// Generic по рантайму: mock_app даёт `AppHandle<MockRuntime>`, а execute
/// ждёт `AppHandle<R>` (см. скилл: дефолт `= tauri::Wry` не подходит для
/// MockRuntime, поэтому на тестах нужен общий параметр).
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

// ---------------------------------------------------------------- большой файл

#[test]
fn big_single_file_copies_bit_for_bit() {
    let app = tauri::test::mock_app();
    let sb = Sandbox::new("big");
    let src = sb.join("big.bin");
    let dst = sb.join("dst");
    fs::create_dir_all(&dst).unwrap();
    make_big_file(&src, 1 << 30); // 1 GiB одним файлом

    let st = Arc::new(OpsState::new());
    let (id, t) = spawn_copy(app.handle(), &st, &src, &dst);
    t.join().unwrap();

    let info = ops::get_info(&st, id).unwrap();
    assert_eq!(
        info.status,
        ops::OpStatus::Finished,
        "копия 1 GiB не завершилась: {:?}",
        info.error
    );
    assert_eq!(info.done, 1 << 30, "прогресс не дошёл до конца");
    assert!(files_equal(&src, &dst.join("big.bin")), "содержимое отличается");

    // Временных файлов не осталось.
    let parts: Vec<_> = fs::read_dir(&dst)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains(".part"))
        .collect();
    assert!(parts.is_empty(), "остались .part: {parts:?}");
}

// --------------------------------------------------- десятки тысяч мелких файлов

#[test]
fn twenty_thousand_small_files_copy_completely() {
    let app = tauri::test::mock_app();
    let sb = Sandbox::new("many");
    let src = sb.join("src");
    let dst = sb.join("dst");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(&dst).unwrap();

    const N: usize = 20_000;
    for i in 0..N {
        fs::write(src.join(format!("f{i:05}.txt")), format!("payload-{i}")).unwrap();
    }

    let st = Arc::new(OpsState::new());
    let (id, t) = spawn_copy(app.handle(), &st, &src, &dst);
    t.join().unwrap();

    let info = ops::get_info(&st, id).unwrap();
    assert_eq!(
        info.status,
        ops::OpStatus::Finished,
        "копия 20k файлов не завершилась: {:?}",
        info.error
    );
    assert_eq!(info.files_done, N as u64, "учтено не все файлы");
    assert_eq!(count_files(&dst.join("src")), N, "в назначении не все файлы");
    // Выборочная сверка содержимого: первый, последний, середина.
    for i in [0usize, N / 2, N - 1] {
        let got = fs::read_to_string(dst.join("src").join(format!("f{i:05}.txt"))).unwrap();
        assert_eq!(got, format!("payload-{i}"), "файл f{i} повреждён");
    }
}

// ------------------------------------------------------ отмена на 1 / 50 / 99 %

#[test]
fn cancel_at_1_50_99_percent_rolls_back() {
    let app = tauri::test::mock_app();
    let sb = Sandbox::new("cancel-pct");
    let src = sb.join("src");
    let dst = sb.join("dst");
    fs::create_dir_all(&dst).unwrap();
    // 512 MiB: на SSD копируется ~0.2–0.5 c — окно в 1% (≈5 MiB) хватает
    // для busy-wait без sleep.
    for i in 0..4 {
        make_big_file(&src.join(format!("part{i}.bin")), 128 << 20);
    }

    for pct in [1u64, 50, 99] {
        let st = Arc::new(OpsState::new());
        let (id, t) = spawn_copy(app.handle(), &st, &src, &dst);

        // Busy-wait до нужной доли: done растёт блоками 256 KiB, так что
        // точка достижения всегда видна. Между pct и Finished — (100-pct)%
        // времени, signal укладывается в микросекунды.
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let info = ops::get_info(&st, id).unwrap();
            assert_ne!(
                info.status,
                ops::OpStatus::Failed,
                "операция упала до отмены на {p}%: {:?}",
                info.error,
                p = pct
            );
            if info.status == ops::OpStatus::Finished {
                panic!("диск слишком быстрый: операция завершилась, не дойдя до отмены на {pct}%");
            }
            if info.total > 0 && info.done * 100 >= info.total * pct {
                break;
            }
            assert!(Instant::now() < deadline, "не дождались {pct}% прогресса");
        }
        assert!(
            ops::signal(&st, id, ops::Signal::Cancel),
            "отмена на {pct}% не принята (операция уже завершилась?)"
        );
        t.join().unwrap();

        let info = ops::get_info(&st, id).unwrap();
        assert_eq!(
            info.status,
            ops::OpStatus::Cancelled,
            "статус после отмены на {pct}%: {:?}",
            info.status
        );
        // Откат: в назначении не должно остаться частичных файлов.
        let left = fs::read_dir(&dst.join("src")).map(|d| d.count()).unwrap_or(0);
        assert_eq!(left, 0, "после отмены на {pct}% остались файлы: {left}");
        // Источник цел.
        assert_eq!(count_files(&src), 4, "источник повреждён после отмены на {pct}%");
        // Слот освобождён — новая задача стартует.
        assert!(
            ops::try_start(&st).is_none(),
            "слот не занят после отмены ( active != 0 )"
        );
    }
}

// --------------------------------------------- два параллельных окна (общая очередь)

#[test]
fn two_parallel_copies_from_separate_windows_do_not_interfere() {
    let app = tauri::test::mock_app();
    let sb = Sandbox::new("windows");
    let dst = sb.join("dst");
    fs::create_dir_all(&dst).unwrap();
    // Два «окна» копируют в один каталог: источники с разными именами.
    // Байт-маркер — последний символ имени: 'w' одинаков у "win1" и "win2".
    for w in ["win1", "win2"] {
        let s = sb.join(w);
        fs::create_dir_all(&s).unwrap();
        let marker = w.as_bytes()[3]; // '1' или '2'
        for i in 0..50 {
            fs::write(s.join(format!("file{i:03}.bin")), vec![marker; 64 * 1024]).unwrap();
        }
    }

    let st = Arc::new(OpsState::new());
    let (id1, t1) = spawn_copy(app.handle(), &st, &sb.join("win1"), &dst);
    let (id2, t2) = spawn_copy(app.handle(), &st, &sb.join("win2"), &dst);
    t1.join().unwrap();
    t2.join().unwrap();

    for (id, name) in [(id1, "win1"), (id2, "win2")] {
        let info = ops::get_info(&st, id).unwrap();
        assert_eq!(
            info.status,
            ops::OpStatus::Finished,
            "копия из окна {name}: {:?}",
            info.error
        );
        assert_eq!(info.files_done, 50, "окно {name}: не все файлы");
        assert_eq!(count_files(&dst.join(name)), 50, "окно {name}: назначение неполное");
    }
    // Содержимое не перепутано: байт-маркер — последний символ имени
    // ("win1"→'1', "win2"→'2'); первый символ у обоих 'w', им проверять нельзя.
    let a = fs::read(dst.join("win1").join("file000.bin")).unwrap();
    let b = fs::read(dst.join("win2").join("file000.bin")).unwrap();
    assert_eq!(a[0], b'1', "файлы win1 подменены");
    assert_eq!(b[0], b'2', "файлы win2 подменены");
}
