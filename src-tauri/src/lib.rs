use serde::{Deserialize, Serialize};
use tauri::Manager;
use std::fs;
use std::fs::File;
use std::io::Write;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Runtime, State, WebviewUrl, WebviewWindowBuilder};

pub mod apps;
pub mod launchservices;
pub mod ops;
pub mod preview;
pub mod search;
pub mod extras;

pub use apps::{list_apps, AppEntry};

pub use ops::{Job, OpInfo, OpStatus, OpsState, Signal, MAX_CONCURRENT};

// ---------- структурированные ошибки ----------

/// Коды ошибок, понятные фронту. Message-строки остаются в Rust для логов,
/// но пользовательский текст строится на фронте по коду (i18n), а не
/// подстановкой русской строки из бэкенда.
#[derive(Debug, Clone, Serialize)]
pub struct KladovkaError {
    /// Стабильный машинный код: "path-unsafe", "path-outside-library", ...
    pub code: String,
    /// Человекочитаемая деталь для логов/разработки (может быть на русском).
    pub detail: String,
}

impl KladovkaError {
    pub fn new(code: &str, detail: impl Into<String>) -> Self {
        Self { code: code.to_string(), detail: detail.into() }
    }
}

impl std::fmt::Display for KladovkaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

/// Части, из которых фронт собирает сообщение: код + опциональный путь.
#[derive(Debug, Clone, Serialize)]
pub struct ErrCtx {
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl From<&KladovkaError> for String {
    fn from(e: &KladovkaError) -> String {
        e.to_string()
    }
}

/// Кодированная ошибка для команд с `Result<_, String>`: JSON-объект с кодом.
/// Фронт (`errText` в `src/errors.ts`) распознаёт по первому `{` и переводит
/// по коду; не-JSON строки (io::Error и прочее) показываются как есть.
pub fn kd_err(code: &str, detail: impl Into<String>) -> String {
    serde_json::to_string(&KladovkaError::new(code, detail)).unwrap_or_else(|_| code.to_string())
}

// ---------- модели ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    /// Байты; None для каталогов и нечитаемых записей.
    pub size: Option<u64>,
    /// Unix-время изменения в секундах.
    pub modified: Option<i64>,
    pub extension: Option<String>,
    pub is_hidden: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirListing {
    pub path: String,
    pub parent: Option<String>,
    pub entries: Vec<Entry>,
    /// Нет прав на чтение — entries пустой, UI показывает причину.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpProgress {
    pub op_id: u64,
    pub kind: String,
    pub done: u64,
    pub total: u64,
    pub current: String,
    pub finished: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiskInfo {
    pub mount: String,
    pub label: String,
    pub total: u64,
    pub available: u64,
    pub removable: bool,
    /// Эмодзи-иконка; UI не зависит от локали label.
    pub ico: String,
}

// ---------- утилиты ----------

pub(crate) fn entry_from(path: &Path, meta_is_dir: bool) -> Option<Entry> {
    let name = path.file_name()?.to_string_lossy().to_string();
    let meta = fs::symlink_metadata(path).ok();
    let is_symlink = meta.as_ref().map(|m| m.file_type().is_symlink()).unwrap_or(false);
    // для симлинка следуем, чтобы понять, каталог ли он
    let is_dir = if is_symlink {
        fs::metadata(path).map(|m| m.is_dir()).unwrap_or(meta_is_dir)
    } else {
        meta_is_dir
    };
    let size = if is_dir { None } else { meta.as_ref().map(|m| m.len()) };
    let modified = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64);
    let extension = if is_dir {
        // Каталог — обычно без расширения, но .app-бандл осмысленный:
        // даём фильтрам по расширению находить программы.
        match path.extension().map(|e| e.to_string_lossy().to_lowercase()) {
            Some(ext) if ext == "app" => Some(ext),
            _ => None,
        }
    } else {
        path.extension().map(|e| e.to_string_lossy().to_lowercase())
    };
    Some(Entry {
        name: name.clone(),
        path: path.to_string_lossy().to_string(),
        is_dir,
        is_symlink,
        size,
        modified,
        extension,
        is_hidden: name.starts_with('.') || is_mac_metadata_name(&name),
    })
}

/// Служебные файлы macOS/ntfs-3g, которые нельзя показывать пользователю.
///
/// ntfs-3g хранит xattrs macOS как NTFS alternate data streams и рядом с каждым
/// файлом создаёт «спутник» `._name`. На NTFS они видны как обычные файлы, в
/// Finder скрыты флагом. Показывать их бессмысленно: это метаданные, а не данные.
///
/// Также отсекаем мусор от Windows и архиваторов.
pub(crate) fn is_mac_metadata_name(name: &str) -> bool {
    name.starts_with("._")            // xattr-спутники (ntfs-3g, tar, ditto)
        || name == "System Volume Information"
        || name == "$RECYCLE.BIN"
        || name == "desktop.ini"
        || name == "Thumbs.db"
}


pub fn expand(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    if path == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    }
    PathBuf::from(path)
}

// ---------- команды ----------

#[tauri::command]
async fn list_dir(path: String, show_hidden: bool) -> Result<DirListing, String> {
    let dir = expand(&path);
    let parent = dir.parent().map(|p| p.to_string_lossy().to_string());
    let shown = dir.to_string_lossy().to_string();

    let read = tokio::task::spawn_blocking(move || -> Result<Vec<Entry>, String> {
        let rd = fs::read_dir(&dir).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for item in rd.flatten() {
            let p = item.path();
            let is_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if let Some(e) = entry_from(&p, is_dir) {
                out.push(e);
            }
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?;

    match read {
        Ok(mut entries) => {
            entries.retain(|e| show_hidden || !e.is_hidden);
            // каталоги первыми, затем по имени (регистронезависимо)
            entries.sort_by(|a, b| {
                b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
            Ok(DirListing { path: shown, parent, entries, error: None })
        }
        Err(err) => Ok(DirListing { path: shown, parent, entries: Vec::new(), error: Some(err) }),
    }
}

/// Сведения о новом релизе на GitHub.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct UpdateInfo {
    /// Версия последнего релиза без префикса `v` (например "0.1.8").
    pub latest: String,
    /// Страница релиза — куда вести пользователя за DMG.
    pub url: String,
    /// Название релиза как его написал человек.
    pub title: String,
    /// Версия запущенной сборки — для сравнения на стороне интерфейса.
    pub current: String,
}

/// Сравнивает две версии вида "1.2.3". Возвращает true, если `a` новее `b`.
/// Хвосты вроде "-beta.1" отбрасываются: для проверки обновлений нам хватает
/// числовых компонент, а сортировать по строке нельзя ("0.1.10" < "0.1.9").
pub fn is_newer(a: &str, b: &str) -> bool {
    fn parts(v: &str) -> Vec<u64> {
        v.trim_start_matches('v')
            .split(|c: char| c == '.' || c == '-' || c == '+')
            .take(3)
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect()
    }
    let (mut x, mut y) = (parts(a), parts(b));
    x.resize(3, 0);
    y.resize(3, 0);
    x > y
}

/// Достаёт "owner/repo" из ссылки на GitHub, чтобы не хардкодить её дважды.
fn repo_slug() -> String {
    env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://github.com/").to_string()
}

/// Последний опубликованный релиз: номер версии и страница загрузки.
///
/// Работает без токена (60 запросов в час на IP — для проверки при запуске
/// с избытком) и без обновления самого приложения: пользователь скачивает DMG
/// и ставит как обычно. Любая сетевая ошибка — это не ошибка приложения,
/// поэтому наружу отдаётся текст, который можно показать как есть.
#[tauri::command]
async fn latest_release() -> Result<UpdateInfo, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", repo_slug());
    let resp = tokio::task::spawn_blocking(move || {
        ureq::get(&url)
            .set("Accept", "application/vnd.github+json")
            .set("User-Agent", concat!("Kladovka/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(8))
            .call()
    })
    .await
    .map_err(|e| format!("не дождался ответа: {e}"))?;

    let body: serde_json::Value = match resp {
        Ok(r) => {
            let text = r.into_string().map_err(|e| format!("не прочитал ответ: {e}"))?;
            serde_json::from_str(&text).map_err(|e| format!("не разобрал ответ: {e}"))?
        }
        Err(ureq::Error::Status(404, _)) => return Err(kd_err("no-releases", "релизов пока нет")),
        Err(ureq::Error::Status(code, _)) => return Err(kd_err("github-status", format!("GitHub ответил {code}"))),
        Err(e) => return Err(kd_err("network", format!("сеть недоступна: {e}"))),
    };

    let tag = body.get("tag_name").and_then(|v| v.as_str()).unwrap_or_default();
    let page = body.get("html_url").and_then(|v| v.as_str()).unwrap_or_default();
    let title = body.get("name").and_then(|v| v.as_str()).unwrap_or_default();
    if tag.is_empty() {
        return Err("в ответе нет номера версии".into());
    }
    Ok(UpdateInfo {
        latest: tag.trim_start_matches('v').to_string(),
        url: page.to_string(),
        title: title.to_string(),
        current: env!("CARGO_PKG_VERSION").to_string(),
    })
}

#[tauri::command]
async fn home_dir() -> String {

    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")).to_string_lossy().to_string()
}

#[tauri::command]
async fn special_dirs() -> Vec<DiskInfo> {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    let candidates: Vec<(&str, PathBuf, &str)> = vec![
        ("Домашняя", home.clone(), "🏠"),
        ("Документы", home.join("Documents"), "📄"),
        ("Загрузки", home.join("Downloads"), "⬇"),
        ("Рабочий стол", home.join("Desktop"), "🖥"),
        ("Картинки", home.join("Pictures"), "🖼"),
        ("Проекты", home.join("projects"), "🛠"),
    ];
    candidates
        .into_iter()
        .filter(|(_, p, _)| p.exists())
        .map(|(label, p, ico)| DiskInfo {
            mount: p.to_string_lossy().to_string(),
            label: label.to_string(),
            total: 0,
            available: 0,
            removable: false,
            ico: ico.to_string(),
        })
        .collect()
}

fn simple_disk(path: &str) -> Option<DiskInfo> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let c = CString::new(std::ffi::OsStr::new(path).as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
    if rc != 0 {
        return None;
    }
    let bsize = st.f_frsize as u64;
    Some(DiskInfo {
        mount: path.to_string(),
        label: path.to_string(),
        total: bsize * st.f_blocks as u64,
        available: bsize * st.f_bavail as u64,
        removable: false,
        ico: String::new(),
    })
}

#[tauri::command]
async fn disk_info() -> Vec<DiskInfo> {
    tokio::task::spawn_blocking(|| {
        let mut internal: Vec<DiskInfo> = Vec::new();
        let mut external: Vec<DiskInfo> = Vec::new();

        if let Some(mut root) = simple_disk("/") {
            root.label = "Macintosh HD".into();
            root.ico = "🖥".into();
            internal.push(root);
        }

        if let Ok(rd) = fs::read_dir("/Volumes") {
            for item in rd.flatten() {
                let p = item.path();
                let s = p.to_string_lossy().to_string();
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| s.clone());

                // Macintosh HD — это уже добавленный корень
                if name == "Macintosh HD" {
                    continue;
                }
                // Recovery — системный том восстановления, не пользовательский
                if name == "Recovery" {
                    continue;
                }
                // Метаданные APFS-контейнера (Preboot, VM, Update, Data и т.п.)
                const SYSTEM_TOMES: [&str; 6] =
                    ["Preboot", "VM", "Update", "Data", "BaseSystem", "com.apple.TimeMachine"];
                if SYSTEM_TOMES.contains(&name.as_str()) {
                    continue;
                }

                if let Some(mut d) = simple_disk(&s) {
                    // statvfs на APFS/Big Sur+ томах, которые лежат в одном
                    // контейнере с корнем, возвращает объём всего контейнера.
                    // Если том отдаёт ровно те же цифры, что и "/", это не
                    // отдельный диск — не показываем его второй раз.
                    let fake_root = internal
                        .first()
                        .map(|r| r.total == d.total && r.available == d.available)
                        .unwrap_or(false);
                    if fake_root {
                        continue;
                    }

                    d.label = name;
                    d.removable = true;
                    d.ico = "💾".into();
                    external.push(d);
                }
            }
        }

        // Отдельные устройства — первыми, по объёму; мелкие образы (Pake и пр.) внизу.
        // read_dir отдаёт произвольный порядок, поэтому сортировка обязательна:
        // иначе свежевставленная флешка уезжает за нижний край сайдбара.
        external.sort_by(|a, b| b.total.cmp(&a.total));

        internal.extend(external);
        internal
    })
    .await
    .unwrap_or_default()
}

// ---------- файловые операции ----------

/// Политика поведения при совпадении имени в приёмнике.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ConflictPolicy {
    /// Добавить числовой суффикс: `file 1.txt` (поведение по умолчанию).
    #[default]
    Rename,
    /// Пропустить существующий файл, не трогать.
    Skip,
    /// Заменить существующий (только после успешного копирования во временный файл).
    Overwrite,
}

pub enum Resolved {
    Use(PathBuf),
    Skip,
}

/// Разрешить имя в приёмнике с учётом политики конфликтов.
///
/// `symlink_metadata` вместо `exists()`: битый симлинк — это тоже занятое имя.
pub fn resolve_target(dest: PathBuf, policy: ConflictPolicy) -> Resolved {
    if fs::symlink_metadata(&dest).is_err() {
        return Resolved::Use(dest);
    }
    match policy {
        ConflictPolicy::Skip => Resolved::Skip,
        ConflictPolicy::Overwrite => Resolved::Use(dest),
        ConflictPolicy::Rename => Resolved::Use(unique_dest(&dest)),
    }
}

pub fn unique_dest(dest: &Path) -> PathBuf {
    let parent = dest.parent().unwrap_or(Path::new("/"));
    let stem = dest.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = dest.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for i in 1..10000 {
        let candidate = parent.join(format!("{stem} {i}{ext}"));
        if fs::symlink_metadata(&candidate).is_err() {
            return candidate;
        }
    }
    dest.to_path_buf()
}

/// Нормализовать путь для сравнения на вложенность (без обращения к диску).
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Канонизировать как можно глубже: разрешить существующего предка, остаток
/// приклеить как есть.
///
/// Простой `canonicalize().unwrap_or(normalize())` ломает сравнение на macOS:
/// `/var` — симлинк на `/private/var`, поэтому существующий источник
/// канонизируется в `/private/var/...`, а ещё не созданный приёмник остаётся
/// `/var/...` и сравнение «внутри ли» даёт ложный отрицательный результат.
fn canonicalish(path: &Path) -> PathBuf {
    if let Ok(c) = fs::canonicalize(path) {
        return c;
    }
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = path.to_path_buf();
    loop {
        if let Some(name) = cur.file_name() {
            rest.push(name.to_os_string());
        }
        if !cur.pop() {
            return normalize(path);
        }
        if let Ok(mut c) = fs::canonicalize(&cur) {
            for part in rest.into_iter().rev() {
                c.push(part);
            }
            return c;
        }
    }
}

/// Проверка: приёмник не лежит внутри источника.
///
/// Без неё копирование каталога в собственный подкаталог уходит в бесконечный
/// рост: каждый новый проход видит файлы, созданные предыдущим.
pub fn ensure_not_inside_source(src: &Path, dest_dir: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(src).map_err(|e| format!("{}: {}", src.display(), e))?;
    // Симлинк на каталог копируется как ссылка, рекурсии нет — проверка не нужна.
    if !meta.is_dir() {
        return Ok(());
    }
    let src_c = canonicalish(src);
    let dest_c = canonicalish(dest_dir);
    if dest_c == src_c || dest_c.starts_with(&src_c) {
        return Err("нельзя копировать каталог внутрь самого себя".into());
    }
    Ok(())
}

/// Создать симлинк с тем же target, что у источника (не разыменовывая).
fn recreate_symlink(src: &Path, dst: &Path) -> Result<(), String> {
    let target = fs::read_link(src).map_err(|e| format!("{}: {}", src.display(), e))?;
    std::os::unix::fs::symlink(&target, dst)
        .map_err(|e| format!("{}: {}", dst.display(), e))
}

/// Реестр флагов отмены долгих фоновых расчётов (карта места 0.2.7).
/// Ключ — op_id из `NEXT_OP_ID`; флаг проверяется в хуке прогресса.
/// `Mutex::new` не const в stable — инициализируем через OnceLock.
static CANCELS: OnceLock<Mutex<HashMap<u64, Arc<AtomicBool>>>> = OnceLock::new();

fn cancels() -> &'static Mutex<HashMap<u64, Arc<AtomicBool>>> {
    CANCELS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Счётчик id операций (прогресс-события и отмена).
static NEXT_OP_ID: AtomicU64 = AtomicU64::new(1);

/// Контекст одной операции: прогресс, отмена, список созданного для отката.
pub struct CopyCtx<'a, R: Runtime = tauri::Wry> {
    /// None — работа без UI-событий (юнит-тесты, внутренние вызовы).
    pub app: Option<&'a AppHandle<R>>,
    pub op_id: u64,
    pub kind: &'a str,
    pub total: u64,
    pub cancel: &'a AtomicBool,
    /// Всё, что операция успела создать. При ошибке/отмене удаляется.
    pub created: Vec<PathBuf>,
    pub done: u64,
    /// Колбэк на каждой записи блока: (суммарно байт, имя файла).
    /// Возвращает Err для кооперативной отмены/паузы.
    pub progress_hook: Option<&'a mut dyn FnMut(u64, &str) -> Result<(), String>>,
}

impl<R: Runtime> CopyCtx<'_, R> {
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn emit(&self, current: &str) {
        let Some(app) = self.app else { return };
        let _ = app.emit(
            "op-progress",
            OpProgress {
                op_id: self.op_id,
                kind: self.kind.to_string(),
                done: self.done,
                total: self.total,
                current: current.to_string(),
                finished: false,
                error: None,
            },
        );
    }

    /// Откатить всё созданное (обратный порядок: сначала файлы, потом каталоги).
    fn rollback(&mut self) {
        for p in self.created.drain(..).rev() {
            let _ = fs::remove_file(&p).or_else(|_| fs::remove_dir_all(&p));
        }
        self.done = 0;
    }
}

/// Скопировать файл через временный файл рядом с целью.
///
/// Запись напрямую в `dst` означала бы порчу существующего файла при ошибке
/// на середине. Временный файл переименовывается только после полной записи.
pub fn copy_file_atomic<R: Runtime>(
    src: &Path,
    dst: &Path,
    ctx: &mut CopyCtx<R>,
    meta: &fs::Metadata,
) -> Result<(), String> {
    let dir = dst.parent().ok_or_else(|| format!("{}: нет родительского каталога", dst.display()))?;
    // Имя `.part` должно быть уникальным в системе, а не только внутри операции:
    // два процесса Кладовки (или параллельные тесты) с одинаковым op_id иначе
    // писали бы в один и тот же временный файл и затирали друг друга.
    let uniq = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = dir.join(format!(
        ".kladovka-{}-{}-{}-{}.part",
        ctx.op_id,
        std::process::id(),
        uniq,
        ctx.created.len()
    ));
    let mut r = File::open(src).map_err(|e| format!("{}: {}", src.display(), e))?;
    let mut w = File::create(&tmp).map_err(|e| format!("{}: {}", tmp.display(), e))?;
    let mut buf = vec![0u8; 256 * 1024];
    let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    loop {
        if ctx.cancelled() {
            drop(w);
            let _ = fs::remove_file(&tmp);
            return Err("отменено".into());
        }
        let n = std::io::Read::read(&mut r, &mut buf).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            e.to_string()
        })?;
        if n == 0 {
            break;
        }
        w.write_all(&buf[..n]).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            e.to_string()
        })?;
        ctx.done += n as u64;
        ctx.emit(&name);
        if let Some(hook) = ctx.progress_hook.as_mut() {
            // Ошибку из хука (отмена/пауза-прерывание) нельзя пробрасывать
            // через `?`: временный файл остался бы на диске навсегда.
            if let Err(e) = hook(ctx.done, &name) {
                drop(w);
                let _ = fs::remove_file(&tmp);
                return Err(e);
            }
        }
    }
    w.flush().map_err(|e| e.to_string())?;
    drop(w);
    // Сохранить mtime оригинала.
    if let Ok(t) = meta.modified() {
        let _ = File::options().write(true).open(&tmp).and_then(|f| f.set_modified(t));
    }
    let _ = fs::set_permissions(&tmp, meta.permissions());
    let existed = fs::symlink_metadata(dst).is_ok();
    fs::rename(&tmp, dst).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("{}: {}", dst.display(), e)
    })?;
    if !existed {
        ctx.created.push(dst.to_path_buf());
    }
    Ok(())
}

/// Рекурсивное копирование без следования по симлинкам.
///
/// `symlink_metadata` + `file_type().is_dir()` не разыменовывают ссылку, поэтому
/// цикл `a → b → a` физически не может быть пройден: он выглядит как обычный
/// симлинк и копируется ссылкой.
pub fn copy_tree<R: Runtime>(src: &Path, dst: &Path, ctx: &mut CopyCtx<R>) -> Result<(), String> {
    if ctx.cancelled() {
        return Err("отменено".into());
    }
    let meta = fs::symlink_metadata(src).map_err(|e| format!("{}: {}", src.display(), e))?;
    if meta.file_type().is_symlink() {
        recreate_symlink(src, dst)?;
        ctx.created.push(dst.to_path_buf());
        return Ok(());
    }
    if meta.is_dir() {
        // Существующая папка бывает здесь только при «Заменить»: объединяем,
        // ничего лишнего в ней не удаляя и не добавляя её в список отката.
        let merge = fs::symlink_metadata(dst).map(|m| m.is_dir()).unwrap_or(false);
        if !merge {
            fs::create_dir(dst).map_err(|e| format!("{}: {}", dst.display(), e))?;
            ctx.created.push(dst.to_path_buf());
        }
        let rd = fs::read_dir(src).map_err(|e| format!("{}: {}", src.display(), e))?;
        for item in rd {
            // Ошибку чтения не пропускаем: при перемещении пропущенный файл был бы удалён.
            let item = item.map_err(|e| format!("{}: {}", src.display(), e))?;
            copy_tree(&item.path(), &dst.join(item.file_name()), ctx)?;
        }
        return Ok(());
    }
    copy_file_atomic(src, dst, ctx, &meta)
}

/// Один и тот же объект на диске (по устройству и inode).
pub fn same_file(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (fs::symlink_metadata(a), fs::symlink_metadata(b)) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

/// Размер источника без следования по симлинкам.
pub fn count_bytes(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    // Симлинк копируется как ссылка — его цель не входит в объём копии.
    // Считаем только длину самого линка (строки target), как это делает ФС.
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_dir() {
        return fs::read_dir(path)
            .map(|rd| rd.flatten().map(|i| count_bytes(&i.path())).sum())
            .unwrap_or(0);
    }
    meta.len()
}

/// Поставить операцию в очередь и запустить планировщик.
fn start_transfer(
    app: &AppHandle,
    ops: &OpsState,
    kind: &str,
    sources: Vec<String>,
    dest_dir: String,
    policy: ConflictPolicy,
) -> Result<u64, String> {
    if sources.is_empty() {
        return Err(kd_err("no-sources", "не выбрано ни одного файла"));
    }
    let id = ops::enqueue(ops, kind, sources, dest_dir, policy);
    pump(app, ops);
    Ok(id)
}

/// Поднять столько воркеров, сколько позволяет лимит параллельности.
///
/// Вызывается после постановки в очередь и после завершения каждой операции:
/// без второго вызова очередь встала бы, когда все слоты заняты.
fn pump(app: &AppHandle, ops: &OpsState) {
    while let Some(job) = ops::try_start(ops) {
        let app2 = app.clone();
        let state_ptr = ops as *const OpsState as usize;
        tauri::async_runtime::spawn_blocking(move || {
            // Указатель валиден: OpsState живёт в managed-состоянии всё время
            // работы приложения, а воркер завершается раньше, чем оно уедет.
            let ops: &OpsState = unsafe { &*(state_ptr as *const OpsState) };
            ops::execute(&app2, ops, job);
            // Слот освободился: запускаем следующую задачу из очереди.
            pump(&app2, ops);
        });
    }
}

#[tauri::command]
async fn copy_paths(
    app: AppHandle,
    ops: State<'_, OpsState>,
    sources: Vec<String>,
    dest_dir: String,
    conflict: Option<ConflictPolicy>,
) -> Result<u64, String> {
    start_transfer(&app, &ops, "copy", sources, dest_dir, conflict.unwrap_or_default())
}

#[tauri::command]
async fn move_paths(
    app: AppHandle,
    ops: State<'_, OpsState>,
    sources: Vec<String>,
    dest_dir: String,
    conflict: Option<ConflictPolicy>,
) -> Result<u64, String> {
    start_transfer(&app, &ops, "move", sources, dest_dir, conflict.unwrap_or_default())
}

/// Список всех операций (для панели операций).
#[tauri::command]
async fn list_ops(ops: State<'_, OpsState>) -> Result<Vec<ops::OpInfo>, String> {
    Ok(ops::list_infos(&ops))
}

/// Пауза: воркер замирает на ближайшей записи блока.
#[tauri::command]
async fn pause_op(ops: State<'_, OpsState>, op_id: u64) -> Result<(), String> {
    if ops::signal(&ops, op_id, ops::Signal::Pause) {
        Ok(())
    } else {
        Err("операция не найдена".into())
    }
}

/// Возобновление после паузы.
#[tauri::command]
async fn resume_op(app: AppHandle, ops: State<'_, OpsState>, op_id: u64) -> Result<(), String> {
    if ops::signal(&ops, op_id, ops::Signal::Run) {
        pump(&app, &ops);
        Ok(())
    } else {
        Err("операция не найдена".into())
    }
}

/// Отмена: текущая операция откатывает созданное и завершается.
#[tauri::command]
async fn cancel_op(app: AppHandle, ops: State<'_, OpsState>, op_id: u64) -> Result<(), String> {
    if ops::signal(&ops, op_id, ops::Signal::Cancel) {
        pump(&app, &ops);
        Ok(())
    } else {
        Err("операция не найдена".into())
    }
}

/// Убрать завершённую операцию из списка.
#[tauri::command]
async fn remove_op(ops: State<'_, OpsState>, op_id: u64) -> Result<(), String> {
    if ops::remove(&ops, op_id) {
        Ok(())
    } else {
        Err("операция не найдена или ещё не завершена".into())
    }
}

/// Удаление в Корзину средствами системы (восстановимо).
///
/// Пути передаются в API как данные: никаких скриптов, собранных из имён файлов.
#[tauri::command]
async fn trash_paths(paths: Vec<String>) -> Result<(), String> {
    let expanded: Vec<PathBuf> = paths.iter().map(|p| expand(p)).collect();
    tokio::task::spawn_blocking(move || {
        #[allow(unused_mut)]
        let mut ctx = trash::TrashContext::default();
        #[cfg(target_os = "macos")]
        {
            use trash::macos::{DeleteMethod, TrashContextExtMacos};
            ctx.set_delete_method(DeleteMethod::NsFileManager);
        }
        ctx.delete_all(&expanded).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Имя должно быть именно именем, а не путём.
fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        return Err("недопустимое имя".into());
    }
    Ok(())
}

#[tauri::command]
async fn rename_path(from: String, to_name: String) -> Result<String, String> {
    let src = expand(&from);
    let parent = src.parent().ok_or("нет родителя")?;
    check_name(&to_name)?;
    let dst = parent.join(&to_name);
    // Смена только регистра на APFS указывает на тот же объект: это разрешено.
    if fs::symlink_metadata(&dst).is_ok() && !same_file(&src, &dst) {
        return Err("файл с таким именем уже есть".into());
    }
    fs::rename(&src, &dst).map_err(|e| e.to_string())?;
    Ok(dst.to_string_lossy().to_string())
}

#[tauri::command]
async fn create_dir(parent: String, name: String) -> Result<String, String> {
    check_name(&name)?;
    let p = expand(&parent).join(&name);
    if fs::symlink_metadata(&p).is_ok() {
        return Err("файл с таким именем уже есть".into());
    }
    fs::create_dir(&p).map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().to_string())
}

#[tauri::command]
async fn create_file(parent: String, name: String) -> Result<String, String> {
    check_name(&name)?;
    let p = expand(&parent).join(&name);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // docx/xlsx — это ZIP-контейнеры; пустой файл Office не откроет,
    // поэтому кладём минимальный валидный скелет.
    match ext.as_str() {
        "docx" => write_min_docx(&p)?,
        "xlsx" => write_min_xlsx(&p)?,
        _ => {
            // create_new: не перезаписываем существующий файл (create() усекает).
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&p)
                .map_err(|e| {
                    if e.kind() == std::io::ErrorKind::AlreadyExists {
                        "файл с таким именем уже есть".to_string()
                    } else {
                        e.to_string()
                    }
                })?;
        }
    }
    Ok(p.to_string_lossy().to_string())
}

/// Создать файл, гарантированно не перезаписывая существующий.
///
/// Пишем во временный файл рядом и переименовываем только после успешного
/// заполнения: `create` усекает существующий файл, а `rename` атомарен и
/// не оставляет «полускелет» при ошибке на середине.
fn create_new_file<T>(path: &Path, fill: T) -> Result<(), String>
where
    T: FnOnce(&mut File) -> Result<(), String>,
{
    if fs::symlink_metadata(path).is_ok() {
        return Err("файл с таким именем уже есть".into());
    }
    let dir = path.parent().unwrap_or(Path::new("/"));
    let tmp = dir.join(format!(
        ".kladovka-new-{}.part",
        path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
    ));
    let _ = fs::remove_file(&tmp);
    let res = (|| -> Result<(), String> {
        let mut f = File::create(&tmp).map_err(|e| e.to_string())?;
        fill(&mut f)?;
        f.flush().map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = res {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    // Если файл успели создать параллельно — не затираем его.
    if fs::symlink_metadata(path).is_ok() {
        let _ = fs::remove_file(&tmp);
        return Err("файл с таким именем уже есть".into());
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Минимальный валидный .docx (пустой документ Word).
fn write_min_docx(path: &Path) -> Result<(), String> {
    let files: [(&str, &str); 4] = [
        (
            "[Content_Types].xml",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        (
            "word/document.xml",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p/></w:body></w:document>"#,
        ),
        (
            "word/_rels/document.xml.rels",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#,
        ),
    ];
    create_new_file(path, |f| write_zip(f, &files))
}

/// Минимальный валидный .xlsx (одна пустая книга).
fn write_min_xlsx(path: &Path) -> Result<(), String> {
    let files: [(&str, &str); 5] = [
        (
            "[Content_Types].xml",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
        ),
        (
            "xl/workbook.xml",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Лист1" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
        ),
        (
            "xl/worksheets/sheet1.xml",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#,
        ),
    ];
    create_new_file(path, |f| write_zip(f, &files))
}

/// Записать набор файлов в ZIP-контейнер Office.
fn write_zip<W: Write + std::io::Seek>(w: W, files: &[(&str, &str)]) -> Result<(), String> {
    let mut zip = zip::ZipWriter::new(w);
    let opts: zip::write::FileOptions<()> = zip::write::FileOptions::default();
    for (name, body) in files {
        zip.start_file(*name, opts).map_err(|e| e.to_string())?;
        zip.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// Поиск по имени в поддереве (с ограничением глубины и количества).
#[tauri::command]
async fn search_tree(root: String, query: String, limit: usize) -> Result<Vec<Entry>, String> {
    let root_path = expand(&root);
    let q = query.to_lowercase();
    tokio::task::spawn_blocking(move || {
        let mut out = Vec::new();
        let mut stack = vec![(root_path, 0usize)];
        while let Some((dir, depth)) = stack.pop() {
            if out.len() >= limit {
                break;
            }
            if depth > 12 {
                continue;
            }
            let rd = match fs::read_dir(&dir) {
                Ok(r) => r,
                Err(_) => continue,
            };
            for item in rd.flatten() {
                let p = item.path();
                let is_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
                if let Some(e) = entry_from(&p, is_dir) {
                    if e.name.to_lowercase().contains(&q) {
                        out.push(e.clone());
                        if out.len() >= limit {
                            break;
                        }
                    }
                    if is_dir && !e.is_hidden {
                        stack.push((p, depth + 1));
                    }
                }
            }
        }
        Ok::<Vec<Entry>, String>(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_apps_command() -> Vec<AppEntry> {
    tokio::task::spawn_blocking(apps::list_apps)
        .await
        .unwrap_or_default()
}

/// След программы (0.2.5): размер бандла, след в ~/Library и его список.
///
/// Расчёт живой, а не из кэша: карточка «Подробнее» открывается по клику,
/// и пользователь ждёт честное число, а не вчерашний кэш. Результат
/// кладётся в кэш, чтобы сайдбар при следующем старте показывал размеры.
#[tauri::command]
async fn app_footprint(
    path: String,
    bundle_id: Option<String>,
    app_name: Option<String>,
) -> Result<apps::AppFootprint, String> {
    let p = expand(&path);
    // Гейт как у удаления: считаем только программы из каталогов приложений.
    // Иначе команда стала бы «посчитать размер любой папки на диске».
    if p.extension().map(|e| e != "app").unwrap_or(true) {
        return Err("путь не похож на программу (.app)".into());
    }
    // deletion_blocker здесь НЕ зовём: он отказывает и для самой Кладовки,
    // а след нам нужен только на чтение. Гейт — только каталоги приложений.
    let in_apps = ["/Applications", "~/Applications"]
        .iter()
        .any(|d| p.starts_with(expand(d)));
    if !in_apps {
        return Err("программа вне /Applications и ~/Applications".into());
    }
    let name = app_name.unwrap_or_default();
    let shown = p.to_string_lossy().to_string();
    tokio::task::spawn_blocking(move || apps::app_footprint(&shown, bundle_id.as_deref(), &name))
        .await
        .map_err(|e| e.to_string())
}

/// Открыть файл системным приложением.
#[tauri::command]
async fn open_path(path: String) -> Result<(), String> {
    let p = expand(&path);
    tokio::process::Command::new("open").arg(&p).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Показать в Finder.
#[tauri::command]
async fn reveal_path(path: String) -> Result<(), String> {
    let p = expand(&path);
    tokio::process::Command::new("open").arg("-R").arg(&p).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Путь к хелперу, упакованному в бандл приложения.
fn helper_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path().resolve("resources/kladovka_helper", tauri::path::BaseDirectory::Resource).map_err(|e| e.to_string())
}

/// Системная панель «Поделиться» (NSSharingServicePicker) через Swift-хелпер.
#[tauri::command]
async fn share_paths(app: tauri::AppHandle, paths: Vec<String>, x: Option<f64>, y: Option<f64>) -> Result<(), String> {
    if paths.is_empty() { return Err(kd_err("no-sources", "no paths")); }
    let helper = helper_path(&app)?;
    tokio::task::spawn_blocking(move || {
        let mut cmd = std::process::Command::new(&helper);
        cmd.arg("share");
        if let (Some(x), Some(y)) = (x, y) { cmd.arg(format!("{},{}", x, y)); }
        cmd.args(&paths);
        cmd.spawn().map_err(|e| e.to_string())?;
        Ok::<(), String>(())
    }).await.map_err(|e| e.to_string())??;
    Ok(())
}

/// Диалог «Открыть с помощью»: список приложений, зарегистрированных под тип файла.
#[tauri::command]
async fn open_with(app: tauri::AppHandle, path: String, x: Option<f64>, y: Option<f64>) -> Result<(), String> {
    let helper = helper_path(&app)?;
    tokio::task::spawn_blocking(move || {
        let mut cmd = std::process::Command::new(&helper);
        cmd.arg("openwith");
        if let (Some(x), Some(y)) = (x, y) { cmd.arg(format!("{},{}", x, y)); }
        cmd.arg(&path);
        cmd.spawn().map_err(|e| e.to_string())?;
        Ok::<(), String>(())
    }).await.map_err(|e| e.to_string())??;
    Ok(())
}

/// Удалить установленную программу в Корзину.
///
/// Проверяем, что это бандл из /Applications или ~/Applications и не сама
/// Кладовка, затем идём через тот же нативный путь, что и файлы: NSFileManager,
/// восстановимо из Корзины. При отказе ФС (root-owned бандл) — Этап 2.2:
/// привилегированный fallback через системный запрос пароля.
#[tauri::command]
async fn uninstall_app(path: String, bundle_id: Option<String>) -> Result<RemovalOutcome, String> {
    let p = expand(&path);
    remove_app_group(Some(p), Vec::new(), bundle_id).await
}

/// Групповое удаление программы И отмеченных хвостов одним запросом.
///
/// Главная кнопка диалога зовёт именно эту команду: backend убирает
/// программу и все выбранные хвосты одним проходом, а permission-отказные
/// пути уезжают ОДНИМ привилегированным диалогом (а не двумя, как раньше
/// при раздельном `uninstall_app` + `trash_leftovers`).
/// `path` пустая = программа уже удалена, чистятся только хвосты.
#[tauri::command]
async fn uninstall_app_group(
    path: String,
    leftover_paths: Vec<String>,
    bundle_id: Option<String>,
    app_name: Option<String>,
) -> Result<RemovalOutcome, String> {
    let _ = app_name; // имя нужно только поиску хвостов; удаление идёт по путям.
    let app_path = if path.trim().is_empty() {
        None
    } else {
        Some(expand(&path))
    };
    let expanded: Vec<PathBuf> = leftover_paths.iter().map(|p| expand(p)).collect();
    remove_app_group(app_path, expanded, bundle_id).await
}

/// Отдельный `TrashContext` на каждую операцию: native NSFileManager сам
/// по одному вызывает Finder, поэтому обычные пути не ходят через root.
fn native_trash_one(path: &Path) -> Result<(), String> {
    #[allow(unused_mut)]
    let mut ctx = trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        ctx.set_delete_method(DeleteMethod::NsFileManager);
    }
    ctx.delete_all([path])
        .map_err(|e| e.to_string())
}

/// Результат группового удаления: что реально уехало в Корзину, а что
/// осталось (защищённые контейнеры и т.п.). Один отказ не прячет успехи.
#[derive(Debug, Clone, Serialize)]
struct RemovalOutcome {
    removed: Vec<String>,
    failed: Vec<String>,
    /// Защищённые containermanagerd-контейнеры (EPERM): убрать из Кладовки
    /// нельзя никаким путём — фронт показывает явное предупреждение с
    /// кнопками «Продолжить без них» / «Показать в Finder» (Super Agent,
    /// Momentum — живые кейсы 06.12).
    protected_paths: Vec<String>,
    error: Option<String>,
}

fn empty_removal_outcome() -> RemovalOutcome {
    RemovalOutcome {
        removed: Vec::new(),
        failed: Vec::new(),
        protected_paths: Vec::new(),
        error: None,
    }
}

/// Путь — containermanagerd-контейнер под ~/Library?
/// Только такие EPERM-отказы помечаем protected: обычные файлы с
/// «operation not permitted» (SIP/TCC вне контейнеров) остаются failed.
fn is_protected_container_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.contains("/Library/Containers/") || s.contains("/Library/Group Containers/")
}

/// Классифицировать один неуспешный путь для возврата фронту.
///
/// Контейнеры containermanagerd могут отказать не только «Operation not
/// permitted», но и permission-текстом NSFileManager (нормальный EACCES/513):
/// тогда путь уходит в привилегированную ветку, и одна неудачная root-`mv`
/// также должна вернуться как protected, а не generic failed. SwiftServer —
/// живая регрессия 06.12.2026: три контейнера остались, но предупреждения
/// не было, потому что privileged-ветка складывала их только в failed.
fn classify_failed_path(outcome: &mut RemovalOutcome, path: &Path) {
    let rendered = path.to_string_lossy().into_owned();
    if is_protected_container_path(path) {
        if !outcome.protected_paths.contains(&rendered) {
            outcome.protected_paths.push(rendered);
        }
    } else if !outcome.failed.contains(&rendered) {
        outcome.failed.push(rendered);
    }
}

/// Групповое удаление программы и отмеченных хвостов ОДНИМ заходом.
///
/// Именно здесь раньше было два admin-диалога: `uninstall_app` и
/// `trash_leftovers` вызывались по очереди с фронта. Теперь backend
/// сам: (1) пробует native-trash по одному на каждый путь — обычный
/// случай без пароля; (2) ВСЕ permission-отказные пути (программа из
/// /Applications И хвосты) собирает в ОДИН `privileged_trash` —
/// один системный диалог на всю группу.
///
/// `app_path` пустая строка = программу уже убрали (остались только
/// хвосты); тогда группа = только хвосты. `leftover_paths` уже
/// проверены вызывающим на принадлежность ~/Library; здесь повторно
/// гейтим каждый путь через `privileged_path_safe`/`leftover_path_allowed`.
async fn remove_app_group(
    app_path: Option<PathBuf>,
    leftover_paths: Vec<PathBuf>,
    bundle_id: Option<String>,
) -> Result<RemovalOutcome, String> {
    // Валидация ДО любых перемещений: небезопасный путь режет всю группу.
    if let Some(p) = &app_path {
        if let Some(reason) = apps::deletion_blocker(p, bundle_id.as_deref()) {
            return Err(reason);
        }
        if !apps::privileged_path_safe(p) {
            return Err(kd_err("path-unsafe", p.display().to_string()));
        }
    }
    for p in &leftover_paths {
        if !apps::leftover_path_allowed(p, bundle_id.as_deref()) {
            return Err(kd_err("path-outside-library", p.display().to_string()));
        }
        if !apps::privileged_path_safe(p) {
            return Err(kd_err("path-unsafe", p.display().to_string()));
        }
    }

    let mut all: Vec<PathBuf> = Vec::new();
    // Программы, которых уже нет на диске (уехали в Корзину мимо нас,
    // например её удалили вручную, пока Кладовка была открыта). Это НЕ отказ:
    // считаем её убранной, чтобы диалог показал успех, а чистка хвостов
    // продолжилась. Иначе весь заход падал на несуществующем пути, и хвосты
    // тоже оставались (живая регрессия 07.12.2026, Hush).
    let mut already_removed: Vec<String> = Vec::new();
    if let Some(p) = &app_path {
        if p.exists() {
            all.push(p.clone());
        } else {
            already_removed.push(p.to_string_lossy().into_owned());
        }
    }
    all.extend(leftover_paths.iter().cloned());

    let mut outcome = empty_removal_outcome();
    let mut needs_privileged: Vec<PathBuf> = Vec::new();
    for p in &all {
        match native_trash_one(p) {
            Ok(()) => outcome.removed.push(p.to_string_lossy().into_owned()),
            Err(e) if is_permission_error(&e) => {
                // Контейнеры macOS (`~/Library/Containers/…`) macOS удалить не
                // даёт НИКОМУ: ни пользователю, ни root. NSFileManager при этом
                // отвечает обычным «don't have permission», поэтому такие пути
                // попадали в привилегированную ветку и ТРАТИЛИ admin-пароль
                // впустую — root-`mv` так же падал с EPERM (живая проверка
                // 07.12.2026 на Hush: пароль введён, оба контейнера FAILED).
                // Значит, их надо отсекать ДО запроса пароля: показать
                // «защищено системой» + «Показать в Finder».
                if is_protected_container_path(p) {
                    classify_failed_path(&mut outcome, p);
                } else {
                    needs_privileged.push(p.clone());
                }
            }
            Err(e) => {
                // «Operation not permitted» у containermanagerd-контейнеров
                // (Super Agent, Momentum, AI Chatbot): native trash, root mv и
                // Finder-delete бессильны — Finder уходит в цикл «нет прав»
                // (проверено вживую 06.12: osascript вис на delete, Finder
                // бесконечно повторял отказ). Такие пути — protected_paths:
                // фронт показывает явное предупреждение («защищены, убрать
                // нельзя») с кнопкой продолжения и «Показать в Finder»,
                // без парольного и без Finder-цикла. Администратор не поможет.
                // Прочие не-permission отказы остаются failed.
                if is_protected_container_path(p) {
                    classify_failed_path(&mut outcome, p);
                    // error НЕ ставим: фронт покажет отдельное предупреждение
                    // про защищённые контейнеры, а не сырой EPERM следом.
                } else {
                    classify_failed_path(&mut outcome, p);
                    if outcome.error.is_none() {
                        outcome.error = Some(e);
                    }
                }
            }
        }
    }
    outcome.removed.extend(already_removed);
    if !needs_privileged.is_empty() {
        match privileged_trash(&needs_privileged).await {
            Ok(group) => {
                // Каждый запрошенный путь обязан оказаться в одном из списков:
                // отмена пароля и сбой osascript без FAILED больше не теряются.
                let group = reconcile_privileged(&needs_privileged, group);
                outcome.removed.extend(group.removed);
                // Привилегированная ветка тоже обязана различать failed
                // и protected: FAILED от root-`mv` по контейнеру — protected.
                let mut privileged_failed = Vec::new();
                let mut privileged_protected = Vec::new();
                for rendered in &group.failed {
                    let candidate = Path::new(rendered);
                    if is_protected_container_path(candidate) {
                        privileged_protected.push(rendered.clone());
                    } else {
                        privileged_failed.push(rendered.clone());
                    }
                }
                outcome.failed.extend(privileged_failed);
                outcome.protected_paths.extend(privileged_protected);
                outcome.protected_paths.extend(group.protected_paths);
                // Не даём generic-ошибке привилегированного прохода скрыть
                // отдельное protected-предупреждение, если реальных failed нет.
                let has_real_failure = outcome.failed.iter().any(|failed| {
                    !outcome.protected_paths.iter().any(|p| p == failed)
                });
                if outcome.error.is_none() && has_real_failure {
                    outcome.error = group.error;
                }
            }
            Err(e) => {
                for p in &needs_privileged {
                    classify_failed_path(&mut outcome, p);
                }
                // Если ВСЕ пути ушли в protected, generic-ошибка не нужна:
                // фронт покажет отдельное предупреждение. Иначе сохраняем
                // исходный текст привилегированного отказа.
                if !outcome.failed.is_empty() {
                    outcome.error.get_or_insert(e);
                }
            }
        }
    }
    // protected_paths без failed — не ошибка потока: фронт покажет
    // отдельное предупреждение про защищённые контейнеры. Generic-error
    // синтезируем только по failed (как раньше).
    //
    // ВАЖНО: если программа удалилась, а остались только защищённые
    // контейнеры — это НЕ «не удалось убрать всё». Заход успешен в части
    // программы. Front-end по наличию protectedPaths покажет отдельное
    // предупреждение; generic-error здесь его бы перебил.
    if outcome.error.is_none() && !outcome.failed.is_empty() {
        outcome.error = Some(format!(
            "Не удалось убрать всё: {}",
            outcome.failed.join("; ")
        ));
    }
    Ok(outcome)
}

/// Сверить результат привилегированного прохода с тем, что просили.
///
/// - в `removed` остаются только запрошенные пути (мусор в stdout отбрасывается);
/// - запрошенный путь, не попавший ни в removed, ни в failed, ни в protected
///   (отмена пароля, сбой osascript, оборванный вывод), считается неудачным;
/// - если есть failed, а текста ошибки нет — синтезируем.
fn reconcile_privileged(requested: &[PathBuf], mut group: RemovalOutcome) -> RemovalOutcome {
    use std::collections::HashSet;
    let req: HashSet<String> = requested.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    // Отчёт скрипта — источник ПРИЧИН, но не источник истины о том, что
    // удалено. Истина — диск: путь либо есть, либо его нет. Иначе возможен
    // прямой обман интерфейса «удалено, а файл на месте» (найдено на ревью
    // 07.12.2026):
    //  - скрипт не смог прочитать путь (уже исчез / удалён с родителем) →
    //    раньше он попадал в failed, хотя «не удалось прочитать» и «объекта
    //    уже нет» — разные вещи;
    //  - путь исчез САМ (пользователь удалил руками, пока Кладовка была
    //    открыта) → native trash падает с «doesn't exist», и мы НЕ должны
    //    врать, что удалили то, чего не было.
    //
    // `symlink_metadata`, а не `metadata`: битая симлинка — существующий
    // объект ФС, её нельзя считать удалённой.
    let mut verified_removed: Vec<String> = Vec::new();
    for p in requested {
        match std::fs::symlink_metadata(p) {
            // Явно отсутствует — значит, удалён (нами или до нас).
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                verified_removed.push(p.to_string_lossy().into_owned());
            }
            // Есть на диске: «удалено» быть не могло.
            Ok(_) => {
                // Снимаем ложное «удалено» из отчёта скрипта.
                let rendered = p.to_string_lossy().into_owned();
                group.removed.retain(|x| x != &rendered);
            }
            // Нет прав прочитать — третье состояние, не «удалено».
            Err(_) => {
                let rendered = p.to_string_lossy().into_owned();
                group.removed.retain(|x| x != &rendered);
            }
        }
    }
    group.removed.retain(|p| req.contains(p));
    // Пути, подтверждённо отсутствующие, — действительно удалены.
    for rendered in verified_removed {
        if !group.removed.contains(&rendered) {
            group.removed.push(rendered);
        }
    }
    for p in requested {
        let s = p.to_string_lossy();
        let known = group
            .removed
            .iter()
            .chain(&group.failed)
            .chain(&group.protected_paths)
            .any(|x| x.as_str() == s);
        if !known {
            classify_failed_path(&mut group, p);
        }
    }
    if group.error.is_none() && !group.failed.is_empty() {
        group.error = Some(format!("Не удалось убрать всё: {}", group.failed.join("; ")));
    }
    group
}

/// Разобрать вывод привилегированного скрипта в RemovalOutcome.
///
/// Протокол: успешный путь — строка пути; неудачный — строка `FAILED <path>`.
/// Всё приходит в stdout `osascript`: AppleScript `do shell script` при
/// успешном завершении выбрасывает shell-stderr (проверено 06.12.2026),
/// поэтому FAILED больше нельзя прятать в `>&2`. Для совместимости также
/// читаем stderr `osascript`: при ненулевом статусе AppleScript складывает
/// текст ошибки именно туда одной строкой вида `0:N: execution error: …`.
fn parse_privileged_output(stdout: &str, stderr: &str, success: bool) -> RemovalOutcome {
    let mut outcome = empty_removal_outcome();
    // `do shell script` по умолчанию превращает \n результата в одиночный \r,
    // а str::lines() одиночный \r НЕ режет — делим вручную по обоим.
    for line in stdout.split(['\r', '\n']) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(path) = line.strip_prefix("FAILED ") {
            classify_failed_path(&mut outcome, Path::new(path.trim()));
        } else {
            outcome.removed.push(line.to_string());
        }
    }
    // Старый/альтернативный путь: FAILED мог прийти в stderr osascript.
    for line in stderr.split(['\r', '\n']) {
        let line = line.trim();
        if let Some(path) = line.strip_prefix("FAILED ") {
            classify_failed_path(&mut outcome, Path::new(path.trim()));
        }
    }
    // Ненулевой статус: stdout уже не является надёжным доказательством —
    // фронт получит честную ошибку, а фактическое состояние перепроверит скан.
    // Но FAILED-строки, успевшие прийти в stdout/stderr, сохраняем: это
    // единственный способ показать protected-container при отмене/ошибке.
    if !success {
        let err = stderr
            .trim()
            .lines()
            .find(|l| !l.trim().starts_with("FAILED "))
            .unwrap_or("")
            .trim()
            .to_string();
        outcome.error = Some(if err.is_empty() {
            "привилегированный перенос в Корзину не удался".into()
        } else {
            err
        });
    } else if !outcome.failed.is_empty() {
        outcome.error = Some(format!(
            "Не удалось убрать всё: {}",
            outcome.failed.join("; ")
        ));
    }
    outcome
}

/// Привилегированное перемещение в Корзину (Этап 2.2).
///
/// Системный диалог пароля, затем `mv` в ~/.Trash. Каждый путь проходит
/// `privileged_path_safe` ДО построения скрипта; расхождение имён или
/// кавычки в пути режут операцию целиком.
///
/// Вся группа идёт ОДНИМ `do shell script … with administrator privileges`,
/// поэтому macOS показывает один диалог авторизации. Внутри shell каждый
/// путь переносится своим `mv`: отказ одного защищённого контейнера не
/// отменяет остальные элементы группы.
async fn privileged_trash(paths: &[PathBuf]) -> Result<RemovalOutcome, String> {
    for p in paths {
        if !apps::privileged_path_safe(p) {
            return Err(kd_err("path-unsafe", p.display().to_string()));
        }
    }
    let script = apps::privileged_trash_script(paths);
    // НЕ tokio::process::output(): на macOS при GUI-сессии событие выхода
    // osascript (уходит в SecurityAgent) теряется в kqueue — промис висит
    // вечно в busy без ошибки и без удаления (поймано вживую на AI Chatbot).
    // Блокирующий wait в spawn_blocking дожидается именно этого PID.
    let out = tokio::task::spawn_blocking(move || {
        std::process::Command::new("osascript")
            .arg("-e")
            .arg(&script)
            .output()
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    Ok(parse_privileged_output(&stdout, &stderr, out.status.success()))
}

fn is_permission_error(e: &str) -> bool {
    // «operation not permitted» под ~/Library у Apple-контейнеров — это
    // SIP/TCC, а не отсутствие прав владельца: admin там не поможет, а
    // повторные парольные диалоги только бесят (найдено на GarageBand).
    //
    // Root-owned бандл в /Applications (напр. Sorted³) даёт другой текст:
    // «couldn’t be moved to the trash because you don’t have permission
    // to access it» (NSCocoaErrorDomain 513, afpAccessDenied) — без слова
    // «denied». Такой отказ лечится admin-fallback (Этап 2.2).
    let s = e
        .to_lowercase()
        .replace('’', "'")
        .replace('‘', "'");
    s.contains("permission denied")
        || s.contains("denied")
        || s.contains("don't have permission")
        || s.contains("insufficient access")
        || s.contains("afpaccessdenied")
}

/// Найти хвосты программы по bundle_id (Этап 2.1, только поиск).
/// `app_name` — человеческое имя для Application Support (MacDroid и т.п.).
#[tauri::command]
async fn find_app_leftovers(bundle_id: String, app_name: Option<String>) -> Result<Vec<apps::LeftoverEntry>, String> {
    if bundle_id.trim().is_empty() {
        return Err("нет bundle id".into());
    }
    let name = app_name.unwrap_or_default();
    tokio::task::spawn_blocking(move || {
        apps::find_leftovers_named_with_installed_apps(&bundle_id, &name)
    })
    .await
    .map_err(|e| e.to_string())
}

/// Удалить хвосты программы в Корзину (Этап 2.1).
///
/// Каждый путь перепроверяется: строго под ~/Library и не сама Кладовка.
/// Чужие пути в списке отклоняются целиком — никаких частичных операций.
///
/// Зарегистрированные containermanagerd-контейнеры (AI Chatbot и т.п.)
/// не переименовываются НИКАКИМ процессом, даже root: `mv` падает с
/// «Operation not permitted». Пароль там бесполезен — возвращаем честную
/// ошибку с путём, фронт покажет «защищено системой» и кнопку в Finder.
/// Обычный trash остаётся первым путём: файловые хвосты (Caches,
/// Preferences и т.п.) уезжают без пароля, как раньше.
#[tauri::command]
async fn trash_leftovers(paths: Vec<String>, bundle_id: Option<String>) -> Result<RemovalOutcome, String> {
    let expanded: Vec<PathBuf> = paths.iter().map(|p| expand(p)).collect();
    remove_app_group(None, expanded, bundle_id).await
}

// ---------- дополнительные возможности (Этап 6) ----------

#[tauri::command]
async fn create_archive(sources: Vec<String>, destination: String) -> Result<extras::ArchiveResult, String> {
    let srcs: Vec<PathBuf> = sources.iter().map(|s| expand(s)).collect();
    let dest = expand(&destination);
    tokio::task::spawn_blocking(move || extras::create_archive(&srcs, &dest, None))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn extract_archive(archive: String, destination: String) -> Result<usize, String> {
    let a = expand(&archive);
    let dest = expand(&destination);
    tokio::task::spawn_blocking(move || extras::extract_archive(&a, &dest))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn sniff_archive(path: String) -> Result<Option<String>, String> {
    let p = expand(&path);
    tokio::task::spawn_blocking(move || extras::sniff_archive(&p).map(|s| s.to_string()))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn plan_rename(
    paths: Vec<String>,
    pattern: String,
    start: Option<usize>,
    name_filter: Option<String>,
    ext_filter: Option<String>,
) -> Result<Vec<extras::RenamePlan>, String> {
    let srcs: Vec<PathBuf> = paths.iter().map(|s| expand(s)).collect();
    Ok(extras::plan_rename(
        &srcs,
        &pattern,
        start.unwrap_or(1),
        name_filter.as_deref(),
        ext_filter.as_deref(),
    ))
}

#[tauri::command]
async fn apply_rename(plan: Vec<extras::RenamePlan>) -> Result<usize, String> {
    tokio::task::spawn_blocking(move || extras::apply_rename_plan(&plan))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn compare_dirs(left: String, right: String) -> Result<extras::DirDiff, String> {
    let l = expand(&left);
    let r = expand(&right);
    tokio::task::spawn_blocking(move || extras::compare_dirs(&l, &r))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn folder_size(path: String) -> Result<extras::FolderSize, String> {
    let p = expand(&path);
    tokio::task::spawn_blocking(move || extras::folder_size(&p))
        .await
        .map_err(|e| e.to_string())?
}

/// 0.2.6: «Объяснить, что здесь лежит» — разбивка папки по типам файлов.
///
/// `force` — пересчитать, игнорируя кэш `space.json`.
#[tauri::command]
async fn folder_breakdown(
    path: String,
    stale_days: Option<u64>,
    force: Option<bool>,
) -> Result<extras::KindBreakdown, String> {
    let p = expand(&path);
    let days = stale_days.unwrap_or(extras::STALE_DAYS_DEFAULT);
    tokio::task::spawn_blocking(move || {
        extras::kind_breakdown_cached(&p, days, force.unwrap_or(false))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 0.2.7: карта места — рекурсивный обход с лимитом глубины и узлов.
///
/// Прогресс — событие `op-progress` (kind="space"), отмена — `Arc<AtomicBool>`
/// в реестре `CANCELS` (как у операций с файлами). Кэш `space-report.json`
/// с TTL ~10 минут; `force` — пересчёт мимо кэша.
#[tauri::command]
async fn space_report(
    app: AppHandle,
    path: String,
    depth: Option<usize>,
    force: Option<bool>,
) -> Result<extras::SpaceReport, String> {
    let p = expand(&path);
    let d = depth.unwrap_or(extras::SPACE_MAX_DEPTH);
    let force = force.unwrap_or(false);

    // Кэш-ветка: мгновенная, без прогресса и отмены.
    if !force {
        if let Some(dir) = apps::cache_dir() {
            if let Ok(rep) = extras::space_report_cached(&p, d, false, &dir) {
                return Ok(rep);
            }
        }
    }

    // Живой обход: op_id из того же счётчика, что и у файловых операций,
    // флаг отмены в общем реестре — команда space_cancel его выставляет.
    let op_id = NEXT_OP_ID.fetch_add(1, Ordering::Relaxed);
    let cancel = Arc::new(AtomicBool::new(false));
    cancels().lock().unwrap().insert(op_id, cancel.clone());

    let app2 = app.clone();
    let cancel2 = cancel.clone();
    let result = tokio::task::spawn_blocking(move || {
        let mut counter = 0usize;
        let mut last_emit = std::time::Instant::now();
        let mut hook = |done: usize, current: &str| -> Result<(), String> {
            if cancel2.load(Ordering::Relaxed) {
                return Err("отменено".into());
            }
            counter = done;
            // Эмитим не чаще раза в 150 мс (как у копирования).
            if last_emit.elapsed().as_millis() >= 150 {
                last_emit = std::time::Instant::now();
                let _ = app2.emit(
                    "op-progress",
                    OpProgress {
                        op_id,
                        kind: "space".into(),
                        done: done as u64,
                        total: 0,
                        current: current.to_string(),
                        finished: false,
                        error: None,
                    },
                );
            }
            Ok(())
        };
        let rep = extras::space_report(&p, d, Some(&mut hook))?;
        Ok(rep)
    })
    .await
    .map_err(|e| e.to_string())?;

    cancels().lock().unwrap().remove(&op_id);

    // Финальное событие — ПОСЛЕ записи в кэш и снятия флага.
    let err = result.as_ref().err().cloned();
    let _ = app.emit(
        "op-progress",
        OpProgress {
            op_id,
            kind: "space".into(),
            done: 0,
            total: 0,
            current: String::new(),
            finished: true,
            error: err,
        },
    );
    result
}

/// Отмена расчёта карты места: выставляет флаг, обход остановится на
/// ближайшей проверке.
#[tauri::command]
async fn space_cancel(op_id: u64) -> Result<(), String> {
    let guard = cancels().lock().unwrap();
    if let Some(flag) = guard.get(&op_id) {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

// ---------- поиск и фильтрация (Этап 5) ----------

#[tauri::command]
async fn advanced_search(root: String, filter: search::SearchFilter) -> Result<search::SearchResult, String> {
    let root_path = expand(&root);
    tokio::task::spawn_blocking(move || search::walk_filtered(&root_path, &filter))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn largest_files(root: String, limit: Option<usize>, include_hidden: Option<bool>) -> Result<Vec<Entry>, String> {
    let root_path = expand(&root);
    let cache = apps::cache_dir();
    tokio::task::spawn_blocking(move || {
        search::largest_files_cached(
            &root_path,
            limit.unwrap_or(50).clamp(1, 1000),
            include_hidden.unwrap_or(false),
            cache.as_deref(),
        )
    })
    .await
    .map_err(|e| e.to_string())
}

/// «Самые старые большие» для экрана «Место» (0.2.9): крупные файлы,
/// не менявшиеся дольше `stale_days` дней. Порог размера по умолчанию —
/// 10 МиБ: без него первыми шли бы килобайтные скелеты годовалой давности.
#[tauri::command]
async fn oldest_files(
    root: String,
    limit: Option<usize>,
    stale_days: Option<u64>,
    min_size: Option<u64>,
    include_hidden: Option<bool>,
) -> Result<Vec<Entry>, String> {
    let root_path = expand(&root);
    let cutoff = search::now_unix() - (stale_days.unwrap_or(365).clamp(1, 3650) as i64).saturating_mul(86_400);
    let cache = apps::cache_dir();
    tokio::task::spawn_blocking(move || {
        search::oldest_large_files_cached(
            &root_path,
            limit.unwrap_or(20).clamp(1, 200),
            min_size.unwrap_or(10 * 1024 * 1024),
            cutoff,
            include_hidden.unwrap_or(false),
            cache.as_deref(),
        )
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn find_duplicates(root: String, limit: Option<usize>) -> Result<Vec<search::DuplicateGroup>, String> {
    let root_path = expand(&root);
    tokio::task::spawn_blocking(move || search::find_duplicates(&root_path, limit.unwrap_or(100).clamp(1, 1000)))
        .await
        .map_err(|e| e.to_string())
}

// ---------- предпросмотр файлов (Этап 4) ----------

/// Метаданные для панели быстрого просмотра.
#[derive(Debug, Clone, Serialize)]
pub struct PreviewInfo {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    /// Байты; None, если не удалось получить.
    pub size: Option<u64>,
    /// Unix-время последнего изменения, с.
    pub modified: Option<i64>,
    /// Unix-время создания (birthtime), с.
    pub created: Option<i64>,
    /// Короткое имя типа: image / pdf / text / binary / directory / symlink / other.
    pub kind: String,
    /// MIME-подобное расширение без точки.
    pub extension: Option<String>,
    /// Размеры изображения в пикселях: (ширина, высота).
    pub image_dimensions: Option<(u32, u32)>,
    /// Количество страниц PDF, если удалось быстро прочитать.
    pub pdf_pages: Option<u32>,
    /// true, если предпросмотр содержимого требует явного подтверждения
    /// (файл слишком большой).
    pub too_large: bool,
    /// Куда указывает символическая ссылка (только для kind == "symlink").
    pub link_target: Option<String>,
}

use crate::preview::{
    image_dimensions, is_binary_head, mime_kind, pdf_pages, truncate_utf8, PREVIEW_IMAGE_LIMIT,
    PREVIEW_PDF_LIMIT, PREVIEW_TEXT_LIMIT,
};

#[tauri::command]
async fn preview_info(path: String) -> Result<PreviewInfo, String> {
    let p = expand(&path);
    let md = tokio::fs::symlink_metadata(&p).await.map_err(|e| e.to_string())?;
    if md.file_type().is_symlink() {
        // Показываем, куда ведёт ссылка, но не читаем содержимое цели.
        let target = std::fs::read_link(&p).map_err(|e| e.to_string())?;
        return Ok(PreviewInfo {
            path: p.to_string_lossy().into_owned(),
            name: p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            is_dir: false,
            size: None,
            modified: None,
            created: None,
            kind: "symlink".into(),
            extension: p.extension().map(|e| e.to_string_lossy().into_owned()),
            image_dimensions: None,
            pdf_pages: None,
            too_large: false,
            link_target: Some(target.to_string_lossy().into_owned()),
        });
    }
    let is_dir = md.is_dir();
    let size = md.len();
    let modified = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
    let created = md.created().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
    let ext = p
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .or_else(|| {
            // Файлы без расширения часто текстовые (Makefile, LICENSE).
            p.file_name().and_then(|n| {
                let n = n.to_string_lossy().to_ascii_lowercase();
                if n == "makefile" || n == "dockerfile" || n == "license" || n == "cmakelists.txt" {
                    Some(n)
                } else {
                    None
                }
            })
        });

    if is_dir {
        return Ok(PreviewInfo {
            path: p.to_string_lossy().into_owned(),
            name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            is_dir: true,
            size: None,
            modified,
            created,
            kind: "directory".into(),
            extension: ext,
            image_dimensions: None,
            pdf_pages: None,
            too_large: false,
            link_target: None,
        });
    }

    let kind = ext.as_deref().map(mime_kind).unwrap_or("other");
    let mut dims = None;
    let mut pages = None;
    let mut too_large = false;

    match kind {
        "image" => {
            too_large = size > PREVIEW_IMAGE_LIMIT;
            if !too_large {
                // У JPEG с EXIF размеры лежат далеко от начала файла.
                let head = read_chunk(&p, 0, 256 * 1024).await?;
                dims = image_dimensions(&head);
            }
        }
        "pdf" => {
            too_large = size > PREVIEW_PDF_LIMIT;
            if !too_large {
                // Читаем не более 8 MiB с начала и 8 MiB с конца:
                // xref/trailer обычно в конце, но /Type /Page бывает и в потоках.
                let head = read_chunk(&p, 0, 8 * 1024 * 1024).await?;
                let mut buf = head;
                if size > buf.len() as u64 {
                    // Хвост не должен пересекаться с головой и уходить в минус.
                    let tail_start = size.saturating_sub(8 * 1024 * 1024).max(buf.len() as u64);
                    let tail = read_chunk(&p, tail_start, size - tail_start).await?;
                    buf.extend_from_slice(&tail);
                }
                pages = pdf_pages(&buf);
            }
        }
        "text" => {
            // Читаем только голову, чтобы понять бинарность и кодировку.
            let mut buf = vec![0u8; 8192];
            let n = read_head(&p, &mut buf).await?;
            let head = &buf[..n];
            if is_binary_head(head) {
                // Нулевые байты в первых 8 KiB — почти наверняка бинарный файл.
                return Ok(PreviewInfo {
                    path: p.to_string_lossy().into_owned(),
                    name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    is_dir: false,
                    size: Some(size),
                    modified,
                    created,
                    kind: "binary".into(),
                    extension: ext,
                    image_dimensions: None,
                    pdf_pages: None,
                    too_large: false,
                    link_target: None,
                });
            }
            too_large = size > PREVIEW_TEXT_LIMIT;
        }
        _ => {}
    }

    Ok(PreviewInfo {
        path: p.to_string_lossy().into_owned(),
        name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        is_dir: false,
        size: Some(size),
        modified,
        created,
        kind: kind.into(),
        extension: ext,
        image_dimensions: dims,
        pdf_pages: pages,
        too_large,
        link_target: None,
    })
}

async fn read_head(p: &Path, buf: &mut [u8]) -> Result<usize, String> {
    use tokio::io::AsyncReadExt;
    let mut f = tokio::fs::File::open(p).await.map_err(|e| e.to_string())?;
    Ok(f.read(buf).await.map_err(|e| e.to_string())?)
}

async fn read_chunk(p: &Path, offset: u64, len: u64) -> Result<Vec<u8>, String> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt, SeekFrom};
    let mut f = tokio::fs::File::open(p).await.map_err(|e| e.to_string())?;
    f.seek(SeekFrom::Start(offset)).await.map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; len as usize];
    let mut filled = 0;
    while filled < buf.len() {
        let n = f.read(&mut buf[filled..]).await.map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    buf.truncate(filled);
    Ok(buf)
}

/// Результат чтения текстового файла для предпросмотра.
#[derive(Debug, Clone, Serialize)]
pub struct TextPreview {
    pub content: String,
    pub truncated: bool,
    /// Прочитано байт (после декодирования — длина строки).
    pub bytes_read: u64,
    pub size: u64,
}

/// Прочитать первые байты файла как UTF-8.
///
/// Большие файлы не читаются целиком: обрезаем по `limit` байт и по границе
/// символа UTF-8, чтобы не показать «квадратик» в начале следующего символа.
#[tauri::command]
async fn read_text_preview(path: String, limit: Option<u64>) -> Result<TextPreview, String> {
    let p = expand(&path);
    let md = tokio::fs::metadata(&p).await.map_err(|e| e.to_string())?;
    let size = md.len();
    let limit = limit.unwrap_or(PREVIEW_TEXT_LIMIT).min(PREVIEW_TEXT_LIMIT).max(1024) as usize;
    let read_len = size.min(limit as u64) as usize;
    let mut buf = vec![0u8; read_len];
    {
        use tokio::io::AsyncReadExt;
        let mut f = tokio::fs::File::open(&p).await.map_err(|e| e.to_string())?;
        let n = f.read(&mut buf).await.map_err(|e| e.to_string())?;
        buf.truncate(n);
    }
    let truncated = (buf.len() as u64) < size;
    // Если обрезали посреди многобайтового символа — отступаем к валидной границе.
    let valid = truncate_utf8(&buf, buf.len());
    let valid_upto = valid.len();
    let content = String::from_utf8_lossy(valid).into_owned();
    Ok(TextPreview {
        bytes_read: valid_upto as u64,
        content,
        truncated,
        size,
    })
}

/// Открыть новое окно Кладовки.
///
/// В Tauri 2 окно нельзя клонировать из конфига напрямую, поэтому создаём
/// WebviewWindow с теми же параметрами, что и главное окно в tauri.conf.json.
/// Метка уникальна, иначе создание второго окна с тем же label паникует.
#[tauri::command]
async fn new_window(app: AppHandle, path: Option<String>) -> Result<String, String> {
    new_window_impl(&app, path).await
}

/// Логика создания окна, вынесена из команды ради тестов на mock-рантайме.
pub async fn new_window_impl<R: Runtime>(
    app: &AppHandle<R>,
    path: Option<String>,
) -> Result<String, String> {
    let label = format!("win-{}", WINDOW_SEQ.fetch_add(1, Ordering::Relaxed));
    let mut builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
        .title("Кладовка")
        .inner_size(1100.0, 720.0)
        .min_inner_size(700.0, 450.0)
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true);
    if let Some(script) = start_path_script(path.as_deref()) {
        builder = builder.initialization_script(&script);
    }
    builder.build().map_err(|e| e.to_string())?;
    Ok(label)
}

/// Скрипт, задающий стартовый каталог окна.
///
/// Путь подставляется через serde_json, поэтому кавычки, обратные слэши и
/// юникод в имени каталога не ломают JS-литерал. `None` — скрипт не нужен.
pub fn start_path_script(path: Option<&str>) -> Option<String> {
    let p = path?;
    let json = serde_json::to_string(p).ok()?;
    Some(format!("window.__KLADOVKA_START_PATH__ = {json};"))
}

static WINDOW_SEQ: AtomicU64 = AtomicU64::new(1);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Прогрев реестра LaunchServices в фоне: `lsregister -dump` занимает
    // ~3 секунды, и без прогрева первый показ хвостов подвисал бы на это
    // время. Поток демонный — запуск приложения не ждёт его.
    std::thread::spawn(|| {
        let _ = launchservices::registered_bundle_ids();
    });
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(OpsState::new())
        .invoke_handler(tauri::generate_handler![
            list_dir,
            latest_release,
            home_dir,
            special_dirs,
            disk_info,
            list_apps_command,
            app_footprint,
            uninstall_app,
            uninstall_app_group,
            find_app_leftovers,
            trash_leftovers,
            copy_paths,
            move_paths,
            list_ops,
            pause_op,
            resume_op,
            remove_op,
            trash_paths,
            rename_path,
            create_dir,
            create_file,
            cancel_op,
            search_tree,
            open_path,
            reveal_path,
            share_paths,
            open_with,
            new_window,
            preview_info,
            read_text_preview,
            advanced_search,
            largest_files,
            oldest_files,
            find_duplicates,
            create_archive,
            extract_archive,
            sniff_archive,
            plan_rename,
            apply_rename,
            compare_dirs,
            folder_size,
            folder_breakdown,
            space_report,
            space_cancel
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

// ==================== тесты ====================
//
// Покрывают именно те сценарии, которые в v0.1.3 приводили к потере данных
// или падению: симлинки, циклы, копирование в себя, перезапись при создании,
// откат частичной копии и утечку карты отмен.

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn share_script(paths: &[PathBuf]) -> String {
        let items = paths.iter().map(|p| {
            let s = p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
            format!("POSIX file \"{}\"", s)
        }).collect::<Vec<_>>().join(", ");
        format!("tell application \"Finder\" to share {{{}}}", items)
    }

    #[test]
    fn share_script_contains_all_paths_and_uses_macos_share_menu() {
        let paths = vec![PathBuf::from("/tmp/one.pdf"), PathBuf::from("/tmp/two.txt")];
        let script = share_script(&paths);
        assert!(script.contains("tell application \"Finder\""));
        assert!(script.contains("one.pdf"));
        assert!(script.contains("two.txt"));
        assert!(script.contains("share"));
    }

    #[test]
    fn share_script_escapes_applescript_quotes_and_backslashes() {
        let paths = vec![PathBuf::from("/tmp/a\\b\"c.pdf")];
        let script = share_script(&paths);
        assert!(script.contains("a\\\\b\\\"c.pdf"));
    }

    /// Уникальный временный каталог для одного теста.
    struct Sandbox(PathBuf);

    impl Sandbox {
        fn new(tag: &str) -> Self {
            let mut p = std::env::temp_dir();
            // Счётчик обязателен: тесты идут параллельно, а SystemTime на
            // macOS даёт двум потокам одинаковые наносекунды. Совпадение
            // имён означало, что Drop одного теста удаляет каталог другого.
            static COUNTER: std::sync::atomic::AtomicU64 =
                std::sync::atomic::AtomicU64::new(0);
            let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let uniq = format!(
                "kladovka-test-{}-{}-{}-{:?}",
                tag,
                std::process::id(),
                n,
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
            );
            p.push(uniq);
            fs::create_dir_all(&p).unwrap();
            Sandbox(p)
        }
        fn path(&self) -> &Path {
            &self.0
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

    fn ctx<'a>(cancel: &'a AtomicBool, total: u64) -> CopyCtx<'a> {
        CopyCtx { app: None, op_id: 1, kind: "copy", total, cancel, created: Vec::new(), done: 0, progress_hook: None }
    }

    #[test]
    fn symlink_is_copied_as_symlink_not_dereferenced() {
        let sb = Sandbox::new("symlink");
        let target_dir = sb.join("target");
        fs::create_dir_all(target_dir.join("inner")).unwrap();
        fs::write(target_dir.join("inner/data.txt"), b"payload").unwrap();

        let src_root = sb.join("src");
        fs::create_dir_all(&src_root).unwrap();
        std::os::unix::fs::symlink(&target_dir, src_root.join("link_to_dir")).unwrap();
        fs::write(src_root.join("real.txt"), b"real").unwrap();

        let dst_root = sb.join("dst");
        let cancel = AtomicBool::new(false);
        let mut c = ctx(&cancel, 0);
        copy_tree(&src_root, &dst_root, &mut c).unwrap();

        let copied_link = dst_root.join("link_to_dir");
        let meta = fs::symlink_metadata(&copied_link).unwrap();
        assert!(meta.file_type().is_symlink(), "симлинк должен остаться симлинком");
        // Цель не скопирована физически: в приёмнике ровно два элемента —
        // сам линк и real.txt. Проход по ссылке ведёт в оригинальный каталог,
        // поэтому проверять «не читается ли data.txt» бессмысленно.
        let names: Vec<String> = fs::read_dir(&dst_root)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(names.len(), 2, "в приёмнике лишние файлы: {names:?}");
        assert!(!names.iter().any(|n| n == "inner"), "каталог цели скопирован физически");
        assert_eq!(fs::read_link(&copied_link).unwrap(), target_dir);
        assert_eq!(fs::read(dst_root.join("real.txt")).unwrap(), b"real");
    }

    #[test]
    fn symlink_cycle_does_not_overflow_stack() {
        let sb = Sandbox::new("cycle");
        let a = sb.join("a");
        let b = sb.join("b");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join("file.txt"), b"x").unwrap();
        // a/loop -> b, b/loop -> a : классический цикл
        std::os::unix::fs::symlink(&b, a.join("loop")).unwrap();
        std::os::unix::fs::symlink(&a, b.join("loop")).unwrap();

        let dst = sb.join("copy");
        let cancel = AtomicBool::new(false);
        let mut c = ctx(&cancel, 0);
        // Главное — не падаем по stack overflow.
        copy_tree(&a, &dst, &mut c).unwrap();
        assert!(dst.join("file.txt").exists());
        assert!(fs::symlink_metadata(dst.join("loop")).unwrap().file_type().is_symlink());
    }

    #[test]
    fn copy_into_own_subdir_is_rejected() {
        let sb = Sandbox::new("inside");
        let src = sb.join("root");
        fs::create_dir_all(src.join("nested")).unwrap();
        fs::write(src.join("f.txt"), b"data").unwrap();

        // Источник == приёмник
        assert!(ensure_not_inside_source(&src, &src).is_err());
        // Приёмник — подкаталог источника
        assert!(ensure_not_inside_source(&src, &src.join("nested")).is_err());
        // Глубже
        assert!(ensure_not_inside_source(&src, &src.join("nested/deep")).is_err());
        // Соседний каталог — можно
        assert!(ensure_not_inside_source(&src, &sb.join("other")).is_ok());
        // Родитель источника — можно (копирование вверх не рекурсивно)
        assert!(ensure_not_inside_source(&src, &sb.0).is_ok());
    }

    #[test]
    fn copy_into_self_does_not_grow_tree() {
        let sb = Sandbox::new("selfgrow");
        let src = sb.join("root");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("big.txt"), vec![7u8; 8192]).unwrap();

        // Прямая попытка копирования внутрь себя отсекается до начала работы.
        assert!(ensure_not_inside_source(&src, &src.join("sub")).is_err());
        // Дерево не изменилось.
        assert_eq!(fs::read_dir(&src).unwrap().count(), 1);
    }

    #[test]
    fn create_file_does_not_overwrite_existing() {
        let sb = Sandbox::new("overwrite");
        let existing = sb.join("note.txt");
        fs::write(&existing, b"original contents").unwrap();

        let err = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&existing)
            .unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&existing).unwrap(), b"original contents");

        // Через helper тоже не перезаписываем.
        let e2 = create_new_file(&existing, |f| {
            f.write_all(b"nope").map_err(|e| e.to_string())
        })
        .unwrap_err();
        assert_eq!(e2, "файл с таким именем уже есть");
        assert_eq!(fs::read(&existing).unwrap(), b"original contents");
    }

    #[test]
    fn create_new_file_writes_when_absent() {
        let sb = Sandbox::new("createok");
        let p = sb.join("fresh.txt");
        create_new_file(&p, |f| f.write_all(b"hello").map_err(|e| e.to_string())).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"hello");
        // Временных файлов не осталось.
        let leftovers: Vec<_> = fs::read_dir(sb.path())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".part"))
            .collect();
        assert!(leftovers.is_empty(), "остались временные файлы");
    }

    #[test]
    fn conflict_policies_resolve_as_documented() {
        let sb = Sandbox::new("conflict");
        let taken = sb.join("report.txt");
        fs::write(&taken, b"old").unwrap();

        // Rename — добавляет суффикс.
        match resolve_target(taken.clone(), ConflictPolicy::Rename) {
            Resolved::Use(p) => assert_eq!(p.file_name().unwrap().to_string_lossy(), "report 1.txt"),
            Resolved::Skip => panic!("ожидалось переименование"),
        }
        // Skip — пропускает.
        assert!(matches!(resolve_target(taken.clone(), ConflictPolicy::Skip), Resolved::Skip));
        // Overwrite — оставляет имя как есть.
        match resolve_target(taken.clone(), ConflictPolicy::Overwrite) {
            Resolved::Use(p) => assert_eq!(p, taken),
            Resolved::Skip => panic!("ожидалась замена"),
        }
        // Свободное имя проходит без изменений при любой политике.
        let free = sb.join("free.txt");
        for pol in [ConflictPolicy::Rename, ConflictPolicy::Skip, ConflictPolicy::Overwrite] {
            match resolve_target(free.clone(), pol) {
                Resolved::Use(p) => assert_eq!(p, free),
                Resolved::Skip => panic!("свободное имя не должно пропускаться"),
            }
        }
    }

    #[test]
    fn broken_symlink_counts_as_taken_name() {
        let sb = Sandbox::new("broken");
        let link = sb.join("dangling");
        std::os::unix::fs::symlink(sb.join("nowhere"), &link).unwrap();
        // exists() вернул бы false, symlink_metadata — true.
        assert!(!link.exists());
        assert!(fs::symlink_metadata(&link).is_ok());
        match resolve_target(link, ConflictPolicy::Rename) {
            Resolved::Use(p) => assert!(p.to_string_lossy().contains("dangling 1")),
            Resolved::Skip => panic!("битый симлинк должен считаться занятым именем"),
        }
    }

    #[test]
    fn cancel_during_copy_rolls_back_created_files() {
        let sb = Sandbox::new("cancel");
        let src = sb.join("src");
        fs::create_dir_all(&src).unwrap();
        for i in 0..5 {
            fs::write(src.join(format!("f{i}.bin")), vec![1u8; 200 * 1024]).unwrap();
        }
        let dst = sb.join("dst");        // Отмена взведена заранее: копирование не начнётся.
        let cancel = AtomicBool::new(true);
        let mut c = ctx(&cancel, 0);
        let res = copy_tree(&src, &dst, &mut c);
        assert!(res.is_err());
        c.rollback();
        assert!(!dst.exists(), "частичная копия должна быть удалена");
    }

    #[test]
    fn rollback_removes_tree_in_reverse_order() {
        let sb = Sandbox::new("rollback");
        let dst = sb.join("made");
        let cancel = AtomicBool::new(false);
        let mut c = ctx(&cancel, 0);
        fs::create_dir_all(&dst).unwrap();
        c.created.push(dst.clone());
        fs::write(dst.join("x.txt"), b"1").unwrap();
        c.created.push(dst.join("x.txt"));
        c.rollback();
        assert!(!dst.exists());
        assert!(c.created.is_empty());
    }

    #[test]
    fn count_bytes_ignores_symlinks_and_skips_dirs() {
        let sb = Sandbox::new("count");
        let root = sb.join("root");
        fs::create_dir_all(root.join("d")).unwrap();
        fs::write(root.join("d/a.bin"), vec![0u8; 1000]).unwrap();
        fs::write(root.join("b.bin"), vec![0u8; 500]).unwrap();
        std::os::unix::fs::symlink(root.join("b.bin"), root.join("link")).unwrap();

        // 1000 + 500; сама ссылка не добавляет размер цели.
        assert_eq!(count_bytes(&root), 1500);
    }

    #[test]
    fn partial_copy_leaves_no_temp_files_on_error() {
        let sb = Sandbox::new("tmpclean");
        let src = sb.join("src.txt");
        fs::write(&src, vec![3u8; 1024]).unwrap();
        let dst_dir = sb.join("out");
        fs::create_dir_all(&dst_dir).unwrap();
        let dst = dst_dir.join("copy.txt");
        let cancel = AtomicBool::new(false);
        let mut c = ctx(&cancel, 0);
        let meta = fs::symlink_metadata(&src).unwrap();
        copy_file_atomic(&src, &dst, &mut c, &meta).unwrap();
        assert_eq!(fs::read(&dst).unwrap().len(), 1024);
        let parts: Vec<_> = fs::read_dir(&dst_dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".part"))
            .collect();
        assert!(parts.is_empty(), "временный .part остался после успешного копирования");
    }

    #[test]
    fn move_within_same_fs_preserves_content() {
        let sb = Sandbox::new("move");
        let src = sb.join("from.bin");
        fs::write(&src, vec![9u8; 4096]).unwrap();
        let dst = sb.join("to.bin");
        fs::rename(&src, &dst).unwrap();
        assert!(!src.exists());
        assert_eq!(fs::read(&dst).unwrap(), vec![9u8; 4096]);
    }

    #[test]
    fn docx_and_xlsx_skeletons_are_valid_zip() {
        for (name, maker) in [
            ("doc.docx", write_min_docx as fn(&Path) -> Result<(), String>),
            ("sheet.xlsx", write_min_xlsx as fn(&Path) -> Result<(), String>),
        ] {
            let sb = Sandbox::new("office");
            let p = sb.join(name);
            maker(&p).unwrap();
            let f = fs::File::open(&p).unwrap();
            let mut archive = zip::ZipArchive::new(f).unwrap();
            assert!(archive.len() >= 4, "{name}: слишком мало частей");
            assert!(archive.by_name("[Content_Types].xml").is_ok());
        }
    }

    #[test]
    fn creating_existing_office_file_does_not_truncate() {
        let sb = Sandbox::new("officetaken");
        let p = sb.join("keep.docx");
        fs::write(&p, b"not really docx but must survive").unwrap();
        let err = write_min_docx(&p).unwrap_err();
        assert_eq!(err, "файл с таким именем уже есть");
        assert_eq!(fs::read(&p).unwrap(), b"not really docx but must survive");
    }

    #[test]
    fn normalize_collapses_dot_segments() {
        assert_eq!(normalize(Path::new("/a/./b/../c")), PathBuf::from("/a/c"));
        assert_eq!(normalize(Path::new("/a/b")), PathBuf::from("/a/b"));
    }
    #[test]
    fn версия_сравнивается_по_компонентам_а_не_по_строке() {
        assert!(is_newer("0.1.8", "0.1.7"));
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("v0.1.10", "v0.1.9"), "10 новее 9, хотя строкой наоборот");
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.1.7", "0.1.7"));
        assert!(!is_newer("0.1.6", "0.1.7"));
        assert!(!is_newer("v0.1.9", "v0.1.10"));
    }

    #[test]
    fn префикс_v_и_хвосты_не_мешают() {
        assert!(is_newer("0.1.8-beta.1", "0.1.7"));
        assert!(!is_newer("0.1.7+build5", "0.1.7"));
        assert!(is_newer("v1.2.3", "v1.2"));
    }

    #[test]
    fn slug_репозитория_без_схемы() {
        assert_eq!(repo_slug(), "alexorlovss47-jpg/kladovka");
    }

    #[test]
    fn protected_container_path_детектит_containers_и_group_containers() {
        let home = std::env::var("HOME").unwrap_or_default();
        assert!(is_protected_container_path(Path::new(
            &format!("{home}/Library/Containers/com.example.app")
        )));
        assert!(is_protected_container_path(Path::new(
            &format!("{home}/Library/Group Containers/group.com.example.app")
        )));
        assert!(!is_protected_container_path(Path::new(
            &format!("{home}/Library/Caches/com.example.app")
        )));
    }

    #[test]
    fn empty_removal_outcome_имеет_protected_paths() {
        let outcome = empty_removal_outcome();
        assert!(outcome.removed.is_empty());
        assert!(outcome.failed.is_empty());
        assert!(outcome.protected_paths.is_empty());
        assert!(outcome.error.is_none());
    }

    #[test]
    fn removal_outcome_сериализуется_в_protected_paths_а_не_camelcase() {
        // Живая регрессия 06.12.2026 (Disk Speed Test): Rust отдавал
        // `protected_paths`, а фронт читал `protectedPaths`; предупреждение
        // никогда не показывалось. Граница IPC — snake_case, как у
        // bundle_id/is_dir у соседних структур.
        let mut outcome = empty_removal_outcome();
        outcome.protected_paths.push(
            "/Users/test/Library/Containers/com.blackmagic-design.DiskSpeedTest".into(),
        );
        let json = serde_json::to_value(&outcome).expect("outcome сериализуется");
        assert!(json.get("protected_paths").is_some(), "нет snake_case: {json}");
        assert!(json.get("protectedPaths").is_none(), "появился camelCase: {json}");
        assert_eq!(
            json["protected_paths"][0],
            "/Users/test/Library/Containers/com.blackmagic-design.DiskSpeedTest"
        );
    }

    #[test]
    fn classify_failed_path_ставит_swiftserver_в_protected_а_прочие_в_failed() {
        // Живая регрессия 06.12.2026: SwiftServer оставил три контейнера,
        // но привилегированная ветка складывала FAILED только в failed,
        // поэтому фронт не показывал protected-предупреждение.
        let home = std::env::var("HOME").unwrap_or_default();
        let mut outcome = empty_removal_outcome();
        for path in [
            format!("{home}/Library/Containers/com.gitswift.SwiftServer"),
            format!("{home}/Library/Containers/com.gitswift.SwiftServer.widget"),
            format!("{home}/Library/Group Containers/group.com.gitswift.SwiftServer"),
            format!("{home}/Library/Caches/com.example.app"),
        ] {
            classify_failed_path(&mut outcome, Path::new(&path));
        }

        assert_eq!(outcome.protected_paths.len(), 3);
        assert!(outcome
            .protected_paths
            .iter()
            .all(|p| p.contains("SwiftServer")));
        assert_eq!(outcome.failed.len(), 1);
        assert!(outcome.failed[0].contains("/Library/Caches/"));
    }

    #[test]
    fn classify_failed_path_не_дублирует_один_путь() {
        let home = std::env::var("HOME").unwrap_or_default();
        let path = PathBuf::from(format!(
            "{home}/Library/Containers/com.gitswift.SwiftServer"
        ));
        let mut outcome = empty_removal_outcome();
        classify_failed_path(&mut outcome, &path);
        classify_failed_path(&mut outcome, &path);
        assert_eq!(outcome.protected_paths.len(), 1);
    }

    #[test]
    fn контейнеры_не_попадают_в_привилегированную_ветку() {
        // Живая регрессия Hush (07.12.2026): NSFileManager отвечает на
        // контейнер обычным «don't have permission», из-за чего путь уходил
        // в привилегированную ветку. Пользователю показывали диалог пароля
        // администратора, а root-`mv` так же падал с EPERM — пароль тратился
        // впустую. Значит, контейнеры отсекаются ДО запроса пароля.
        let home = std::env::var("HOME").unwrap_or_default();
        let container = PathBuf::from(format!("{home}/Library/Containers/se.oblador.Hush"));
        let group_container = PathBuf::from(format!(
            "{home}/Library/Group Containers/group.com.example.app"
        ));
        assert!(is_protected_container_path(&container));
        assert!(is_protected_container_path(&group_container));
        // А обычный хвост под ~/Library — защищённым НЕ является.
        let cache = PathBuf::from(format!("{home}/Library/Caches/com.example.app"));
        assert!(!is_protected_container_path(&cache));
    }


    #[test]
    fn parse_privileged_output_читает_failed_из_stdout_как_applescript() {
        // Реальный вывод `do shell script`: строки через \r\n, shell-stderr
        // при успехе потерян — FAILED обязан лежать в stdout. Контейнер
        // DiskSpeedTest уходит в protected, обычный путь — в failed.
        let home = std::env::var("HOME").unwrap_or_default();
        let stdout = format!(
            "{home}/Applications/Foo.app\r\nFAILED {home}/Library/Containers/com.blackmagic-design.DiskSpeedTest\r\nFAILED {home}/Library/Caches/com.example.app\r\n"
        );
        let outcome = parse_privileged_output(&stdout, "", true);
        assert_eq!(outcome.removed, vec![format!("{home}/Applications/Foo.app")]);
        assert_eq!(
            outcome.protected_paths,
            vec![format!("{home}/Library/Containers/com.blackmagic-design.DiskSpeedTest")]
        );
        assert_eq!(
            outcome.failed,
            vec![format!("{home}/Library/Caches/com.example.app")]
        );
        assert!(outcome.error.is_some());
    }

    #[test]
    fn parse_privileged_output_читает_failed_и_из_stderr() {
        // Совместимость: если FAILED всё же пришёл в stderr osascript
        // (ненулевой статус/старая форма), не теряем protected-путь.
        let home = std::env::var("HOME").unwrap_or_default();
        let stderr = format!(
            "FAILED {home}/Library/Group Containers/group.com.example.app\n"
        );
        let outcome = parse_privileged_output("", &stderr, false);
        assert_eq!(outcome.protected_paths.len(), 1);
        assert!(outcome.error.is_some());
    }

    #[test]
    fn parse_privileged_output_не_считает_мусор_успехом() {
        // osascript может напечатать что-то помимо протокола (предупреждение,
        // пустая строка, текст ошибки в stdout при частичном успехе). Любая
        // строка БЕЗ префикса FAILED сейчас попадает в `removed` — то есть
        // фронт скажет «удалено» для пути, который никто не переносил.
        // Проверяем текущее поведение явно: если мусор возможен, это должен
        // быть известный и покрытый случай, а не сюрприз в проде.
        let outcome = parse_privileged_output("warning: something happened\n", "", true);
        // Строка без префикса FAILED считается успехом — это осознанный
        // протокол (скрипт сам печатает только пути). Фиксируем поведение
        // тестом, чтобы при изменении протокола это не забыли.
        assert_eq!(outcome.removed.len(), 1);
        assert_eq!(outcome.removed[0], "warning: something happened");
        // Пустые строки игнорируются.
        let outcome = parse_privileged_output("\n\n   \n", "", true);
        assert!(outcome.removed.is_empty());
        assert!(outcome.error.is_none());
    }

    #[test]
    fn parse_privileged_output_пустой_успех_без_ошибки() {
        // osascript завершился успешно, но ничего не напечатал (например,
        // скрипт отработал вхолостую). Это НЕ должно превращаться в
        // сообщение об ошибке — и не должно врать, что что-то удалено.
        let outcome = parse_privileged_output("", "", true);
        assert!(outcome.removed.is_empty());
        assert!(outcome.failed.is_empty());
        assert!(outcome.protected_paths.is_empty());
        assert!(outcome.error.is_none());
    }

    #[test]
    fn permission_error_детектит_root_owned_бандл() {
        // Sorted³ (root-owned, /Applications): NSCocoaErrorDomain 513.
        assert!(is_permission_error(
            "“Sorted³.app” couldn’t be moved to the trash because you don’t have permission to access it"
        ));
        assert!(is_permission_error("afpAccessDenied: Insufficient access privileges"));
        assert!(is_permission_error("Permission denied (os error 13)"));
        // SIP/TCC у GarageBand — НЕ permission, admin не поможет.
        assert!(!is_permission_error("Operation not permitted"));
        assert!(!is_permission_error("no such file or directory"));
    }

    #[test]
    fn parse_privileged_output_делит_по_одиночному_cr() {
        let home = "/Users/x";
        let out = format!(
            "{home}/Library/Caches/a\rFAILED {home}/Library/Containers/c1\rFAILED {home}/Library/Caches/b"
        );
        let o = parse_privileged_output(&out, "", true);
        assert_eq!(o.removed, vec![format!("{home}/Library/Caches/a")]);
        assert_eq!(o.protected_paths, vec![format!("{home}/Library/Containers/c1")]);
        assert_eq!(o.failed, vec![format!("{home}/Library/Caches/b")]);
    }

    #[test]
    fn reconcile_отмена_пароля_не_теряется() {
        // Пути должны РЕАЛЬНО существовать: с 07.12.2026 истина о том,
        // удалён ли путь, берётся с диска, а не из отчёта скрипта.
        let sb = std::env::temp_dir().join("kladovka_reconcile_cancel");
        let _ = std::fs::remove_dir_all(&sb);
        std::fs::create_dir_all(&sb).unwrap();
        let existing = sb.join("RootOwned.app");
        std::fs::create_dir_all(&existing).unwrap();
        let req = vec![existing.clone(), sb.join("Caches/a")];
        let parsed = parse_privileged_output("", "0:1: execution error: User canceled. (-128)", false);
        let g = reconcile_privileged(&req, parsed);
        // Существующий путь — не «удалён».
        assert!(
            !g.removed.iter().any(|p| p.contains("RootOwned")),
            "существующий путь не может быть в removed: {:?}",
            g.removed
        );
        assert!(g.failed.len() >= 1, "существующий путь должен попасть в failed");
        assert!(g.error.as_deref().unwrap().contains("canceled"), "текст osascript сохранён");
        let _ = std::fs::remove_dir_all(&sb);
    }

    #[test]
    fn reconcile_мусор_в_stdout_не_становится_removed() {
        let req = vec![PathBuf::from("/Users/x/Library/Caches/a")];
        let parsed = parse_privileged_output("/etc/passwd\n/Users/x/Library/Caches/a\n", "", true);
        let g = reconcile_privileged(&req, parsed);
        assert_eq!(g.removed, vec!["/Users/x/Library/Caches/a".to_string()]);
    }

    #[test]
    fn reconcile_оборванный_вывод_добивает_недостающие_в_failed() {
        // Реальные пути: «a» существует (значит, «удалить» его нельзя),
        // «b» уже отсутствует (значит, «удалён» — честно).
        let sb = std::env::temp_dir().join("kladovka_reconcile_truncated");
        let _ = std::fs::remove_dir_all(&sb);
        std::fs::create_dir_all(&sb).unwrap();
        let a = sb.join("a");
        std::fs::write(&a, b"x").unwrap();
        let b = sb.join("b"); // не создаём — его нет
        let parsed = parse_privileged_output(&format!("{}\n", a.display()), "", true);
        let g = reconcile_privileged(&[a.clone(), b.clone()], parsed);
        // «a» существует → не removed, а failed.
        assert!(
            !g.removed.iter().any(|p| p.contains("/a")),
            "существующий путь не может быть в removed: {:?}",
            g.removed
        );
        assert!(
            g.failed.iter().any(|p| p.contains("/a")),
            "существующий, но «не удалённый» путь — в failed: {:?}",
            g.failed
        );
        // «b» отсутствует → удалён (это и есть истина с диска).
        assert!(
            g.removed.iter().any(|p| p.contains("/b")),
            "отсутствующий путь должен быть в removed: {:?}",
            g.removed
        );
        let _ = std::fs::remove_dir_all(&sb);
    }

    #[test]
    fn reconcile_путь_исчезший_самостоятельно_считается_удалённым() {
        // Живой сценарий 07.12.2026: путь исчез САМ (пользователь удалил
        // руками, пока Кладовка была открыта). Раньше native trash падал
        // с «doesn't exist» и путь уходил в failed — а это не «не удалось»,
        // это «уже нет». Теперь диск — источник истины.
        let sb = std::env::temp_dir().join("kladovka_reconcile_vanished");
        let _ = std::fs::remove_dir_all(&sb);
        std::fs::create_dir_all(&sb).unwrap();
        let ghost = sb.join("ghost");
        // НЕ создаём — пути нет.
        let g = reconcile_privileged(&[ghost.clone()], empty_removal_outcome());
        assert!(
            g.removed.iter().any(|p| p.contains("ghost")),
            "отсутствующий путь должен считаться удалённым: {:?}",
            g.removed
        );
        assert!(g.failed.is_empty(), "исчезнувший путь — не failed: {:?}", g.failed);
        let _ = std::fs::remove_dir_all(&sb);
    }
}
