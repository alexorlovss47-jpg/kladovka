//! Дополнительные возможности (Этап 6).
//!
//! Всё в чистых функциях, чтобы тестировать на песочнице без Tauri:
//! архивы, пакетное переименование, сравнение каталогов, размер папок.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

// ==================== архивы ====================

/// Результат архивации.
#[derive(Debug, Clone, Serialize)]
pub struct ArchiveResult {
    pub path: String,
    pub files: usize,
    pub bytes: u64,
}

/// Создать ZIP-архив из списка файлов/папок.
///
/// Имена внутри архива — относительные к общему предку. Если предок один,
/// архив не создаёт лишнюю папку-обёртку (удобно, когда выделили содержимое
/// каталога). Несколько разных предков дают полные имена.
pub fn create_archive(
    sources: &[PathBuf],
    destination: &Path,
    password: Option<&str>,
) -> Result<ArchiveResult, String> {
    if sources.is_empty() {
        return Err("Нет файлов для архивации".into());
    }
    let common = common_ancestor(sources);
    let mut files = 0usize;

    // create_new: существующий файл не перезаписываем.
    let file = fs::File::create_new(destination).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            "файл с таким именем уже есть".to_string()
        } else {
            e.to_string()
        }
    })?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::FileOptions::<()>::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true)
        .unix_permissions(0o644);

    // Любая ошибка ниже удаляет недописанный архив.
    let written = (|| -> Result<(), String> {
    for src in sources {
        let meta = fs::symlink_metadata(src).map_err(|e| e.to_string())?;
        if meta.is_dir() {
            // Каталог как запись с завершающим слешем.
            let rel = relative_name(src, &common);
            let name = format!("{}/", rel.to_string_lossy().trim_end_matches('/'));
            zip.add_directory(name, opts).map_err(|e| e.to_string())?;
            visit_tree(src, &common, &mut |p, rel| {
                zip.start_file(rel.to_string_lossy(), with_mode(opts, p))
                    .map_err(|e| e.to_string())?;
                let mut f = fs::File::open(p).map_err(|e| e.to_string())?;
                std::io::copy(&mut f, &mut zip).map_err(|e| e.to_string())?;
                files += 1;
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        } else {
            let rel = relative_name(src, &common);
            zip.start_file(rel.to_string_lossy(), with_mode(opts, src))
                .map_err(|e| e.to_string())?;
            if let Some(pass) = password {
                // zip-крейт шифрование не поддерживает — сохраняем как есть,
                // но помечаем в комментарии, чтобы не создать ложного чувства
                // защиты. Пользователю будет показано предупреждение.
                let _ = pass;
            }
            let mut f = fs::File::open(src).map_err(|e| e.to_string())?;
            std::io::copy(&mut f, &mut zip).map_err(|e| e.to_string())?;
            files += 1;
        }
    }

    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
    })();
    if let Err(e) = written {
        let _ = fs::remove_file(destination);
        return Err(e);
    }
    let bytes = fs::metadata(destination).map(|m| m.len()).unwrap_or(0);
    Ok(ArchiveResult {
        path: destination.to_string_lossy().into_owned(),
        files,
        bytes,
    })
}

/// Сохранить права файла (в том числе «исполняемый») внутри архива.
fn with_mode(
    opts: zip::write::FileOptions<'static, ()>,
    path: &Path,
) -> zip::write::FileOptions<'static, ()> {
    use std::os::unix::fs::PermissionsExt;
    match fs::metadata(path) {
        Ok(m) => opts.unix_permissions(m.permissions().mode() & 0o777),
        Err(_) => opts,
    }
}

/// Общий предок всех путей — не поднимаемся выше него в именах архива.
fn common_ancestor(paths: &[PathBuf]) -> PathBuf {
    let Some(first) = paths.first() else { return PathBuf::new() };
    let mut common = first.parent().unwrap_or(first).to_path_buf();
    for p in &paths[1..] {
        let parent = p.parent().unwrap_or(p);
        while !parent.starts_with(&common) {
            common = common.parent().unwrap_or(Path::new("")).to_path_buf();
            if common.as_os_str().is_empty() {
                return PathBuf::new();
            }
        }
    }
    common
}

fn relative_name(path: &Path, base: &Path) -> PathBuf {
    path.strip_prefix(base).unwrap_or(path).to_path_buf()
}

/// Обход дерева с вызовом колбэка для каждого файла (только файлы, не папки).
fn visit_tree<F>(root: &Path, base: &Path, cb: &mut F) -> Result<(), String>
where
    F: FnMut(&Path, PathBuf) -> Result<(), String>,
{
    let mut stack = vec![root.to_path_buf()];
    let mut guard = 0usize;
    while let Some(dir) = stack.pop() {
        guard += 1;
        if guard > 100_000 {
            return Err("Слишком много каталогов".into());
        }
        let rd = fs::read_dir(&dir).map_err(|e| e.to_string())?;
        for item in rd.flatten() {
            let p = item.path();
            // Не следуем по симлинкам.
            let ft = match item.file_type() {
                Ok(t) => t,
                Err(_) => continue,
            };
            if ft.is_dir() {
                stack.push(p);
            } else if ft.is_file() {
                cb(&p, relative_name(&p, base))?;
            }
        }
    }
    Ok(())
}

/// Тип архива по расширению.
pub fn archive_kind(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    match ext.as_str() {
        "zip" => Some("zip"),
        "tar" => Some("tar"),
        "gz" | "tgz" => Some("gzip"),
        "bz2" => Some("bzip2"),
        "xz" | "txz" => Some("xz"),
        "7z" | "rar" => Some("external"),
        _ => None,
    }
}

/// Безопасно ли распаковать архив в `dest`: все ли пути остаются внутри.
///
/// Защита от Zip Slip: `../evil` или абсолютный путь в архиве обязаны
/// отклоняться до распаковки, иначе файл запишется за пределы папки.
pub fn safe_extract_path(dest: &Path, entry_name: &str) -> Option<PathBuf> {
    let name = entry_name.trim_end_matches('/');
    if name.is_empty() {
        return None; // запись-каталог без имени
    }
    let rel = Path::new(name);
    // Абсолютные пути и диски Windows — отклоняем. На macOS `C:\evil` не
    // считается абсолютным (Component::Normal), поэтому проверяем явно.
    if rel.is_absolute()
        || name.starts_with('\\')
        || name.contains('\\')
        || (name.len() >= 2 && name.as_bytes()[1] == b':' && name.as_bytes()[0].is_ascii_alphabetic())
    {
        return None;
    }
    let mut out = dest.to_path_buf();
    for c in rel.components() {
        match c {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            // Любой «..» отклоняем целиком, даже если он в итоге остаётся
            // внутри — проще и надёжнее, чем вычислять нормализацию.
            Component::ParentDir => return None,
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(out)
}

/// Максимальный размер одной записи: защита от zip-бомб.
const MAX_ENTRY_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Есть ли на пути от `dest` к `target` символическая ссылка.
fn crosses_symlink(dest: &Path, target: &Path) -> bool {
    target
        .ancestors()
        .take_while(|p| *p != dest)
        .any(|p| fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()))
}

/// Распаковать ZIP в каталог.
///
/// Существующие файлы не перезаписываются: при совпадении имени распаковка
/// отменяется до записи. При ошибке на середине созданные файлы удаляются.
pub fn extract_archive(archive: &Path, dest: &Path) -> Result<usize, String> {
    if !archive.exists() {
        return Err("Архив не найден".into());
    }
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(fs::File::open(archive).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    // 1. Проверяем все записи до того, как что-либо писать.
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().to_string();
        let target = safe_extract_path(dest, &name)
            .filter(|t| !crosses_symlink(dest, t))
            .ok_or_else(|| format!("Небезопасный путь в архиве: {name}"))?;
        if entry.size() > MAX_ENTRY_BYTES {
            return Err(format!("Слишком большой файл в архиве: {name}"));
        }
        if !name.ends_with('/') && fs::symlink_metadata(&target).is_ok() {
            return Err(format!("файл с таким именем уже есть: {name}"));
        }
    }

    // 2. Распаковываем.
    let mut created: Vec<PathBuf> = Vec::new();
    let result = (|| -> Result<usize, String> {
        let mut extracted = 0usize;
        for i in 0..zip.len() {
            let entry = zip.by_index(i).map_err(|e| e.to_string())?;
            let name = entry.name().to_string();
            let mode = entry.unix_mode();
            let target = safe_extract_path(dest, &name)
                .ok_or_else(|| format!("Небезопасный путь в архиве: {name}"))?;
            if name.ends_with('/') {
                fs::create_dir_all(&target).map_err(|e| e.to_string())?;
                continue;
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = fs::File::create_new(&target).map_err(|e| format!("{name}: {e}"))?;
            created.push(target.clone());
            // Заголовку о размере не доверяем: считаем реально записанное.
            let mut limited = entry.take(MAX_ENTRY_BYTES + 1);
            let n = std::io::copy(&mut limited, &mut out).map_err(|e| e.to_string())?;
            if n > MAX_ENTRY_BYTES {
                return Err(format!("Слишком большой файл в архиве: {name}"));
            }
            if let Some(mode) = mode {
                use std::os::unix::fs::PermissionsExt;
                let _ = out.set_permissions(fs::Permissions::from_mode(mode & 0o777));
            }
            extracted += 1;
        }
        Ok(extracted)
    })();
    if result.is_err() {
        for p in &created {
            let _ = fs::remove_file(p);
        }
    }
    result
}

/// Прочитать первые байты архива для проверки magic — иногда расширение врёт.
pub fn sniff_archive(path: &Path) -> Option<&'static str> {
    let mut f = fs::File::open(path).ok()?;
    let mut buf = [0u8; 6];
    let n = f.read(&mut buf).ok()?;
    if n < 4 {
        return None;
    }
    if &buf[..4] == b"PK\x03\x04" || &buf[..4] == b"PK\x05\x06" {
        Some("zip")
    } else if &buf[..2] == b"\x1f\x8b" {
        Some("gzip")
    } else if &buf[..3] == b"BZh" {
        Some("bzip2")
    } else if &buf[..3] == b"\xfd7z" {
        Some("xz")
    } else if n >= 6 && &buf[..6] == b"7z\xbc\xaf\x27\x1c" {
        Some("7z")
    } else if n >= 4 && &buf[..4] == b"Rar!" {
        Some("rar")
    } else {
        None
    }
}

// ==================== пакетное переименование ====================

/// Один шаг пакетного переименования.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenamePlan {
    pub from: String,
    pub to: String,
    pub conflict: bool,
}

/// Построить план переименования без реального изменения файлов.
///
/// `pattern` — шаблон с `{n}` (порядковый номер) и `{name}` (старое имя).
/// `start` — начальное значение номера.
pub fn plan_rename(
    paths: &[PathBuf],
    pattern: &str,
    start: usize,
    name_filter: Option<&str>,
    ext_filter: Option<&str>,
) -> Vec<RenamePlan> {
    let mut filtered: Vec<&PathBuf> = paths
        .iter()
        .filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
            if let Some(f) = name_filter {
                if !name.contains(f) {
                    return false;
                }
            }
            if let Some(ext) = ext_filter {
                let e = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
                if e.as_deref().map(|e| e == ext).unwrap_or(false) == false {
                    return false;
                }
            }
            true
        })
        .collect();
    // Стабильный порядок — результат не зависит от порядка выделения.
    filtered.sort();

    let existing: Vec<String> = filtered
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    // Набор исходных путей: занятость этим же файлом конфликтом не считается.
    let sources: std::collections::HashSet<&str> = existing.iter().map(|s| s.as_str()).collect();
    // Какие имена займут остальные шаги плана — это тоже конфликт.
    let mut targets: Vec<String> = Vec::new();
    for (i, p) in filtered.iter().enumerate() {
        let stem = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let ext = p.extension().map(|e| e.to_string_lossy().into_owned());
        let new_stem = pattern
            .replace("{n}", &(start + i).to_string())
            .replace("{name}", &stem);
        let final_name = match ext {
            Some(e) if !e.is_empty() => format!("{new_stem}.{e}"),
            _ => new_stem,
        };
        targets.push(p.with_file_name(&final_name).to_string_lossy().into_owned());
    }

    filtered
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let stem = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let ext = p.extension().map(|e| e.to_string_lossy().into_owned());
            let new_stem = pattern
                .replace("{n}", &(start + i).to_string())
                .replace("{name}", &stem);
            let final_name = match ext {
                Some(e) if !e.is_empty() => format!("{new_stem}.{e}"),
                _ => new_stem.clone(),
            };
            let to = p.with_file_name(&final_name).to_string_lossy().into_owned();
            // Конфликт, если этот путь:
            //   (а) совпадает с целевым путём ДРУГОГО шага плана, или
            //   (б) уже занят в ФС посторонним файлом — но не самим собой.
            // При одинаковом целевом имени выполняется первый шаг плана,
            // последующие помечаются конфликтными.
            let taken_by_other = targets
                .iter()
                .enumerate()
                .any(|(j, t)| j < i && *t == to);
            let taken_on_disk = Path::new(&to).symlink_metadata().is_ok() && !sources.contains(to.as_str());
            let conflict = to != existing[i] && (taken_by_other || taken_on_disk);
            RenamePlan {
                from: existing[i].clone(),
                to,
                conflict,
            }
        })
        .collect()
}

/// Выполнить план переименования.
///
/// При конфликте имен операция пропускается (не перезаписывает!).
/// Возвращает число успешных переименований.
pub fn apply_rename_plan(plan: &[RenamePlan]) -> Result<usize, String> {
    let mut done = 0;
    for step in plan {
        if step.conflict {
            continue;
        }
        let from = Path::new(&step.from);
        let to = Path::new(&step.to);
        if from == to {
            continue;
        }
        // Переименование не должно переносить файл в другую папку.
        if from.parent() != to.parent() {
            continue;
        }
        // Не трогаем существующий файл — create_new-like семантика.
        if to.exists() || fs::symlink_metadata(to).is_ok() {
            continue;
        }
        fs::rename(from, to).map_err(|e| format!("{}: {}", step.from, e))?;
        done += 1;
    }
    Ok(done)
}

// ==================== сравнение каталогов ====================

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub enum DiffKind {
    OnlyLeft,
    OnlyRight,
    Different,
    Same,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffEntry {
    pub relative: String,
    pub kind: DiffKind,
    pub left_size: Option<u64>,
    pub right_size: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirDiff {
    pub entries: Vec<DiffEntry>,
    pub only_left: usize,
    pub only_right: usize,
    pub different: usize,
    pub same: usize,
}

/// Сравнить два каталога по относительным путям и размеру файлов.
///
/// Содержимое не читаем: «different» означает разный размер, а не разные
/// байты. Для точного сравнения есть `find_duplicates`.
pub fn compare_dirs(left: &Path, right: &Path) -> Result<DirDiff, String> {
    fn index(root: &Path) -> Result<BTreeMap<String, Option<u64>>, String> {
        let mut map = BTreeMap::new();
        let mut stack = vec![root.to_path_buf()];
        let mut guard = 0;
        while let Some(dir) = stack.pop() {
            guard += 1;
            if guard > 100_000 {
                return Err("Слишком много каталогов".into());
            }
            let rd = match fs::read_dir(&dir) {
                Ok(r) => r,
                Err(_) => continue,
            };
            for item in rd.flatten() {
                let p = item.path();
                let rel = p
                    .strip_prefix(root)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .replace('\\', "/");
                let ft = match item.file_type() {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                if ft.is_dir() {
                    stack.push(p);
                } else if ft.is_file() {
                    map.insert(rel, fs::metadata(&p).ok().map(|m| m.len()));
                }
            }
        }
        Ok(map)
    }

    let l = index(left)?;
    let r = index(right)?;
    let mut out = Vec::new();
    let (mut only_l, mut only_r, mut different, mut same) = (0, 0, 0, 0);

    for (rel, ls) in &l {
        match r.get(rel) {
            None => {
                out.push(DiffEntry {
                    relative: rel.clone(),
                    kind: DiffKind::OnlyLeft,
                    left_size: *ls,
                    right_size: None,
                });
                only_l += 1;
            }
            Some(rs) if ls != rs => {
                out.push(DiffEntry {
                    relative: rel.clone(),
                    kind: DiffKind::Different,
                    left_size: *ls,
                    right_size: *rs,
                });
                different += 1;
            }
            Some(_) => same += 1,
        }
    }
    for (rel, rs) in &r {
        if !l.contains_key(rel) {
            out.push(DiffEntry {
                relative: rel.clone(),
                kind: DiffKind::OnlyRight,
                left_size: None,
                right_size: *rs,
            });
            only_r += 1;
        }
    }
    out.sort_by(|a, b| a.relative.cmp(&b.relative));
    Ok(DirDiff {
        entries: out,
        only_left: only_l,
        only_right: only_r,
        different,
        same,
    })
}

// ==================== 0.2.6: «объяснить, что здесь лежит» ====================

/// Категории файлов для разбивки папки.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KindCat {
    Doc,
    Media,
    Code,
    Archive,
    App,
    Other,
}

/// Порядок строк в разбивке: от частого к редкому, «Прочее» последняя.
pub const KIND_ORDER: [KindCat; 6] = [
    KindCat::Doc,
    KindCat::Media,
    KindCat::Code,
    KindCat::Archive,
    KindCat::App,
    KindCat::Other,
];

/// Одна строка разбивки.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KindRow {
    pub kind: KindCat,
    pub bytes: u64,
    pub files: usize,
}

/// Топ самых крупных файлов.
#[derive(Debug, Clone, Serialize)]
pub struct BigFile {
    pub path: String,
    pub bytes: u64,
    /// Unix-время изменения; 0 — не удалось определить.
    pub modified: i64,
    /// Файл не открывался дольше порога «старости» (mtime как прокси).
    pub is_old: bool,
}

/// Полный разбор папки.
#[derive(Debug, Clone, Serialize)]
pub struct KindBreakdown {
    pub root: String,
    /// Строки только по непустым категориям, в порядке KIND_ORDER.
    pub rows: Vec<KindRow>,
    pub total_bytes: u64,
    pub total_files: usize,
    pub big: Vec<BigFile>,
    /// Файлы старше порога (mtime): байты и количество.
    pub stale_bytes: u64,
    pub stale_files: usize,
    /// Часть дерева прочитать не удалось (права macOS, глубина, лимит):
    /// числа неполные. Показывать «размер неизвестен», а не «0 Б».
    pub incomplete: bool,
    /// Unix-время расчёта.
    pub calculated_at: i64,
}

/// Разбивка файла по категориям. Пустая строка — «Прочее».
fn category_of(ext: &str) -> KindCat {
    match ext {
        // Документы
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
        | "rtf" | "pages" | "numbers" | "key" | "txt" | "md" | "csv" | "epub" | "mobi" => KindCat::Doc,
        // Медиа
        "jpg" | "jpeg" | "png" | "gif" | "heic" | "heif" | "webp" | "tiff" | "tif" | "bmp"
        | "svg" | "ico" | "raw" | "cr2" | "nef" | "arw" | "dng"
        | "mp3" | "aac" | "flac" | "wav" | "aiff" | "aif" | "m4a" | "ogg" | "opus" | "wma"
        | "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" | "wmv" | "flv" => KindCat::Media,
        // Код и текстовые конфиги
        "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "go" | "c" | "cpp" | "cc" | "cxx" | "h"
        | "hpp" | "java" | "kt" | "swift" | "rb" | "php" | "sh" | "bash" | "zsh" | "fish"
        | "ps1" | "sql" | "html" | "css" | "scss" | "less" | "json" | "yaml" | "yml" | "toml"
        | "xml" | "ini" | "cfg" | "conf" | "lock" | "lua" | "pl" | "pm" | "r" | "m" | "mm"
        | "dart" | "vue" | "svelte" | "astro" | "dockerfile" | "makefile" | "gradle" => KindCat::Code,
        // Архивы и образы
        "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "7z" | "rar" | "dmg" | "iso"
        | "pkg" | "sit" | "sitx" => KindCat::Archive,
        // Программы: .app-бандлы в листинге помечаются расширением "app".
        "app" => KindCat::App,
        _ => KindCat::Other,
    }
}

/// Лимит обхода: чтобы «объяснить» не превратилось в минутный расчёт.
const BREAKDOWN_MAX_FILES: usize = 100_000;
const BREAKDOWN_MAX_DIRS: usize = 20_000;
/// Защита от зацикливания на глубоких структурах.
const BREAKDOWN_MAX_DEPTH: usize = 64;
/// Сколько топ-файлов возвращать.
pub const BIG_FILES_LIMIT: usize = 5;
/// Порог «мёртвых» файлов по умолчанию.
pub const STALE_DAYS_DEFAULT: u64 = 90;

/// Обход дерева с агрегацией по категориям. Симлинки НЕ обходим (иначе
/// циклы и задвоение) и не считаем. Непрочитаемые каталоги помечают
/// `incomplete`, а не молча пропускаются.
pub fn kind_breakdown(root: &Path, stale_days: u64) -> Result<KindBreakdown, String> {
    let stale_secs = (stale_days as i64).saturating_mul(86_400);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let mut agg: HashMap<KindCat, (u64, usize)> = HashMap::new();
    let mut total_bytes = 0u64;
    let mut total_files = 0usize;
    let mut stale_bytes = 0u64;
    let mut stale_files = 0usize;
    let mut incomplete = false;
    // Топ-5: маленький отсортированный вектор.
    let mut big: Vec<BigFile> = Vec::with_capacity(BIG_FILES_LIMIT);

    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    let mut dirs_seen = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        dirs_seen += 1;
        if dirs_seen > BREAKDOWN_MAX_DIRS {
            incomplete = true;
            break;
        }
        let rd = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => {
                incomplete = true;
                continue;
            }
        };
        for item in rd.flatten() {
            if total_files >= BREAKDOWN_MAX_FILES {
                incomplete = true;
                break;
            }
            let ft = match item.file_type() {
                Ok(t) => t,
                Err(_) => {
                    incomplete = true;
                    continue;
                }
            };
            // file_type() не следует по симлинкам — то, что нужно.
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                if depth + 1 > BREAKDOWN_MAX_DEPTH {
                    incomplete = true;
                    continue;
                }
                stack.push((item.path(), depth + 1));
                continue;
            }
            if !ft.is_file() {
                continue; // сокеты, fifo и прочее — не файлы
            }
            let p = item.path();
            let meta = match fs::symlink_metadata(&p) {
                Ok(m) => m,
                Err(_) => {
                    incomplete = true;
                    continue;
                }
            };
            total_files += 1;
            let bytes = meta.len();
            total_bytes += bytes;
            let ext = p
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            let cat = category_of(&ext);
            let e = agg.entry(cat).or_insert((0, 0));
            e.0 += bytes;
            e.1 += 1;

            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let is_old = modified > 0 && now - modified > stale_secs;
            if is_old {
                stale_bytes += bytes;
                stale_files += 1;
            }

            if big.len() < BIG_FILES_LIMIT {
                big.push(BigFile {
                    path: p.to_string_lossy().into_owned(),
                    bytes,
                    modified,
                    is_old,
                });
                big.sort_by(|a, b| b.bytes.cmp(&a.bytes));
            } else if let Some(last) = big.last_mut().filter(|b| bytes > b.bytes) {
                *last = BigFile {
                    path: p.to_string_lossy().into_owned(),
                    bytes,
                    modified,
                    is_old,
                };
                big.sort_by(|a, b| b.bytes.cmp(&a.bytes));
            }
        }
    }

    // Строки только по непустым категориям, в фиксированном порядке.
    let rows = KIND_ORDER
        .iter()
        .filter_map(|k| {
            let (bytes, files) = agg.get(k)?;
            Some(KindRow { kind: *k, bytes: *bytes, files: *files })
        })
        .collect();

    Ok(KindBreakdown {
        root: root.to_string_lossy().into_owned(),
        rows,
        total_bytes,
        total_files,
        big,
        stale_bytes,
        stale_files,
        incomplete,
        calculated_at: now,
    })
}

/// Запись кэша разбивок (`space.json`; 0.2.7 добавит сюда карту места).
///
/// ПРАВИЛО 0.2.5: любое новое поле — с `#[serde(default)]`, иначе старый
/// кэш перестанет читаться. `big` в кэш НЕ кладём: топ крупных файлов
/// устаревает вместе с папкой, а стоит места больше агрегатов.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BreakdownEntry {
    pub root: String,
    pub stale_days: u64,
    /// [(категория, байты, файлы)] — порядок сохраняется через Vec.
    #[serde(default)]
    pub rows: Vec<(KindCat, u64, usize)>,
    pub total_bytes: u64,
    pub total_files: usize,
    pub stale_bytes: u64,
    pub stale_files: usize,
    #[serde(default)]
    pub incomplete: bool,
    /// Unix-время записи кэша.
    pub cached_at: i64,
}

/// Каталог кэша: `~/Library/Caches/com.kladovka.desktop`.
fn cache_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join("Library/Caches/com.kladovka.desktop"))
}

/// Прочитать кэш разбивок из заданного каталога (ради тестов).
pub fn read_breakdowns_from(dir: &Path) -> HashMap<String, BreakdownEntry> {
    let Ok(text) = fs::read_to_string(dir.join("space.json")) else {
        return HashMap::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// Записать кэш разбивок АТОМАРНО в заданный каталог (ради тестов).
/// Временный файл + rename: обрыв записи не оставляет полупустой JSON.
pub fn write_breakdowns_in(
    dir: &Path,
    cache: &HashMap<String, BreakdownEntry>,
) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join("space.json");
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string(cache).map_err(|e| e.to_string())?;
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Кэш-ключ: путь + порог старости.
fn breakdown_key(root: &Path, stale_days: u64) -> String {
    format!("{}|{}", root.to_string_lossy(), stale_days)
}

/// Разбивка с кэшем: читаем `space.json`, при промахе считаем и пишем
/// обратно. Запись кэша best effort — ошибка кэша не делает расчёт ошибки.
///
/// `force` — пересчитать заново, игнорируя кэш (кнопка «Пересчитать»).
pub fn kind_breakdown_cached(
    root: &Path,
    stale_days: u64,
    force: bool,
) -> Result<KindBreakdown, String> {
    let dir = cache_dir().unwrap_or_else(|| PathBuf::from("/"));
    kind_breakdown_cached_in(root, stale_days, force, &dir)
}

/// То же, но кэш в заданном каталоге — ради тестов в песочнице.
pub fn kind_breakdown_cached_in(
    root: &Path,
    stale_days: u64,
    force: bool,
    cache: &Path,
) -> Result<KindBreakdown, String> {
    if !root.is_dir() {
        return Err("это не папка".into());
    }
    let dir = cache;
    let key = breakdown_key(root, stale_days);
    let mut cache = read_breakdowns_from(&dir);
    if !force {
        if let Some(e) = cache.get(&key).filter(|e| e.root == root.to_string_lossy()) {
            return Ok(KindBreakdown {
                root: e.root.clone(),
                rows: e
                    .rows
                    .iter()
                    .map(|(k, b, f)| KindRow { kind: *k, bytes: *b, files: *f })
                    .collect(),
                total_bytes: e.total_bytes,
                total_files: e.total_files,
                big: Vec::new(),
                stale_bytes: e.stale_bytes,
                stale_files: e.stale_files,
                incomplete: e.incomplete,
                calculated_at: e.cached_at,
            });
        }
    }
    let bd = kind_breakdown(root, stale_days)?;
    cache.insert(
        key,
        BreakdownEntry {
            root: bd.root.clone(),
            stale_days,
            rows: bd
                .rows
                .iter()
                .map(|r| (r.kind, r.bytes, r.files))
                .collect(),
            total_bytes: bd.total_bytes,
            total_files: bd.total_files,
            stale_bytes: bd.stale_bytes,
            stale_files: bd.stale_files,
            incomplete: bd.incomplete,
            cached_at: bd.calculated_at,
        },
    );
    let _ = write_breakdowns_in(&dir, &cache);
    Ok(bd)
}

// ==================== размер папок ====================

/// Размер дерева: байты и число файлов.
#[derive(Debug, Clone, Serialize, Default)]
pub struct FolderSize {
    pub bytes: u64,
    pub files: usize,
    pub dirs: usize,
    /// Подсчёт НЕПОЛНЫЙ: часть каталогов прочитать не удалось (macOS
    /// запрещает чтение содержимого контейнеров, Application Scripts и
    /// прочего). Значит, показывать «0 Б» нельзя — размер неизвестен.
    pub incomplete: bool,
}

/// Посчитать размер каталога рекурсивно, не следуя по симлинкам.
///
/// Для больших деревьев это дорого, поэтому вызывать явно, а не при
/// каждом листинге.
///
/// Каталоги, которые не удалось прочитать, НЕ пропускаются молча: выставляется
/// `incomplete = true`. Иначе защищённый macOS каталог (контейнер приложения)
/// выглядел бы как пустой — «0 Б», хотя внутри данные.
pub fn folder_size(root: &Path) -> Result<FolderSize, String> {
    let mut out = FolderSize::default();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > 128 {
            return Err("Слишком глубокое дерево".into());
        }
        let rd = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => {
                // Не прочитали — размер подсчитан не полностью.
                out.incomplete = true;
                continue;
            }
        };
        for item in rd.flatten() {
            let ft = match item.file_type() {
                Ok(t) => t,
                Err(_) => {
                    out.incomplete = true;
                    continue;
                }
            };
            if ft.is_dir() {
                out.dirs += 1;
                stack.push((item.path(), depth + 1));
            } else if ft.is_file() {
                out.files += 1;
                out.bytes += fs::metadata(item.path()).map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    Ok(out)
}

/// Размеры непосредственных детей каталога — для колонки «размер папки».
pub fn child_sizes(root: &Path) -> HashMap<String, FolderSize> {
    let mut out = HashMap::new();
    let Ok(rd) = fs::read_dir(root) else { return out };
    for item in rd.flatten() {
        let Ok(ft) = item.file_type() else { continue };
        if !ft.is_dir() {
            continue;
        }
        if let Ok(size) = folder_size(&item.path()) {
            out.insert(item.file_name().to_string_lossy().into_owned(), size);
        }
    }
    out
}
