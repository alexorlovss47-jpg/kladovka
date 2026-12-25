//! Поиск и фильтрация (Этап 5).
//!
//! Все обходы дерева:
//! - рекурсивные, но с ограничением глубины и лимитом результатов;
//! - не следуют по символическим ссылкам на каталоги (иначе циклы и задвоение);
//! - пропускают скрытые файлы, если фильтр явно их не запрашивает;
//! - не читают содержимое файлов, кроме чтения метаданных для дубликатов.
//!
//! Каждая функция — чистая (получает фильтр и отдаёт результат), поэтому
//! обход можно тестировать на песочнице без Tauri.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{entry_from, is_mac_metadata_name, Entry};

/// Фильтр поиска по поддереву.
#[derive(Debug, Clone, Deserialize)]
pub struct SearchFilter {
    /// Подстрока в имени (без учёта регистра). Пустая — любое имя.
    pub query: String,
    /// Расширение без точки, например "png". None — любое.
    pub extension: Option<String>,
    /// Минимальный размер в байтах (для файлов).
    pub min_size: Option<u64>,
    /// Максимальный размер в байтах (для файлов).
    pub max_size: Option<u64>,
    /// Unix-время: только изменённые после этого момента.
    pub modified_after: Option<i64>,
    /// Unix-время: только изменённые до этого момента.
    pub modified_before: Option<i64>,
    /// Показывать скрытые файлы.
    pub include_hidden: bool,
    /// Показывать каталоги.
    pub include_dirs: bool,
    /// Показывать файлы.
    pub include_files: bool,
    /// Максимальная глубина рекурсии (1 — только корень).
    pub max_depth: usize,
    /// Максимум результатов.
    pub limit: usize,
}

impl Default for SearchFilter {
    fn default() -> Self {
        Self {
            query: String::new(),
            extension: None,
            min_size: None,
            max_size: None,
            modified_after: None,
            modified_before: None,
            include_hidden: false,
            include_dirs: true,
            include_files: true,
            max_depth: usize::MAX,
            limit: 500,
        }
    }
}

impl SearchFilter {
    /// Проверить, проходит ли запись по фильтру (без проверки имени).
    fn matches_metadata(&self, e: &Entry) -> bool {
        if !self.include_hidden && e.is_hidden {
            return false;
        }
        if e.is_dir {
            // Каталог обычно без расширения и фильтром отсекается, но
            // .app-бандл имеет extension = "app" и проходит по совпадению.
            if let Some(want) = &self.extension {
                let want = want.trim_start_matches('.').to_ascii_lowercase();
                match &e.extension {
                    Some(actual) if actual.to_ascii_lowercase() == want => {}
                    _ => return false,
                }
            }
            return self.include_dirs;
        }
        if !self.include_files {
            return false;
        }
        if let Some(want) = &self.extension {
            let want = want.trim_start_matches('.').to_ascii_lowercase();
            match &e.extension {
                Some(actual) if actual.to_ascii_lowercase() == want => {}
                _ => return false,
            }
        }
        if let Some(min) = self.min_size {
            if e.size.unwrap_or(0) < min {
                return false;
            }
        }
        if let Some(max) = self.max_size {
            if e.size.unwrap_or(0) > max {
                return false;
            }
        }
        if let Some(after) = self.modified_after {
            if e.modified.unwrap_or(0) < after {
                return false;
            }
        }
        if let Some(before) = self.modified_before {
            if e.modified.unwrap_or(0) > before {
                return false;
            }
        }
        true
    }

    fn matches_name(&self, e: &Entry) -> bool {
        self.query.is_empty() || e.name.to_lowercase().contains(&self.query.to_lowercase())
    }
}

/// Результат поиска: записи + признаки обрезки.
#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub entries: Vec<Entry>,
    /// Достигнут лимит результатов — в дереве может быть ещё.
    pub truncated: bool,
    /// Обойдено записей (для индикатора масштаба).
    pub scanned: usize,
}

/// Обход дерева каталогов с фильтром.
///
/// `walk` не следует по симлинкам и не читает содержимого файлов.
/// Порядок не гарантирован; при достижении лимита обход останавливается.
pub fn walk_filtered(root: &Path, filter: &SearchFilter) -> SearchResult {
    let mut out = Vec::new();
    let mut scanned = 0usize;
    let mut truncated = false;
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];

    while let Some((dir, depth)) = stack.pop() {
        if out.len() >= filter.limit {
            truncated = true;
            break;
        }
        if depth > filter.max_depth {
            continue;
        }
        let rd = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        // Записи внутри текущего каталога лежат на глубине depth + 1.
        let child_depth = depth + 1;
        if child_depth > filter.max_depth {
            continue; // глубже не смотрим и не показываем
        }
        for item in rd.flatten() {
            scanned += 1;
            let p = item.path();
            // file_type() не следует по симлинкам — то, что нужно.
            let is_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let Some(e) = entry_from(&p, is_dir) else { continue };
            let name_match = filter.matches_name(&e);
            if name_match && filter.matches_metadata(&e) {
                out.push(e.clone());
                if out.len() >= filter.limit {
                    truncated = true;
                    break;
                }
            }
            // Спускаемся только в реальные каталоги (не симлинки).
            if is_dir && !e.is_symlink {
                let hidden_dir = e.is_hidden || is_mac_metadata_name(&e.name);
                if filter.include_hidden || !hidden_dir {
                    stack.push((p, child_depth));
                }
            }
        }
    }

    SearchResult { entries: out, truncated, scanned }
}

/// Самые большие файлы в поддереве.
///
/// Классическая задача: держим ограниченную кучу размера `limit`, а не
/// сортируем всё дерево. Возвращает файлы, отсортированные по убыванию
/// размера.
pub fn largest_files(root: &Path, limit: usize, include_hidden: bool) -> Vec<Entry> {
    let mut best: Vec<Entry> = Vec::with_capacity(limit + 1);
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    // Защита от бесконечной глубины на зацикленных структурах.
    let max_depth = 64;

    while let Some((dir, depth)) = stack.pop() {
        if depth > max_depth {
            continue;
        }
        let rd = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for item in rd.flatten() {
            let p = item.path();
            let is_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let Some(e) = entry_from(&p, is_dir) else { continue };
            if is_dir {
                if e.is_symlink {
                    continue;
                }
                let hidden = e.is_hidden || is_mac_metadata_name(&e.name);
                if include_hidden || !hidden {
                    stack.push((p, depth + 1));
                }
            } else if include_hidden || !e.is_hidden {
                best.push(e);
                if best.len() > limit {
                    // Выбрасываем самый маленький.
                    if let Some(min_idx) = smallest_index(&best) {
                        best.swap_remove(min_idx);
                    }
                }
            }
        }
    }

    best.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
    best
}

fn smallest_index(v: &[Entry]) -> Option<usize> {
    v.iter().enumerate().min_by_key(|(_, e)| (e.size, &e.name)).map(|(i, _)| i)
}

/// «Самые старые большие» — файлы крупнее `min_size`, не менявшиеся с
/// `cutoff` (unix-секунды), отсортированные от самых старых.
///
/// Отличие от `largest_files`: здесь первичен возраст (пока не вылезут
/// «килобайты-скелеты» порогом по размеру), а размер — второй критерий
/// внутри одной даты. Нужен для экрана «Место»: показать, что можно
/// вынести, потому что к нему давно не прикасались.
pub fn oldest_large_files(
    root: &Path,
    limit: usize,
    min_size: u64,
    cutoff: i64,
    include_hidden: bool,
) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    let max_depth = 64;
    while let Some((dir, depth)) = stack.pop() {
        if depth > max_depth {
            continue;
        }
        let rd = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for item in rd.flatten() {
            let p = item.path();
            let is_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let Some(e) = entry_from(&p, is_dir) else { continue };
            if is_dir {
                if e.is_symlink {
                    continue;
                }
                let hidden = e.is_hidden || is_mac_metadata_name(&e.name);
                if include_hidden || !hidden {
                    stack.push((p, depth + 1));
                }
            } else if (include_hidden || !e.is_hidden)
                && e.size.unwrap_or(0) >= min_size
                && e.modified.map(|m| m > 0 && m <= cutoff).unwrap_or(false)
            {
                out.push(e);
            }
        }
    }
    // Возраст первичен: старые сверху; в рамках одного mtime — крупные.
    out.sort_by(|a, b| {
        a.modified
            .unwrap_or(0)
            .cmp(&b.modified.unwrap_or(0))
            .then_with(|| b.size.unwrap_or(0).cmp(&a.size.unwrap_or(0)))
    });
    out.truncate(limit);
    out
}

// ---------- Кэш списков для экрана «Место» (0.3.1) ----------

/// TTL кэша списков «крупнейшие/старые»: 10 минут — как у карты места.
pub const LIST_CACHE_TTL_SECS: i64 = 600;

/// Ключ кэша: префикс вида (root, «big»/«old», limit, min_size, cutoff, hidden).
fn list_key(kind: &str, root: &Path, limit: usize, extra: &str) -> String {
    format!("{}|{}|{}|{}", kind, root.to_string_lossy(), limit, extra)
}

/// Одна запись кэша списков: готовый результат + когда посчитан.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListCacheEntry {
    pub entries: Vec<Entry>,
    pub cached_at: i64,
}

/// Прочитать кэш списков из заданного каталога (ради тестов).
pub fn read_list_cache_from(dir: &Path) -> HashMap<String, ListCacheEntry> {
    let Ok(text) = fs::read_to_string(dir.join("list-cache.json")) else {
        return HashMap::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// Записать кэш списков АТОМАРНО (tmp + rename) в заданный каталог.
pub fn write_list_cache_in(
    dir: &Path,
    cache: &HashMap<String, ListCacheEntry>,
) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join("list-cache.json");
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string(cache).map_err(|e| e.to_string())?;
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Общая обёртка: годный кэш (< TTL) — без обхода; иначе считаем и пишем.
/// `compute` получает root и возвращает список; `extra` — часть ключа
/// (min_size/cutoff), чтобы разные параметры не путали записи.
fn cached_list<F>(root: &Path, kind: &str, limit: usize, extra: &str, cache_dir: Option<&Path>, compute: F) -> Vec<Entry>
where
    F: FnOnce(&Path) -> Vec<Entry>,
{
    let key = list_key(kind, root, limit, extra);
    let dir = match cache_dir {
        Some(d) => d,
        None => return compute(root),
    };
    let mut cache = read_list_cache_from(dir);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    if let Some(e) = cache.get(&key) {
        if now - e.cached_at < LIST_CACHE_TTL_SECS {
            return e.entries.clone();
        }
    }
    let entries = compute(root);
    cache.insert(key, ListCacheEntry { entries: entries.clone(), cached_at: now });
    // Кэш — только ускорение: ошибка записи не ломает результат.
    let _ = write_list_cache_in(dir, &cache);
    entries
}

/// `largest_files` с кэшем на диске (TTL 10 мин).
pub fn largest_files_cached(
    root: &Path,
    limit: usize,
    include_hidden: bool,
    cache_dir: Option<&Path>,
) -> Vec<Entry> {
    let extra = if include_hidden { "hidden" } else { "nothidden" };
    cached_list(root, "big", limit, extra, cache_dir, |r| largest_files(r, limit, include_hidden))
}

/// `oldest_large_files` с кэшем на диске (TTL 10 мин).
pub fn oldest_large_files_cached(
    root: &Path,
    limit: usize,
    min_size: u64,
    cutoff: i64,
    include_hidden: bool,
    cache_dir: Option<&Path>,
) -> Vec<Entry> {
    let extra = format!("{}|{}|{}", min_size, cutoff, include_hidden);
    cached_list(root, "old", limit, &extra, cache_dir, |r| {
        oldest_large_files(r, limit, min_size, cutoff, include_hidden)
    })
}

/// Группа дубликатов.
#[derive(Debug, Clone, Serialize)]
pub struct DuplicateGroup {
    /// Размер файлов (они одинаковы).
    pub size: u64,
    /// Одинаковое имя не требуется: дубликаты ищем по размеру + хэшу начала.
    pub entries: Vec<Entry>,
}

/// Найти файлы с одинаковым содержимым.
///
/// Три ступени, чтобы не читать лишнего:
/// 1. Группируем по размеру (чтение не нужно).
/// 2. В группах сравниваем первые 64 КиБ.
/// 3. Кандидатов с одинаковым началом сравниваем целиком, байт в байт.
pub fn find_duplicates(root: &Path, limit: usize) -> Vec<DuplicateGroup> {
    // 1. Группировка по размеру.
    let mut by_size: HashMap<u64, Vec<Entry>> = HashMap::new();
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    let max_depth = 64;
    while let Some((dir, depth)) = stack.pop() {
        if depth > max_depth {
            continue;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for item in rd.flatten() {
            let p = item.path();
            let is_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let Some(e) = entry_from(&p, is_dir) else { continue };
            if is_dir {
                if !e.is_symlink {
                    stack.push((p, depth + 1));
                }
            } else if let Some(size) = e.size {
                if size > 0 {
                    by_size.entry(size).or_default().push(e);
                }
            }
        }
    }

    // 2. Сравнение внутри групп по размеру.
    let mut groups = Vec::new();
    for (size, mut files) in by_size {
        if files.len() < 2 {
            continue;
        }
        // Быстрая проверка: байты начала.
        let mut by_head: HashMap<Vec<u8>, Vec<Entry>> = HashMap::new();
        for e in files.drain(..) {
            match read_slice(&e.path, 0, 64 * 1024) {
                Some(head) => by_head.entry(head).or_default().push(e),
                None => continue, // нечитаемый файл — пропускаем
            }
        }
        for (_, candidates) in by_head {
            if candidates.len() < 2 {
                continue;
            }
            // 3. Точная проверка: сравниваем содержимое целиком.
            let mut clusters: Vec<Vec<Entry>> = Vec::new();
            for e in candidates {
                let found = clusters
                    .iter_mut()
                    .find(|c| same_content(&c[0].path, &e.path, size));
                match found {
                    Some(c) => c.push(e),
                    None => clusters.push(vec![e]),
                }
            }
            for mut dup in clusters {
                if dup.len() > 1 {
                    dup.sort_by(|a, b| a.path.cmp(&b.path));
                    groups.push(DuplicateGroup { size, entries: dup });
                    if groups.len() >= limit {
                        return groups;
                    }
                }
            }
        }
    }
    groups
}

/// Совпадают ли два файла байт в байт. Нечитаемый файл дубликатом не считаем.
fn same_content(a: &str, b: &str, size: u64) -> bool {
    const BLOCK: u64 = 256 * 1024;
    let mut offset = 0;
    while offset < size {
        let len = BLOCK.min(size - offset);
        match (read_slice(a, offset, len), read_slice(b, offset, len)) {
            (Some(x), Some(y)) if x.len() as u64 == len && x == y => offset += len,
            _ => return false,
        }
    }
    true
}

/// Прочитать до `len` байт с отступа. `None` — файл недоступен.
fn read_slice(path: &str, offset: u64, len: u64) -> Option<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = fs::File::open(expand(path)).ok()?;
    f.seek(SeekFrom::Start(offset)).ok()?;
    let mut buf = vec![0u8; len as usize];
    let mut filled = 0;
    loop {
        let n = f.read(&mut buf[filled..]).ok()?;
        if n == 0 {
            break;
        }
        filled += n;
        if filled == buf.len() {
            break;
        }
    }
    buf.truncate(filled);
    Some(buf)
}

/// Развернуть `~` в пути (используется только read_slice, чтобы не тянуть
/// зависимость от lib.rs).
fn expand(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(path)
}

/// Unix-время сейчас (для фильтра «за последние N дней»).
pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}


#[cfg(test)]
mod list_cache_tests {
    use super::*;
    use std::fs;

    struct Sandbox(PathBuf);
    impl Sandbox {
        fn new() -> Self {
            // Имя должно быть уникальным ВНУТРИ процесса: тесты идут
            // параллельно, а SystemTime на macOS даёт двум потокам одинаковые
            // наносекунды. Совпадение означало, что Drop одного теста удаляет
            // каталог другого — отсюда плавающие пустые результаты в тестах
            // кэша (ловилось примерно в 1 прогоне из 20). Счётчик даёт
            // строгую уникальность внутри процесса, pid — между процессами.
            static COUNTER: std::sync::atomic::AtomicU64 =
                std::sync::atomic::AtomicU64::new(0);
            let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let d = std::env::temp_dir().join(format!(
                "kd-listcache-{}-{}-{}",
                std::process::id(),
                n,
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir_all(&d).unwrap();
            Self(d)
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixture(root: &Path) {
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("a.txt"), vec![0u8; 100]).unwrap();
        fs::write(root.join("sub/b.bin"), vec![0u8; 500]).unwrap();
    }

    #[test]
    fn песочницы_разных_тестов_не_совпадают_по_имени() {
        // Регресс: имя песочницы строится из pid + времени. На macOS два
        // параллельных потока получают одинаковые наносекунды, имена
        // совпадали, и Drop одного теста удалял каталог другого — отсюда
        // плавающие пустые результаты примерно в 1 прогоне из 20.
        let mut names = std::collections::HashSet::new();
        for _ in 0..50 {
            let sb = Sandbox::new();
            assert!(
                names.insert(sb.0.clone()),
                "песочницы совпали: {:?}",
                sb.0
            );
        }
    }

    #[test]
    fn list_cache_roundtrip_and_ttl() {
        let sb = Sandbox::new();
        let root = sb.0.join("data");
        fixture(&root);
        let cache = sb.0.clone();

        let first = largest_files_cached(&root, 10, false, Some(&cache));
        assert_eq!(first.len(), 2);
        // Второй вызов — из кэша: те же записи.
        let second = largest_files_cached(&root, 10, false, Some(&cache));
        assert_eq!(first, second);
        // Ключ с другими параметрами — отдельная запись.
        let hidden = largest_files_cached(&root, 10, true, Some(&cache));
        assert_eq!(hidden.len(), 2);

        let entries = read_list_cache_from(&cache);
        assert_eq!(entries.len(), 2);

        // Просроченная запись пересчитывается.
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
        let mut stale = entries.clone();
        for e in stale.values_mut() {
            e.cached_at = now - LIST_CACHE_TTL_SECS - 1;
        }
        write_list_cache_in(&cache, &stale).unwrap();
        let after = largest_files_cached(&root, 10, false, Some(&cache));
        assert_eq!(after.len(), 2);
        let reread = read_list_cache_from(&cache);
        assert!(reread.values().any(|e| now - e.cached_at < LIST_CACHE_TTL_SECS));
    }

    #[test]
    fn oldest_cache_uses_extra_in_key() {
        let sb = Sandbox::new();
        let root = sb.0.join("data");
        fixture(&root);
        let cache = sb.0.clone();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
        let old_files = oldest_large_files_cached(&root, 10, 0, now + 60, false, Some(&cache));
        assert!(!old_files.is_empty());
        // Другой cutoff — другой ключ, кэш не путает записи.
        let _ = oldest_large_files_cached(&root, 10, 0, now - 3_600, false, Some(&cache));
        assert_eq!(read_list_cache_from(&cache).len(), 2);
    }

    #[test]
    fn broken_cache_file_is_empty_cache() {
        let sb = Sandbox::new();
        fs::write(sb.0.join("list-cache.json"), "not json at all").unwrap();
        let root = sb.0.join("data");
        fixture(&root);
        let out = largest_files_cached(&root, 10, false, Some(&sb.0));
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn no_cache_dir_computes_directly() {
        let sb = Sandbox::new();
        let root = sb.0.join("data");
        fixture(&root);
        let out = largest_files_cached(&root, 10, false, None);
        assert_eq!(out.len(), 2);
    }
}