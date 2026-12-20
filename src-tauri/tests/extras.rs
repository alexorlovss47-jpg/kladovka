//! Тесты дополнительных возможностей (Этап 6).
//!
//! Архивы, Zip Slip, пакетное переименование, сравнение каталогов,
//! размер папок. Всё на настоящих файлах в песочнице.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use file_manager_lib::extras::{
    apply_rename_plan, archive_kind, child_sizes, compare_dirs, create_archive,
    extract_archive, folder_size, kind_breakdown, kind_breakdown_cached_in, plan_rename,
    safe_extract_path, sniff_archive, space_report, space_report_cached, BreakdownEntry, DiffKind,
    KindCat, SPACE_MAX_NODES,
};

fn sandbox(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "kladovka-extras-{}-{}-{}",
        tag,
        std::process::id(),
        SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(p: &Path, bytes: &[u8]) {
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let mut f = fs::File::create(p).unwrap();
    f.write_all(bytes).unwrap();
}

// ==================== ZIP ====================

#[test]
fn архив_создаётся_и_распаковывается() {
    let d = sandbox("zip");
    let src = d.join("src");
    write(&src.join("a.txt"), b"alpha");
    write(&src.join("sub/b.txt"), b"beta");

    let archive = d.join("out.zip");
    let r = create_archive(&[src.clone()], &archive, None).unwrap();
    assert_eq!(r.files, 2, "два файла внутри");
    assert!(fs::metadata(&archive).unwrap().len() > 0);

    let dest = d.join("out");
    let n = extract_archive(&archive, &dest).unwrap();
    assert_eq!(n, 2);
    assert_eq!(fs::read(dest.join("src/a.txt")).unwrap(), b"alpha");
    assert_eq!(fs::read(dest.join("src/sub/b.txt")).unwrap(), b"beta");

    fs::remove_dir_all(&d).ok();
}

#[test]
fn архив_из_одного_файла_без_обёртки() {
    let d = sandbox("zip1");
    let f = d.join("note.txt");
    write(&f, b"hello");
    let archive = d.join("one.zip");
    create_archive(&[f], &archive, None).unwrap();

    let dest = d.join("out");
    extract_archive(&archive, &dest).unwrap();
    assert_eq!(fs::read(dest.join("note.txt")).unwrap(), b"hello");
    assert!(!dest.join("note.txt/note.txt").exists());
    fs::remove_dir_all(&d).ok();
}

#[test]
fn пустой_список_источников_ошибка() {
    let d = sandbox("zipempty");
    let r = create_archive(&[], &d.join("x.zip"), None);
    assert!(r.is_err());
    assert!(r.unwrap_err().contains("Нет файлов"));
    fs::remove_dir_all(&d).ok();
}

#[test]
fn симлинк_не_добавляется_в_архив() {
    let d = sandbox("ziplink");
    let src = d.join("src");
    write(&src.join("real.txt"), b"real");
    #[cfg(unix)]
    std::os::unix::fs::symlink(d.join("outside.txt"), src.join("link.txt")).unwrap();
    write(&d.join("outside.txt"), b"outside");

    let archive = d.join("x.zip");
    let r = create_archive(&[src], &archive, None).unwrap();
    assert_eq!(r.files, 1, "только настоящий файл, не симлинк");

    let dest = d.join("out");
    extract_archive(&archive, &dest).unwrap();
    assert!(!dest.join("src/link.txt").exists());
    fs::remove_dir_all(&d).ok();
}

// ==================== Zip Slip — безопасность ====================

#[test]
fn zip_slip_отклоняет_обратный_путь() {
    let base = Path::new("/tmp/extract");
    assert_eq!(safe_extract_path(base, "../evil.txt"), None);
    assert_eq!(safe_extract_path(base, "a/../../evil.txt"), None);
    assert_eq!(safe_extract_path(base, "sub/../../../evil"), None);
}

#[test]
fn zip_slip_отклоняет_абсолютные_пути() {
    let base = Path::new("/tmp/extract");
    assert_eq!(safe_extract_path(base, "/etc/passwd"), None);
    assert_eq!(safe_extract_path(base, "\\windows\\evil"), None);
    assert_eq!(safe_extract_path(base, "C:\\evil"), None);
}

#[test]
fn zip_slip_пропускает_безопасные_пути() {
    let base = Path::new("/tmp/extract");
    assert_eq!(safe_extract_path(base, "a.txt"), Some(base.join("a.txt")));
    assert_eq!(
        safe_extract_path(base, "sub/./dir/file.txt"),
        Some(base.join("sub/dir/file.txt"))
    );
    assert_eq!(safe_extract_path(base, "dir/"), Some(base.join("dir")));
}

#[test]
fn zip_slip_отклоняет_пустую_запись() {
    assert_eq!(safe_extract_path(Path::new("/tmp/x"), ""), None);
    assert_eq!(safe_extract_path(Path::new("/tmp/x"), "/"), None);
}

#[test]
fn тип_архива_по_расширению() {
    assert_eq!(archive_kind(Path::new("a.zip")), Some("zip"));
    assert_eq!(archive_kind(Path::new("a.TAR")), Some("tar"));
    assert_eq!(archive_kind(Path::new("a.tgz")), Some("gzip"));
    assert_eq!(archive_kind(Path::new("a.7z")), Some("external"));
    assert_eq!(archive_kind(Path::new("a.txt")), None);
    assert_eq!(archive_kind(Path::new("noext")), None);
}

#[test]
fn magic_байты_архива_важнее_расширения() {
    let d = sandbox("magic");
    let src = d.join("in.txt");
    write(&src, b"payload");
    let fake = d.join("fake.pdf");
    create_archive(&[src], &fake, None).unwrap();
    assert_eq!(sniff_archive(&fake), Some("zip"), "расширение врёт, но magic верен");
    assert_eq!(sniff_archive(Path::new("/nonexistent/file.zip")), None);
    fs::remove_dir_all(&d).ok();
}

// ==================== пакетное переименование ====================

#[test]
fn план_переименования_с_номером() {
    let d = sandbox("rename");
    let a = d.join("IMG_001.jpg");
    let b = d.join("IMG_002.jpg");
    write(&a, b"a");
    write(&b, b"b");
    let plan = plan_rename(&[a, b], "Photo_{n}", 10, None, None);
    assert_eq!(plan.len(), 2);
    // Порядок стабильный (отсортирован), номера 10 и 11.
    assert_eq!(plan[0].to, d.join("Photo_10.jpg").to_string_lossy());
    assert_eq!(plan[1].to, d.join("Photo_11.jpg").to_string_lossy());
    assert!(plan.iter().all(|p| !p.conflict));
    fs::remove_dir_all(&d).ok();
}

#[test]
fn шаблон_со_старым_именем() {
    let d = sandbox("rename2");
    let f = d.join("report.txt");
    write(&f, b"x");
    let plan = plan_rename(&[f], "old_{name}", 1, None, None);
    assert_eq!(plan[0].to, d.join("old_report.txt").to_string_lossy());
    fs::remove_dir_all(&d).ok();
}

#[test]
fn фильтр_по_имени_и_расширению() {
    let d = sandbox("rename3");
    let a = d.join("IMG_1.png");
    let b = d.join("IMG_2.jpg");
    let c = d.join("DOC_3.png");
    for p in [&a, &b, &c] {
        write(p, b"x");
    }
    let plan = plan_rename(
        &[a, b, c],
        "p_{n}",
        1,
        Some("IMG_"),
        Some("png"),
    );
    assert_eq!(plan.len(), 1, "только IMG_1.png");
    assert_eq!(plan[0].to, d.join("p_1.png").to_string_lossy());
    fs::remove_dir_all(&d).ok();
}

#[test]
fn конфликт_имени_Помечается_но_не_Перезаписывает() {
    let d = sandbox("rename4");
    let a = d.join("a.txt");
    let b = d.join("b.txt");
    write(&a, b"a");
    write(&b, b"b");
    // Оба переименовываются в одно имя — второй конфликтует.
    let plan = plan_rename(&[a, b], "same", 1, None, None);
    assert_eq!(plan.len(), 2);
    let conflicts = plan.iter().filter(|p| p.conflict).count();
    assert_eq!(conflicts, 1, "один из двух не может занять то же имя");

    let done = apply_rename_plan(&plan).unwrap();
    assert_eq!(done, 1, "переименовался только один");
    // Ничего не потерялось.
    assert!(d.join("same.txt").exists());
    fs::remove_dir_all(&d).ok();
}

#[test]
fn применение_плана_не_трогает_существующий_файл() {
    let d = sandbox("rename5");
    let a = d.join("a.txt");
    write(&a, b"a");
    write(&d.join("taken.txt"), b"original");
    let plan = plan_rename(&[a.clone()], "taken", 1, None, None);
    // plan_rename considers the new name free because a.txt differs and
    // "taken.txt" itself is not in `paths`. apply must still protect it.
    let done = apply_rename_plan(&plan).unwrap();
    assert_eq!(done, 0);
    assert_eq!(fs::read(d.join("taken.txt")).unwrap(), b"original");
    assert!(a.exists());
    fs::remove_dir_all(&d).ok();
}

#[test]
fn пустой_план_не_падает() {
    assert_eq!(apply_rename_plan(&[]).unwrap(), 0);
}

// ==================== сравнение каталогов ====================

#[test]
fn сравнение_находит_различия() {
    let d = sandbox("diff");
    let l = d.join("left");
    let r = d.join("right");
    write(&l.join("same.txt"), b"same");
    write(&r.join("same.txt"), b"same");
    write(&l.join("onlyleft.txt"), b"l");
    write(&r.join("onlyright.txt"), b"r");
    write(&l.join("size.bin"), &[1u8; 100]);
    write(&r.join("size.bin"), &[1u8; 200]);
    write(&l.join("sub/nested.txt"), b"n");
    write(&r.join("sub/nested.txt"), b"n");

    let diff = compare_dirs(&l, &r).unwrap();
    assert_eq!(diff.same, 2, "same.txt и sub/nested.txt");
    assert_eq!(diff.only_left, 1);
    assert_eq!(diff.only_right, 1);
    assert_eq!(diff.different, 1);
    assert_eq!(diff.entries.len(), 3);

    let kinds: Vec<_> = diff.entries.iter().map(|e| &e.kind).collect();
    assert!(kinds.contains(&&DiffKind::OnlyLeft));
    assert!(kinds.contains(&&DiffKind::OnlyRight));
    assert!(kinds.contains(&&DiffKind::Different));
    fs::remove_dir_all(&d).ok();
}

#[test]
fn одинаковые_каталоги_дают_пустую_разницу() {
    let d = sandbox("diff2");
    let l = d.join("left");
    let r = d.join("right");
    for base in [&l, &r] {
        write(&base.join("a.txt"), b"a");
        write(&base.join("sub/b.txt"), b"b");
    }
    let diff = compare_dirs(&l, &r).unwrap();
    assert!(diff.entries.is_empty());
    assert_eq!(diff.same, 2);
    fs::remove_dir_all(&d).ok();
}

#[test]
fn сравнение_с_несуществующим_каталогом() {
    let d = sandbox("diff3");
    let l = d.join("real");
    write(&l.join("a.txt"), b"a");
    let diff = compare_dirs(&l, &d.join("missing")).unwrap();
    assert_eq!(diff.only_left, 1);
    assert_eq!(diff.only_right, 0);
    fs::remove_dir_all(&d).ok();
}

// ==================== размер папок ====================

#[test]
fn размер_папки_учитывает_вложенность() {
    let d = sandbox("size1");
    write(&d.join("a.bin"), &[1u8; 100]);
    write(&d.join("sub/b.bin"), &[1u8; 250]);
    write(&d.join("sub/deep/c.bin"), &[1u8; 50]);

    let s = folder_size(&d).unwrap();
    assert_eq!(s.files, 3);
    assert_eq!(s.dirs, 2);
    assert_eq!(s.bytes, 400);
    fs::remove_dir_all(&d).ok();
}

#[test]
fn размеры_детей_каталога() {
    let d = sandbox("size2");
    write(&d.join("small/x.bin"), &[1u8; 10]);
    write(&d.join("big/y.bin"), &[1u8; 1000]);
    write(&d.join("plain.txt"), b"x");

    let sizes = child_sizes(&d);
    assert_eq!(sizes["small"].bytes, 10);
    assert_eq!(sizes["big"].bytes, 1000);
    assert!(!sizes.contains_key("plain.txt"), "файлы не считаем папками");
    fs::remove_dir_all(&d).ok();
}

#[test]
fn пустая_папка_имеет_нулевой_размер() {
    let d = sandbox("size3");
    fs::create_dir_all(d.join("empty")).unwrap();
    let s = folder_size(&d.join("empty")).unwrap();
    assert_eq!(s.bytes, 0);
    assert_eq!(s.files, 0);
    assert_eq!(s.dirs, 0);
    fs::remove_dir_all(&d).ok();
}

#[test]
fn симлинк_не_увеличивает_размер_папки() {
    let d = sandbox("size4");
    write(&d.join("real.bin"), &[1u8; 500]);
    #[cfg(unix)]
    std::os::unix::fs::symlink(d.join("real.bin"), d.join("link.bin")).unwrap();
    let s = folder_size(&d).unwrap();
    assert_eq!(s.files, 1, "симлинк не файл");
    assert_eq!(s.bytes, 500);
    fs::remove_dir_all(&d).ok();
}

// ==================== 0.2.6: разбивка по типам ====================

fn touch_old(path: &Path, days_ago: u64) {
    let t = SystemTime::now()
        - std::time::Duration::from_secs(days_ago * 86_400 + 60);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(t)
        .unwrap();
}

fn kind_of(rows: &[file_manager_lib::extras::KindRow], k: KindCat) -> (u64, usize) {
    rows.iter()
        .find(|r| r.kind == k)
        .map(|r| (r.bytes, r.files))
        .unwrap_or((0, 0))
}

#[test]
fn breakdown_splits_by_category() {
    let d = sandbox("bd-split");
    fs::write(d.join("doc.pdf"), vec![1; 100]).unwrap();
    fs::write(d.join("doc.md"), vec![2; 50]).unwrap();
    fs::write(d.join("photo.jpg"), vec![3; 200]).unwrap();
    fs::write(d.join("code.rs"), vec![4; 30]).unwrap();
    fs::write(d.join("pack.zip"), vec![5; 40]).unwrap();
    fs::write(d.join("mystery"), vec![6; 10]).unwrap();
    fs::create_dir_all(d.join("sub")).unwrap();
    fs::write(d.join("sub/nested.txt"), vec![7; 25]).unwrap();

    let bd = kind_breakdown(&d, 90).unwrap();
    assert_eq!(bd.total_files, 7);
    assert_eq!(bd.total_bytes, 100 + 50 + 200 + 30 + 40 + 10 + 25);
    assert_eq!(kind_of(&bd.rows, KindCat::Doc), (175, 3));
    assert_eq!(kind_of(&bd.rows, KindCat::Media), (200, 1));
    assert_eq!(kind_of(&bd.rows, KindCat::Code), (30, 1));
    assert_eq!(kind_of(&bd.rows, KindCat::Archive), (40, 1));
    assert_eq!(kind_of(&bd.rows, KindCat::Other), (10, 1));
    // Непустых категорий ровно 5, «Прочее» есть.
    assert_eq!(bd.rows.len(), 5);
    assert!(!bd.incomplete);
    assert_eq!(bd.root, d.to_string_lossy().to_string());
}

#[test]
fn breakdown_top5_is_sorted_and_bounded() {
    let d = sandbox("bd-top");
    for i in 0..12 {
        fs::write(d.join(format!("f{i:02}.bin")), vec![0; (i + 1) * 10]).unwrap();
    }
    let bd = kind_breakdown(&d, 90).unwrap();
    assert_eq!(bd.big.len(), 5);
    assert_eq!(bd.big[0].bytes, 120);
    assert_eq!(bd.big[4].bytes, 80);
    let mut sizes: Vec<u64> = bd.big.iter().map(|b| b.bytes).collect();
    sizes.sort_by(|a, b| b.cmp(a));
    let got: Vec<u64> = bd.big.iter().map(|b| b.bytes).collect();
    assert_eq!(got, sizes, "топ должен быть отсортирован по убыванию");
    assert!(bd.big.iter().all(|b| b.path.ends_with(".bin")));
}

#[test]
fn breakdown_stale_counts_old_files() {
    let d = sandbox("bd-stale");
    fs::write(d.join("new.txt"), b"fresh").unwrap();
    let old_file = d.join("old.txt");
    fs::write(&old_file, vec![9; 1000]).unwrap();
    touch_old(&old_file, 120);
    let other = d.join("old2.bin");
    fs::write(&other, vec![8; 500]).unwrap();
    touch_old(&other, 200);

    let bd = kind_breakdown(&d, 90).unwrap();
    assert_eq!(bd.stale_files, 2);
    assert_eq!(bd.stale_bytes, 1500);
    assert!(bd.big.iter().all(|b| !b.is_old || b.modified > 0));
    let old_top: Vec<_> = bd.big.iter().filter(|b| b.is_old).collect();
    assert_eq!(old_top.len(), 2, "оба старых файла в топ-5 (всего 3 файла)");
}

#[test]
fn breakdown_does_not_follow_symlink_cycles() {
    let d = sandbox("bd-cycle");
    let a = d.join("a");
    let b = d.join("b");
    fs::create_dir_all(&a).unwrap();
    fs::create_dir_all(&b).unwrap();
    fs::write(a.join("x.txt"), b"1").unwrap();
    std::os::unix::fs::symlink(&b, a.join("loop")).unwrap();
    std::os::unix::fs::symlink(&a, b.join("loop")).unwrap();
    // Главное — не зациклиться и не задвоить x.txt.
    let bd = kind_breakdown(&d, 90).unwrap();
    assert_eq!(bd.total_files, 1);
    // Симлинки не считаем файлами.
    assert!(bd.rows.iter().all(|r| r.kind != KindCat::Other || r.files == 1));
}

#[test]
fn breakdown_unreadable_dir_marks_incomplete() {
    let d = sandbox("bd-deny");
    let locked = d.join("locked");
    fs::create_dir_all(&locked).unwrap();
    fs::write(locked.join("secret.txt"), b"x").unwrap();
    fs::write(d.join("top.txt"), b"y").unwrap();
    // chmod 000: read_dir вернёт EPERM -> incomplete = true.
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&locked, fs::Permissions::from_mode(0)).unwrap();
    let bd = kind_breakdown(&d, 90).unwrap();
    assert!(bd.incomplete, "непрочитанный каталог должен давать incomplete");
    assert_eq!(bd.total_files, 1, "top.txt учтён");
    let _ = fs::set_permissions(&locked, fs::Permissions::from_mode(0o755));
}

#[test]
fn breakdown_cache_roundtrip_and_force() {
    let d = sandbox("bd-cache");
    // Кэш кладём ВНЕ обхода (как и настоящий ~/Library/Caches): иначе
    // space.json сам попадает в подсчёт и числа плывут.
    let cache = d.join("..").join(format!("{}-cache", d.file_name().unwrap().to_string_lossy()));
    fs::write(d.join("a.txt"), vec![1; 10]).unwrap();

    let first = kind_breakdown_cached_in(&d, 90, false, &cache).unwrap();
    assert!(cache.join("space.json").is_file());
    assert!(!cache.join("space.json.tmp").exists());

    // Второй вызов берёт из кэша: big пуст (в кэш не кладём).
    let second = kind_breakdown_cached_in(&d, 90, false, &cache).unwrap();
    assert_eq!(second.total_bytes, first.total_bytes);
    assert_eq!(second.total_files, first.total_files);
    assert_eq!(second.stale_bytes, first.stale_bytes);
    assert!(second.big.is_empty(), "кэш не хранит топ файлов");
    assert_eq!(second.rows, first.rows);

    // Изменили папку: без force кэш врёт (так и задумано), с force — честно.
    fs::write(d.join("b.txt"), vec![2; 20]).unwrap();
    let stale = kind_breakdown_cached_in(&d, 90, false, &cache).unwrap();
    assert_eq!(stale.total_files, 1);
    let fresh = kind_breakdown_cached_in(&d, 90, true, &cache).unwrap();
    assert_eq!(fresh.total_files, 2);
    assert_eq!(fresh.total_bytes, 30);
    let _ = fs::remove_dir_all(&cache);
}

#[test]
fn breakdown_cache_broken_json_is_ignored() {
    let d = sandbox("bd-cache-broken");
    let cache = d.join("..").join(format!("{}-cache", d.file_name().unwrap().to_string_lossy()));
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("space.json"), b"{not json").unwrap();
    fs::write(d.join("a.txt"), b"x").unwrap();
    // Битый кэш — пустой, расчёт идёт заново, без паники.
    let bd = kind_breakdown_cached_in(&d, 90, false, &cache).unwrap();
    assert_eq!(bd.total_files, 1);
    let _ = fs::remove_dir_all(&cache);
}

#[test]
fn breakdown_rejects_file_not_dir() {
    let d = sandbox("bd-file");
    let f = d.join("plain.txt");
    fs::write(&f, b"x").unwrap();
    let cache = d.join("..").join(format!("{}-cache", d.file_name().unwrap().to_string_lossy()));
    let err = kind_breakdown_cached_in(&f, 90, false, &cache).unwrap_err();
    assert!(err.contains("не папка"), "ошибка: {err}");
    let _ = fs::remove_dir_all(&cache);
}

#[test]
fn breakdown_entry_serializes_with_defaults() {
    // Правило 0.2.5: старая запись кэша без новых полей должна читаться.
    let old_json = r#"{"root":"/x","stale_days":90,"total_bytes":5,"total_files":1,
        "stale_bytes":0,"stale_files":0,"cached_at":1}"#;
    let e: BreakdownEntry = serde_json::from_str(old_json).unwrap();
    assert!(e.rows.is_empty());
    assert!(!e.incomplete);
}

// ==================== 0.2.7: карта места ====================

fn count_nodes(n: &file_manager_lib::extras::SpaceNode) -> usize {
    1 + n.children.iter().map(count_nodes).sum::<usize>()
}

fn find_node<'a>(n: &'a file_manager_lib::extras::SpaceNode, name: &str) -> Option<&'a file_manager_lib::extras::SpaceNode> {
    if n.name == name {
        return Some(n);
    }
    n.children.iter().find_map(|c| find_node(c, name))
}

/// Регрессия «9 ТБ свободного на 256-гигабайтном диске»: statvfs_totals
/// обязан брать реальный размер блока из f_frsize, а не номинальный f_bsize
/// (на APFS f_bsize = 1 МиБ, f_frsize = 4 КиБ — старая формула завышала
/// диск в 256 раз).
#[test]
fn space_report_disk_totals_use_frsize() {
    let d = sandbox("sp-disk");
    let rep = space_report(&d, 1, None).unwrap();
    // Диск существует и не выдуман: объём правдоподобен, свободного не больше объёма.
    assert!(rep.disk_total > 0, "disk_total не должен быть нулевым");
    assert!(rep.disk_free <= rep.disk_total);
    // Прямое сравнение с тем же statvfs, но посчитанным по f_frsize:
    // цифры должны совпадать byte-for-byte.
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let c = CString::new(d.as_os_str().as_bytes()).unwrap();
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::statvfs(c.as_ptr(), &mut st) }, 0);
    let unit = st.f_frsize as u64;
    assert_eq!(rep.disk_total, unit * st.f_blocks as u64);
    // Свободное место — величина живая: между space_report и контрольным
    // statvfs любой процесс мог что-то записать. Точность сравниваем с
    // допуском 256 МиБ, а ловушку f_bsize ловит assert_ne ниже (256×
    // расхождение с допуском не промахнуться).
    let expect_free = unit * st.f_bavail as u64;
    let slack = (rep.disk_free.abs_diff(expect_free)) as i64;
    assert!(slack <= 256 * 1024 * 1024, "disk_free разошёлся с statvfs на {slack} байт");
    // Тавтология-защита: f_bsize на APFS = f_frsize * 256, т.е. старая
    // формула дала бы ровно 256-кратное расхождение — убеждаемся, что
    // мы НЕ в этой ловушке (если f_bsize != f_frsize, цифры обязаны
    // отличаться от наивного умножения на f_bsize).
    if st.f_bsize as u64 != unit {
        assert_ne!(rep.disk_total, st.f_bsize as u64 * st.f_blocks as u64);
    }
}

#[test]
fn space_report_sums_are_consistent() {
    let d = sandbox("sp-sums");
    fs::write(d.join("a.txt"), vec![1; 100]).unwrap();
    fs::create_dir_all(d.join("sub")).unwrap();
    fs::write(d.join("sub/b.txt"), vec![2; 200]).unwrap();
    fs::write(d.join("sub/c.dat"), vec![3; 50]).unwrap();

    let rep = space_report(&d, 2, None).unwrap();
    // Корень = сумма всего.
    assert_eq!(rep.total_bytes, 350);
    assert_eq!(rep.total_files, 3);
    // Размер sub = 250, его дети видны.
    let sub = find_node(&rep.tree, "sub").expect("sub в дереве");
    assert_eq!(sub.bytes, 250);
    assert_eq!(sub.files, 2);
    assert_eq!(sub.children.len(), 2);
    // Сумма детей == размер родителя (для листов).
    let kids_sum: u64 = sub.children.iter().map(|c| c.bytes).sum();
    assert_eq!(kids_sum, sub.bytes);
    // Сортировка по убыванию байт.
    assert!(sub.children[0].bytes >= sub.children[1].bytes);
}

#[test]
fn space_report_depth_limits_tree() {
    let d = sandbox("sp-depth");
    // Файл на глубине 3 (a/b/c) — видим при depth=3 (максимум).
    fs::create_dir_all(d.join("a/b/c")).unwrap();
    fs::write(d.join("a/b/c/deep.txt"), vec![9; 10]).unwrap();

    // depth=1: обход только корня. a виден как лист, но его содержимое
    // (a/b/c/d/deep.txt) НЕ читается — в размер корня не входит. Это честно:
    // глубина ограничивает и обход, и дерево.
    let rep = space_report(&d, 1, None).unwrap();
    let a = find_node(&rep.tree, "a").unwrap();
    assert!(a.children.is_empty(), "глубже depth дерево не строится");
    assert_eq!(rep.total_bytes, 0, "содержимое глубже depth не посчитано");
    // depth=2: обход до a/b. deep.txt (глубина 4) всё ещё не виден.
    let rep2 = space_report(&d, 2, None).unwrap();
    let a2 = find_node(&rep2.tree, "a").unwrap();
    assert!(find_node(a2, "b").is_some(), "b — ребёнок a на глубине 2");
    assert_eq!(rep2.total_bytes, 0);
    // depth=3 (макс): полный обход — deep.txt (глубина 3) виден.
    let rep3 = space_report(&d, 3, None).unwrap();
    assert_eq!(rep3.total_bytes, 10, "на максимальной глубине всё посчитано");
    assert_eq!(rep3.total_files, 1);
}

#[test]
fn space_report_node_limit_truncates() {
    let d = sandbox("sp-limit");
    // Больше лимита узлов — дерево должно обрезаться с truncated=true.
    for i in 0..(SPACE_MAX_NODES + 50) {
        fs::write(d.join(format!("f{i:06}.txt")), vec![0; 1]).unwrap();
    }
    let rep = space_report(&d, 1, None).unwrap();
    assert!(rep.truncated, "превышен лимит узлов → truncated");
    assert!(count_nodes(&rep.tree) <= SPACE_MAX_NODES + 1, "узлов не больше лимита");
}

#[test]
fn space_report_ignores_symlink_cycles() {
    let d = sandbox("sp-cycle");
    let a = d.join("a");
    let b = d.join("b");
    fs::create_dir_all(&a).unwrap();
    fs::create_dir_all(&b).unwrap();
    fs::write(a.join("x.txt"), b"1").unwrap();
    std::os::unix::fs::symlink(&b, a.join("loop")).unwrap();
    std::os::unix::fs::symlink(&a, b.join("loop")).unwrap();

    // Не зацикливаемся, x.txt учтён один раз.
    let rep = space_report(&d, 3, None).unwrap();
    assert_eq!(rep.total_files, 1);
    assert_eq!(rep.total_bytes, 1);
}

#[test]
fn space_report_cancel_stops_walk() {
    let d = sandbox("sp-cancel");
    // Хук срабатывает каждые SPACE_PROGRESS_EVERY (200) узлов — нужно больше.
    for i in 0..600 {
        fs::write(d.join(format!("f{i:04}.txt")), vec![0; 10]).unwrap();
    }
    // Отменяем на первом же срабатывании хука (200-й узел).
    let mut seen = 0usize;
    let mut hook = |done: usize, _cur: &str| -> Result<(), String> {
        seen = done;
        if done >= 200 {
            return Err("отменено".into());
        }
        Ok(())
    };
    let err = space_report(&d, 1, Some(&mut hook)).unwrap_err();
    assert_eq!(err, "отменено");
    assert!(seen >= 200, "хук вызывался до отмены");
    assert!(seen < 600, "обход остановился досрочно");
}

#[test]
fn space_report_cache_ttl_and_force() {
    let d = sandbox("sp-cache");
    let cache = d.join("..").join(format!("{}-cache", d.file_name().unwrap().to_string_lossy()));
    fs::write(d.join("a.txt"), vec![1; 10]).unwrap();

    let first = space_report_cached(&d, 1, false, &cache).unwrap();
    assert_eq!(first.total_bytes, 10);
    assert!(cache.join("space-report.json").is_file());

    // Из кэша: дерево пустое (в кэш кладём только агрегаты), числа те же.
    let second = space_report_cached(&d, 1, false, &cache).unwrap();
    assert_eq!(second.total_bytes, first.total_bytes);
    assert_eq!(second.total_files, first.total_files);
    assert!(second.tree.children.is_empty(), "кэш-ветка не хранит дерево");

    // force — живой пересчёт с деревом.
    fs::write(d.join("b.txt"), vec![2; 20]).unwrap();
    let forced = space_report_cached(&d, 1, true, &cache).unwrap();
    assert_eq!(forced.total_bytes, 30);
    assert!(!forced.tree.children.is_empty(), "force даёт живое дерево");
    let _ = fs::remove_dir_all(&cache);
}

#[test]
fn space_report_broken_cache_is_ignored() {
    let d = sandbox("sp-cache-broken");
    let cache = d.join("..").join(format!("{}-cache", d.file_name().unwrap().to_string_lossy()));
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("space-report.json"), b"{not json").unwrap();
    fs::write(d.join("a.txt"), b"x").unwrap();
    let rep = space_report_cached(&d, 1, false, &cache).unwrap();
    assert_eq!(rep.total_files, 1);
    let _ = fs::remove_dir_all(&cache);
}

#[test]
fn space_report_rejects_file() {
    let d = sandbox("sp-file");
    let f = d.join("plain.txt");
    fs::write(&f, b"x").unwrap();
    let err = space_report(&f, 1, None).unwrap_err();
    assert!(err.contains("не папка"), "ошибка: {err}");
}

#[test]
fn space_report_disk_totals_present() {
    let d = sandbox("sp-disk");
    fs::write(d.join("a.txt"), vec![1; 10]).unwrap();
    let rep = space_report(&d, 1, None).unwrap();
    // На реальной ФС statvfs должен дать ненулевой объём.
    assert!(rep.disk_total > 0, "disk_total должен быть > 0");
    assert!(rep.disk_free <= rep.disk_total);
}
