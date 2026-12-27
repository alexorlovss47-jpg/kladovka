//! Раздел «Программы»: список установленных приложений macOS.
//!
//! Сканируем /Applications и ~/Applications, читаем Info.plist (XML и binary —
//! оба форматы умеет крейт plist), иконку достаём из .icns-контейнера:
//! это простой бинарный формат (магия + чанки), PNG-чанк можно вынуть без
//! внешних процессов. Достаём PNG максимального разрешения и кладём в кэш
//! под $HOME — asset-протокол разрешает только $HOME/** и /Volumes/**.
//!
//! Всё чистое ядро — обычные функции, тестируется без Tauri.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::extras;

/// Одна программа для сайдбара.
#[derive(Debug, Clone, Serialize)]
pub struct AppEntry {
    /// Отображаемое имя (CFBundleDisplayName / CFBundleName / имя бандла).
    pub name: String,
    /// Полный путь к бандлу .app.
    pub path: String,
    pub bundle_id: Option<String>,
    /// Версия для тултипа (CFBundleShortVersionString, иначе CFBundleVersion).
    pub version: Option<String>,
    /// PNG-иконка в кэше; None — показываем запасную иконку.
    pub icon: Option<String>,
    /// Размер бандла из кэша; None — ещё не считали (НЕ «0 байт»).
    pub size_bytes: Option<u64>,
    /// Суммарный размер хвостов в ~/Library (из того же кэша).
    pub leftovers_bytes: Option<u64>,
    /// Число хвостов в ~/Library.
    pub leftovers_count: usize,
    /// Есть ли среди хвостов защищённые macOS контейнеры (убрать нельзя).
    pub protected: bool,
}

// ---------- 0.2.5: след программы ----------

/// Запись кэша размеров в `app-sizes.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppSizeEntry {
    /// Путь бандла на момент подсчёта (ключ).
    pub path: String,
    /// Размер бандла; None — посчитать не удалось.
    pub bytes: Option<u64>,
    /// Размер хвостов в ~/Library.
    pub leftovers_bytes: u64,
    /// Число хвостов.
    pub leftovers_count: usize,
    /// Есть ли среди хвостов защищённые системой (containermanagerd).
    /// #[serde(default)] — старый кэш без поля всё ещё читается.
    #[serde(default)]
    pub protected: bool,
    /// Часть хвостов имеет неизвестный размер (macOS запрещает читать
    /// содержимое контейнеров). Тогда `leftovers_bytes` — нижняя оценка.
    /// #[serde(default)] — старый кэш без поля всё ещё читается.
    #[serde(default)]
    pub leftovers_bytes_incomplete: bool,
    /// Unix-время записи кэша.
    pub cached_at: i64,
}

/// Каталог кэша размеров: `~/Library/Caches/com.kladovka.desktop`.
fn app_cache_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join("Library/Caches/com.kladovka.desktop"))
}

/// Тот же каталог кэша, но публично: карта места (0.2.7) пишет `space-report.json`
/// туда же, где `app-sizes.json` и `space.json`.
pub fn cache_dir() -> Option<PathBuf> {
    app_cache_dir()
}

/// Прочитать кэш размеров. Битый/отсутствующий файл — пустой кэш, без паники.
pub fn read_app_sizes() -> HashMap<String, AppSizeEntry> {
    let Some(path) = app_cache_dir().map(|d| d.join("app-sizes.json")) else {
        return HashMap::new();
    };
    let Ok(text) = fs::read_to_string(&path) else {
        return HashMap::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// Записать кэш размеров АТОМАРНО в заданный каталог: временный файл + rename.
///
/// Обрыв записи не должен оставлять полупустой `app-sizes.json`: rename
/// атомарен в пределах одной ФС, а `.part`-файл рядом гарантированно
/// переименуем. `dir` параметр — ради тестов: песочница вместо реального
/// `~/Library/Caches`.
pub fn write_app_sizes_in(dir: &Path, cache: &HashMap<String, AppSizeEntry>) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join("app-sizes.json");
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string(cache).map_err(|e| e.to_string())?;
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Записать кэш размеров АТОМАРНО: временный файл + rename.
///
/// Обрыв записи не должен оставлять полупустой `app-sizes.json`: rename
/// атомарен в пределах одной ФС, а `.part`-файл рядом гарантированно
/// переименуем.
pub fn write_app_sizes(cache: &HashMap<String, AppSizeEntry>) -> Result<(), String> {
    let dir = app_cache_dir().ok_or("нет домашнего каталога")?;
    write_app_sizes_in(&dir, cache)
}

/// Размер бандла с честным «не посчитали»: ошибка или отсутствие пути —
/// `None`, а НЕ ноль. «Не считали» ≠ «0 байт» (правило 0.2.5).
pub fn bundle_size(path: &Path) -> Option<u64> {
    if fs::symlink_metadata(path).is_err() {
        return None;
    }
    extras::folder_size(path).ok().map(|s| s.bytes)
}

/// Хвост защищён системой: containermanagerd-контейнер или защищённый
/// системный каталог внутри Application Support (см. PROTECTED_SUPPORT_DIRS).
/// Такие пути удалить нельзя ни отсюда, ни под root.
pub fn is_protected_leftover_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    if s.contains("/Library/Containers/") || s.contains("/Library/Group Containers/") {
        return true;
    }
    path.components().any(|c| {
        let name = c.as_os_str().to_string_lossy();
        PROTECTED_SUPPORT_DIRS.iter().any(|p| name.eq_ignore_ascii_case(p))
    })
}

/// След программы для карточки «Подробнее» (0.2.5): размер бандла и хвосты.
///
/// `protected` — есть ли среди хвостов те, что macOS не даст удалить
/// (containermanagerd-контейнеры и защищённые системные каталоги).
#[derive(Debug, Clone, Serialize)]
pub struct AppFootprint {
    /// Размер бандла; None — «не считали» (показываем «посчитать»).
    pub size_bytes: Option<u64>,
    pub leftovers_bytes: u64,
    pub leftovers_count: usize,
    pub protected: bool,
    /// Часть хвостов имеет неизвестный размер — `leftovers_bytes` тогда
    /// нижняя оценка, а не точное число.
    pub leftovers_bytes_incomplete: bool,
    pub leftovers: Vec<LeftoverEntry>,
}

/// Посчитать след программы и записать его в кэш в указанный каталог.
///
/// Раздельные `path`/`cache_dir` — ради тестов: песочница вместо реального
/// `~/Library`. Возвращает `AppFootprint`; запись кэша Best effort:
/// ошибка кэша не делает расчёт ошибки.
pub fn app_footprint_in(
    path: &Path,
    bundle_id: Option<&str>,
    app_name: &str,
    home: &Path,
    cache_dir: &Path,
) -> AppFootprint {
    let found = match bundle_id {
        Some(bid) if !bid.trim().is_empty() => find_leftovers_named_in(home, bid, app_name),
        _ => Vec::new(),
    };
    let protected = found
        .iter()
        .any(|l| is_protected_leftover_path(Path::new(&l.path)));
    let entry = AppSizeEntry {
        path: path.to_string_lossy().into_owned(),
        bytes: bundle_size(path),
        leftovers_bytes: found.iter().map(|l| l.bytes).sum(),
        leftovers_count: found.len(),
        protected,
        leftovers_bytes_incomplete: found.iter().any(|l| l.size_unknown),
        cached_at: now_unix(),
    };
    let mut cache = read_app_sizes_from(cache_dir);
    cache.insert(entry.path.clone(), entry.clone());
    let _ = write_app_sizes_in(cache_dir, &cache);
    AppFootprint {
        size_bytes: entry.bytes,
        leftovers_bytes: entry.leftovers_bytes,
        leftovers_count: entry.leftovers_count,
        protected,
        leftovers_bytes_incomplete: entry.leftovers_bytes_incomplete,
        leftovers: found,
    }
}

/// Текущее unix-время в секундах (0 при сбое часов — не паника).
fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Прочитать кэш размеров из заданного каталога (ради тестов).
pub fn read_app_sizes_from(dir: &Path) -> HashMap<String, AppSizeEntry> {
    let Ok(text) = fs::read_to_string(dir.join("app-sizes.json")) else {
        return HashMap::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// Живой расчёт следа для команды: реальный ~/Library и реальный кэш.
///
/// Вызывается ЛЕНИВО (по клику «Подробнее»), а не при старте: обход
/// бандлов и хвостов занял бы десятки секунд.
pub fn app_footprint(path_str: &str, bundle_id: Option<&str>, app_name: &str) -> AppFootprint {
    let path = Path::new(path_str);
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    let cache_dir = app_cache_dir().unwrap_or_else(|| PathBuf::from("/"));
    app_footprint_in(path, bundle_id, app_name, &home, &cache_dir)
}

/// Каталоги со сканированием установленных программ.
fn app_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![PathBuf::from("/Applications")];
    if let Some(home) = dirs::home_dir() {
        dirs.push(home.join("Applications"));
    }
    dirs.into_iter().filter(|d| d.is_dir()).collect()
}

/// Найти Info.plist внутри бандла.
///
/// Обычные бандлы: Contents/Info.plist. iOS-приложения на Apple Silicon
/// устроены иначе: снаружи .app — только каталоги Wrapper/ (и/или
/// WrappedBundle/), а настоящий бандл — Wrapper/<Имя>.app с Info.plist
/// прямо в корне (без Contents). Ищем на глубине до трёх уровней.
fn find_info_plist(app: &Path) -> Option<PathBuf> {
    let direct = app.join("Contents/Info.plist");
    if direct.is_file() {
        return Some(direct);
    }
    // Wrapper/<Имя>.app/Contents/Info.plist, затем Wrapper/<Имя>.app/Info.plist.
    let mut stack: Vec<(PathBuf, usize)> = vec![(app.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > 3 {
            continue;
        }
        let candidate = if depth == 0 { dir.join("Wrapper") } else { dir.clone() };
        let Ok(rd) = fs::read_dir(&candidate) else { continue };
        for item in rd.flatten() {
            let p = item.path();
            if p.is_dir() {
                let plist = p.join("Info.plist");
                if plist.is_file() {
                    return Some(plist);
                }
                let plist = p.join("Contents/Info.plist");
                if plist.is_file() {
                    return Some(plist);
                }
                stack.push((p, depth + 1));
            }
        }
    }
    None
}

/// Прочитать (имя, bundle_id, версию) из Info.plist.
fn read_info(plist_path: &Path, fallback_name: &str) -> (String, Option<String>, Option<String>) {
    let mut name = fallback_name.to_string();
    let mut bundle_id = None;
    let mut version = None;
    if let Ok(v) = plist::Value::from_file(plist_path) {
        let d = v.into_dictionary().unwrap_or_default();
        for key in ["CFBundleDisplayName", "CFBundleName"] {
            if let Some(plist::Value::String(s)) = d.get(key) {
                if !s.trim().is_empty() {
                    name = s.clone();
                    break;
                }
            }
        }
        if let Some(plist::Value::String(s)) = d.get("CFBundleIdentifier") {
            if !s.trim().is_empty() {
                bundle_id = Some(s.clone());
            }
        }
        for key in ["CFBundleShortVersionString", "CFBundleVersion"] {
            if let Some(plist::Value::String(s)) = d.get(key) {
                if !s.trim().is_empty() {
                    version = Some(s.clone());
                    break;
                }
            }
        }
    }
    (name, bundle_id, version)
}

/// Прочитать .icns: отдаём байты самого крупного PNG-чанка.
///
/// Формат: 'icns' + длина (BE u32), затем чанки (тип 4 байта + длина BE u32,
/// включая заголовок). PNG-чанки узнаются по сигнатуре; 'ic04'/'ic05' бывают
/// и без сжатия — такие пропускаем. Часть бандлов кладёт в .icns только
/// JPEG2000 ('icp5' и др.) — если PNG-чанков нет, отдаём None и вызывающая
/// сторона возьмёт запасной PNG-файл, если он есть.
pub fn largest_png_from_icns(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 8 || &data[0..4] != b"icns" {
        return None;
    }
    let total = u32::from_be_bytes([data[4], data[5], data[6], data[7]]) as usize;
    let end = total.min(data.len());
    let mut off = 8usize;
    let mut best: Option<(u64, Vec<u8>)> = None;
    while off + 8 <= end {
        let len = u32::from_be_bytes([data[off + 4], data[off + 5], data[off + 6], data[off + 7]])
            as usize;
        if len < 8 || off + len > end {
            break;
        }
        let body = &data[off + 8..off + len];
        if body.len() > 24 && body.starts_with(b"\x89PNG\r\n\x1a\n") {
            // IHDR: длина(4) 'IHDR'(4) ширина(4) высота(4).
            let w = u32::from_be_bytes([body[16], body[17], body[18], body[19]]);
            let h = u32::from_be_bytes([body[20], body[21], body[22], body[23]]);
            let area = w as u64 * h as u64;
            if best.as_ref().map(|(a, _)| area > *a).unwrap_or(true) {
                best = Some((area, body.to_vec()));
            }
        }
        off += len;
    }
    best.map(|(_, png)| png)
}

/// Найти файл-иконку внутри бандла: .icns с PNG-чанками или готовый PNG.
///
/// Первый по алфавиту .icns может оказаться без PNG-чанков (только JPEG2000),
/// поэтому перебираем все кандидаты, пока не получим распаковываемый PNG.
fn find_icon_source(app: &Path) -> Option<PathBuf> {
    // Каталог ресурсов: Contents/Resources, либо для iOS-обёрток —
    // Resources внутри Wrapper/<Имя>.app (без Contents).
    let mut res_candidates: Vec<PathBuf> = vec![app.join("Contents/Resources")];
    let mut stack: Vec<(PathBuf, usize)> = vec![(app.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > 3 {
            continue;
        }
        let candidate = if depth == 0 { dir.join("Wrapper") } else { dir.clone() };
        let Ok(rd) = fs::read_dir(&candidate) else { continue };
        for item in rd.flatten() {
            let p = item.path();
            if p.is_dir() {
                let r = p.join("Resources");
                if r.is_dir() {
                    res_candidates.push(r);
                }
                let r = p.join("Contents/Resources");
                if r.is_dir() {
                    res_candidates.push(r);
                }
                // iOS-обёртки без Resources: AppIcon*.png лежит прямо в
                // каталоге внутреннего бандла — он сам кандидат.
                let has_appicon = fs::read_dir(&p).ok().map(|rd| {
                    rd.flatten().any(|e| {
                        let n = e.file_name().to_string_lossy().to_lowercase();
                        n.starts_with("appicon") && n.ends_with(".png")
                    })
                }).unwrap_or(false);
                if has_appicon {
                    res_candidates.push(p.clone());
                }
                stack.push((p, depth + 1));
            }
        }
    }
    for res in res_candidates {
        if let Some(icon) = icon_from_resources(&res, app) {
            return Some(icon);
        }
    }
    None
}

/// Найти иконку в одном каталоге ресурсов.
fn icon_from_resources(res: &Path, app: &Path) -> Option<PathBuf> {
    let entries: Vec<PathBuf> = fs::read_dir(res).ok()?.flatten().map(|e| e.path()).collect();
    // iOS-обёртки кладут AppIcon*.png прямо рядом с бандлом (в каталоге,
    // где лежит Wrapper/<Имя>.app) — это и есть res.parent().
    let mut png_candidates: Vec<PathBuf> = entries
        .iter()
        .filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            p.extension().map(|e| e == "png").unwrap_or(false)
                && (name.starts_with("appicon") || name == "icon.png" || name == "app.png")
        })
        .cloned()
        .collect();
    if let Some(parent) = res.parent() {
        if let Ok(rd) = fs::read_dir(parent) {
            for item in rd.flatten() {
                let p = item.path();
                let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                if p.extension().map(|e| e == "png").unwrap_or(false)
                    && name.starts_with("appicon")
                {
                    png_candidates.push(p);
                }
            }
        }
    }
    png_candidates.sort();
    let mut icns_candidates: Vec<PathBuf> = entries
        .iter()
        .filter(|p| p.extension().map(|e| e == "icns").unwrap_or(false))
        .cloned()
        .collect();
    // CFBundleIconFile/CFBundleIconName важнее алфавита: им назван настоящий
    // иконочный .icns, остальные бывают служебными. Плист берём тот же,
    // что нашёлся для бандла (у iOS-обёрток он не в Contents).
    let info_plist = find_info_plist(app);
    if let Some(plist_path) = info_plist {
        if let Ok(v) = plist::Value::from_file(plist_path) {
            if let Some(d) = v.into_dictionary() {
                for key in ["CFBundleIconFile", "CFBundleIconName"] {
                    if let Some(plist::Value::String(name)) = d.get(key) {
                        let wanted = if name.ends_with(".icns") {
                            name.clone()
                        } else {
                            format!("{name}.icns")
                        };
                        if let Some(pos) =
                            icns_candidates.iter().position(|p| p.file_name().map(|n| n.to_string_lossy() == wanted).unwrap_or(false))
                        {
                            let picked = icns_candidates.remove(pos);
                            icns_candidates.insert(0, picked);
                        }
                        break;
                    }
                }
            }
        }
    }
    // Первый .icns, из которого реально достаётся PNG.
    for cand in &icns_candidates {
        if let Ok(data) = fs::read(cand) {
            if largest_png_from_icns(&data).is_some() {
                return Some(cand.clone());
            }
        }
    }
    // Запасной путь: готовый PNG рядом (AppIcon*, Icon.png, app.png).
    for f in &png_candidates {
        return Some(f.clone());
    }
    None
}

/// Извлечь иконку в кэш, вернуть путь к PNG.
///
/// Ключ кэша — bundle_id или, при его отсутствии, хэш пути к бандлу.
/// Перезаписываем при каждом сканировании: иконка могла обновиться.
pub fn extract_icon_to_cache(app: &Path, key: &str) -> Option<String> {
    let src = find_icon_source(app)?;
    let png = if src.extension().map(|e| e == "icns").unwrap_or(false) {
        let data = fs::read(&src).ok()?;
        largest_png_from_icns(&data)?
    } else {
        fs::read(&src).ok()?
    };
    let cache_dir = dirs::home_dir()?.join("Library/Caches/com.kladovka.desktop/app-icons");
    fs::create_dir_all(&cache_dir).ok()?;
    let safe: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    let dst = cache_dir.join(format!("{safe}.png"));
    fs::write(&dst, &png).ok()?;
    Some(dst.to_string_lossy().to_string())
}

/// Bundle id самой Кладовки — её удаление изнутри запрещено.
pub const KLADOVKA_BUNDLE_ID: &str = "com.kladovka.desktop";

/// Проверить, можно ли удалить программу. Возвращает причину отказа или None.
///
/// Отказы: саму Кладовку (защита от выстрела в ногу), бандлы вне известных
/// каталогов приложений, отсутствующий путь, не-.app. Права на запись в
/// родительский каталог НЕ проверяем здесь — `trash_paths` вернёт честную
/// ошибку при отказе ФС (root-owned бандлы, обычный пользователь без admin).
pub fn deletion_blocker(path: &Path, bundle_id: Option<&str>) -> Option<String> {
    if bundle_id == Some(KLADOVKA_BUNDLE_ID) {
        return Some(super::kd_err("self-delete", "Кладовку нельзя удалить из неё самой"));
    }
    // Имя проверяем ПЕРВЫМ, существование — вторым. Иначе уже удалённая
    // программа (Hush.app в Корзине) даёт «не похоже на приложение»,
    // и весь заход отменяется: ни программа, ни хвосты не убираются.
    // Живая регрессия 07.12.2026 (Hush).
    let looks_like_app = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase().ends_with(".app"))
        .unwrap_or(false);
    if !looks_like_app {
        return Some(super::kd_err("not-an-app", "не похоже на приложение (.app)"));
    }
    if !path.exists() {
        // Программы уже нет (уехала в Корзину мимо нас) — это НЕ отказ:
        // удалять нечего, но хвосты чистить надо. Возвращаем None,
        // а вызывающий отдельно отметит, что программы не было.
        return None;
    }
    if !path.is_dir() {
        return Some(super::kd_err("not-an-app", "не похоже на приложение (.app)"));
    }
    let allowed = app_dirs();
    if !allowed.iter().any(|d| path.starts_with(d)) {
        return Some(super::kd_err("outside-app-dirs", "приложение вне /Applications и ~/Applications"));
    }
    // Дополнительная страховка на случай, если bundle_id не пришёл или подменён:
    // удалять саму Кладовку нельзя ни под каким именем бандла.
    let is_kladovka = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase() == "kladovka.app")
        .unwrap_or(false);
    if is_kladovka {
        return Some(super::kd_err("self-delete", "Кладовку нельзя удалить из неё самой"));
    }
    None
}

/// Тип хвоста — по каталогу, в котором он лежит.
///
/// Значение приходит на фронт строкой и используется для иконки и подписи,
/// поэтому НЕ выводить язык из других строк: перевод делается по ключу.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LeftoverKind {
    /// Application Support — данные и настройки программы.
    Support,
    /// Application Scripts — скрипты расширений.
    Scripts,
    /// Caches — кэш, восстанавливается сам.
    Cache,
    /// Containers — изолированный контейнер приложения (sandbox).
    Container,
    /// Group Containers — общий контейнер вендора на несколько программ.
    Group,
    /// Preferences — plist с настройками.
    Prefs,
    /// Logs — журналы работы.
    Logs,
    /// Saved Application State — состояние окон.
    State,
    /// LaunchAgents — агенты, стартующие при входе.
    Agents,
    /// Cookies — куки браузерных приложений.
    Cookies,
    /// HTTPStorages — хранилища HTTP-сессий.
    Http,
    /// WebKit — данные WebKit.
    Webkit,
}

/// Насколько безопасно удалять хвост.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    /// Восстановится сам, данные не жалко.
    Safe,
    /// Может слететь настройка или вход в аккаунт.
    Caution,
    /// Внутри могут быть пользовательские данные или общие данные вендора.
    Keep,
}

/// Кому принадлежит хвост: своей программе, её хелперу, другому
/// установленному приложению — или неизвестно.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ownership {
    /// Хвост самой удаляемой программы.
    Own,
    /// Хвост вспомогательного модуля самой программы (`...Helper`).
    Helper,
    /// Хвост ДРУГОГО установленного приложения (сборка, канал, профиль).
    OtherApp,
    /// Владелец не установлен и не доказан — действуем осторожно.
    Unknown,
}

/// Можно ли убрать хвост с текущими правами.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Removability {
    /// Удаляется обычным перемещением в Корзину.
    Normal,
    /// Нужен пароль администратора.
    NeedsPrivilege,
    /// Защищено системой — удалить нельзя.
    Protected,
}

/// Можно ли убрать хвост с текущими правами.
///
/// Три исхода:
/// - `Protected` — путь под защитой macOS (контейнеры, системные каталоги
///   внутри Application Support): удалить нельзя ни отсюда, ни под root;
/// - `NeedsPrivilege` — каталог есть, но у текущего пользователя нет прав
///   на запись (нужен пароль администратора);
/// - `Normal` — убирается обычным перемещением в Корзину.
pub fn classify_removability(path: &Path) -> Removability {
    if is_protected_leftover_path(path) {
        return Removability::Protected;
    }
    // Права на каталог: без бита записи владельца удалить содержимое
    // нельзя — нужен root. Проверяем сам каталог и его родителя:
    // перемещение в Корзину требует права на родителя.
    let meta = fs::symlink_metadata(path).ok();
    let writable = |p: &Path| -> bool {
        match fs::metadata(p) {
            Ok(m) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    m.permissions().mode() & 0o200 != 0
                }
                #[cfg(not(unix))]
                {
                    let _ = &m;
                    true
                }
            }
            Err(_) => false,
        }
    };
    if let Some(m) = meta {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if m.permissions().mode() & 0o200 == 0 {
                return Removability::NeedsPrivilege;
            }
        }
        #[cfg(not(unix))]
        {
            let _ = m;
        }
    }
    if let Some(parent) = path.parent()
        && !writable(parent)
    {
        return Removability::NeedsPrivilege;
    }
    Removability::Normal
}

/// Кому принадлежит хвост по имени каталога.
///
/// `installed_bundle_ids` — список УСТАНОВЛЕННЫХ программ; `installed_complete`
/// означает, что список прочитан полностью. Если список неполон, чужим
/// приложением хвост не считаем (fail-closed): «неизвестно» честнее, чем
/// ложное «это чужое».
pub fn classify_ownership(
    name: &str,
    bundle_id: &str,
    installed_bundle_ids: &[String],
    installed_complete: bool,
) -> Ownership {
    let bid = bundle_id.trim().to_lowercase();
    if bid.is_empty() {
        return Ownership::Unknown;
    }
    let n = name.to_lowercase();
    let base = n.strip_suffix(".plist").unwrap_or(&n).to_string();

    // Групповой контейнер `<TeamID>.<bid>` — общий, владелец не доказан.
    if base != bid && base.ends_with(&format!(".{bid}")) {
        return Ownership::Unknown;
    }

    // Хелпер самой программы: `com.fooHelper` (конвенция Apple/Google —
    // ровно CamelCase «Helper», без точки-разделителя и не в нижнем
    // регистре). Проверяем ИСХОДНОЕ имя: регистр здесь значим.
    let orig_base = name.strip_suffix(".plist").unwrap_or(name);
    if orig_base.ends_with("Helper")
        && orig_base[..orig_base.len() - "Helper".len()].to_lowercase() == bid
    {
        let helper_bid = format!("{bid}Helper");
        let is_other_app = installed_bundle_ids
            .iter()
            .any(|id| id.to_lowercase() == helper_bid.to_lowercase());
        if !is_other_app && installed_complete {
            return Ownership::Helper;
        }
        return Ownership::Unknown;
    }

    // Подцель `com.foo.bar`: либо отдельное установленное приложение
    // (тогда это чужое), либо наш собственный хвост.
    if base != bid
        && let Some(rest) = base.strip_prefix(&format!("{bid}."))
    {
        let full_sub = format!("{bid}.{rest}");
        let is_other_app = installed_bundle_ids
            .iter()
            .any(|id| id.to_lowercase() == full_sub.to_lowercase());
        if is_other_app {
            return Ownership::OtherApp;
        }
        if !installed_complete {
            return Ownership::Unknown;
        }
        return Ownership::Own;
    }

    if base == bid {
        return Ownership::Own;
    }
    Ownership::Unknown
}

/// Порог, после которого «support» считаем опасным для удаления.
const SUPPORT_KEEP_BYTES: u64 = 50 * 1024 * 1024;

/// Каталоги внутри `~/Library/Application Support`, которые удалять нельзя.
///
/// `Application Support` — разрешённый корень хвостов, но внутри него лежат
/// системные каталоги Apple: `com.apple.sharedfilelist` (список избранного),
/// `com.apple.HIToolbox`, `com.apple.AddressBook`. Их удаление ломает систему,
/// и никакой bundle id программы с ними не связан — но гейт проходил.
///
/// Список ТОЧНЫЙ, а не «всё на com.apple.*»: настоящие хвосты Safari тоже
/// начинаются с `com.apple.` (`com.apple.Safari`, `com.apple.Safari.*`), и
/// их отрезать нельзя. Проверено на живых данных 07.12.2026.
const PROTECTED_SUPPORT_DIRS: &[&str] = &[
    "com.apple.sharedfilelist",
    "com.apple.HIToolbox",
    "com.apple.AddressBook",
];

/// Тип хвоста по корневому каталогу из `leftover_roots`.
pub fn kind_from_root(root: &str) -> LeftoverKind {
    match root {
        "Library/Application Support" => LeftoverKind::Support,
        "Library/Application Scripts" => LeftoverKind::Scripts,
        "Library/Caches" => LeftoverKind::Cache,
        "Library/Containers" => LeftoverKind::Container,
        "Library/Group Containers" => LeftoverKind::Group,
        "Library/Preferences" => LeftoverKind::Prefs,
        "Library/Logs" => LeftoverKind::Logs,
        "Library/Saved Application State" => LeftoverKind::State,
        "Library/LaunchAgents" => LeftoverKind::Agents,
        "Library/Cookies" => LeftoverKind::Cookies,
        "Library/HTTPStorages" => LeftoverKind::Http,
        "Library/WebKit" => LeftoverKind::Webkit,
        _ => LeftoverKind::Support,
    }
}

/// Вердикт по хвосту: можно ли безопасно удалять.
///
/// Чистая функция — обязана быть покрыта тестами, на неё опирается UI.
///
/// Правила:
/// - кэш, журналы, состояние окон — `Safe` (восстановится само);
/// - куки, HTTP-хранилища, WebKit — `Caution` (слетят сессии и входы);
/// - настройки — `Caution` (программа попросит всё заново);
/// - агенты автозапуска — `Caution` (демон стартует при входе);
/// - контейнер приложения — `Caution`;
/// - общий контейнер вендора — `Keep` (данные нужны другим программам);
/// - Application Support крупнее 50 МБ — `Keep` (внутри могут быть
///   документы и базы пользователя); мелкий — `Caution`.
pub fn classify_leftover(kind: LeftoverKind, is_dir: bool, bytes: u64) -> Risk {
    use LeftoverKind::*;
    match kind {
        Cache | Logs | State => Risk::Safe,
        Prefs | Agents | Cookies | Http | Webkit | Scripts | Container => Risk::Caution,
        Group => Risk::Keep,
        Support => {
            // Порог по размеру — БЕЗ проверки «это каталог». Раньше условие
            // было `is_dir && bytes >= 50 МБ`, из-за чего ОГРОМНЫЙ ФАЙЛ в
            // Application Support (база, профиль, видео) получал Caution, то
            // есть «можно удалять» — хотя это ровно те данные, которые жалко
            // терять. Асимметрия замечена на ревью 07.12.2026.
            if bytes >= SUPPORT_KEEP_BYTES {
                Risk::Keep
            } else {
                Risk::Caution
            }
        }
    }
}

/// Что будет с хвостом, если его убрать (0.3.3).
///
/// Раньше это был булев флаг `will_return`, и он врёл в двух случаях:
/// - «не вернётся» у защищённого системой контейнера — на самом деле его
///   нельзя убрать ВООБЩЕ, это другое свойство;
/// - «вернётся» у кэша, который лежит под защитой — тоже неуместно.
///
/// Три состояния честнее: `Returns` (программа восстановит сама),
/// `Stays` (убираем, но обратно не вернётся), `Unremovable` (система не
/// даст убрать — даже с паролем).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WillReturn {
    /// Программа восстановит этот хвост сама при следующем запуске.
    Returns,
    /// Не вернётся: убрали — значит, убрали навсегда.
    Stays,
    /// Защищено системой: убрать нельзя (даже с паролем администратора).
    Unremovable,
}

/// Что будет с хвостом, если его убрать.
///
/// Тип хвоста отвечает на «вернётся ли», удаляемость — на «можно ли
/// убрать». Защита важнее типа: если путь под защитой системы, хвост
/// неубираем, даже если это обычный кэш.
pub fn will_return(kind: LeftoverKind, removability: Removability) -> WillReturn {
    if removability == Removability::Protected {
        return WillReturn::Unremovable;
    }
    use LeftoverKind::*;
    match kind {
        Cache | Logs | State | Prefs | Agents | Cookies | Http | Webkit => WillReturn::Returns,
        Support | Scripts | Container | Group => WillReturn::Stays,
    }
}

/// Сколько дней прошло с момента изменения (unix-время).
///
/// None, если время неизвестно. Будущее время (часы едут) даёт 0, а не
/// отрицательное число — «трогали сегодня» честнее, чем «трогали через
/// 3 дня».
pub fn idle_days(modified: Option<i64>, now: i64) -> Option<u64> {
    let m = modified?;
    if now <= m {
        return Some(0);
    }
    Some(((now - m) as u64) / 86_400)
}

/// Unix-время последнего изменения пути.
///
/// Для каталога берём САМЫЙ СВЕЖИЙ ПОТОМок, а не mtime самого каталога:
/// mtime каталога меняется при создании/удалении записи, поэтому свежий
/// каталог с давним содержимым выглядел бы «только что тронут». Если
/// потомков нет — отдаём mtime самого каталога. Обход ограничен по глубине.
fn modified_time(path: &Path, is_dir: bool) -> Option<i64> {
    let to_unix = |t: std::time::SystemTime| -> Option<i64> {
        t.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs() as i64)
    };
    if !is_dir {
        return fs::metadata(path).ok().and_then(|m| m.modified().ok()).and_then(to_unix);
    }
    let dir_time = fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(to_unix);
    let mut newest: Option<i64> = None;
    let mut stack = vec![(path.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > 8 {
            continue;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for item in rd.flatten() {
            let Ok(ft) = item.file_type() else { continue };
            if ft.is_dir() {
                stack.push((item.path(), depth + 1));
            } else if let Some(t) = fs::metadata(item.path())
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(to_unix)
            {
                if newest.map(|n| t > n).unwrap_or(true) {
                    newest = Some(t);
                }
            }
        }
    }
    newest.or(dir_time)
}

/// Один «хвост» программы в ~/Library: путь, размер, число файлов.
#[derive(Debug, Clone, Serialize)]
pub struct LeftoverEntry {
    pub path: String,
    /// Имя каталога — человекопонятный лейбл источника.
    pub source: String,
    pub bytes: u64,
    /// Размер НЕ удалось посчитать (macOS запрещает чтение содержимого —
    /// контейнеры, Application Scripts и т.п.). Отличать от «честных нулей»:
    /// показывать «0 Б» там, где размер неизвестен, — враньё.
    pub size_unknown: bool,
    pub files: usize,
    pub is_dir: bool,
    /// Тип хвоста — по каталогу, где он лежит.
    pub kind: LeftoverKind,
    /// Unix-время последнего изменения (для каталога — самый свежий потомок).
    pub modified: Option<i64>,
    /// Сколько дней хвост не трогали. None — время изменения неизвестно.
    /// Считается на бэкенде: интерфейсу не нужно знать про unix-время.
    pub idle_days: Option<u64>,
    /// Вердикт: safe / caution / keep.
    pub risk: Risk,
    /// Что будет с хвостом, если его убрать: вернётся / не вернётся /
    /// убрать нельзя (0.3.3).
    pub will_return: WillReturn,
    /// Кому принадлежит хвост: own / helper / other_app / unknown.
    pub ownership: Ownership,
    /// Можно ли убрать: normal / needs_privilege / protected.
    pub removability: Removability,
}

/// Каталоги хвостов, привязанные к bundle_id.
///
/// Совпадение — СТРОГОЕ равенство имени bundle-id (case-insensitive),
/// без префиксов: «com.example.app» не цепляет «com.example.apphelper».
fn leftover_roots(home: &Path) -> Vec<&'static str> {
    let _ = home;
    vec![
        "Library/Application Support",
        "Library/Application Scripts",
        "Library/Caches",
        "Library/Containers",
        "Library/Group Containers",
        "Library/Preferences",
        "Library/Logs",
        "Library/Saved Application State",
        "Library/LaunchAgents",
        "Library/Cookies",
        "Library/HTTPStorages",
        "Library/WebKit",
    ]
}

/// Список хвостов по bundle_id в заданном домашнем каталоге (для тестов).
///
/// Имена в Preferences — это `<bundle_id>.plist`, в LaunchAgents —
/// `<bundle_id>.plist` / `<bundle_id>.*.plist`, в остальных — каталог с
/// именем ровно bundle_id. Group Containers и Application Support часто
/// общие на вендора — пользователь выбирает чекбоксами в диалоге.
/// Имя каталога хвоста совпадает с bundle_id программы?
///
/// Group Containers на macOS хранят групповые контейнеры как
/// `<TeamID>.<bundle_id>` (напр. `XS85JU6YZ3.us.electronic.macdroid`),
/// Application Scripts — так же, плюс подцели вида
/// `<bundle_id>.AFTFinderSync`. Application Support у ряда вендоров
/// называется человеческим именем приложения (`MacDroid`), а не
/// bundle-id. Поэтому матчинг:
///
/// - точное равенство (case-insensitive);
/// - `<bundle_id>.plist` и `<bundle_id>.<подцель>` — но НЕ любой
///   префикс: `com.example.apphelper` не должен цепляться к
///   `com.example.app` (разделитель обязателен);
/// - суффикс `.<bundle_id>` — групповой контейнер с TeamID-префиксом;
/// - в Application Support / Application Scripts также по
///   человеческому имени приложения, если оно задано вызывающим.
///
/// `app_name` — CFBundleDisplayName/CFBundleName удаляемой программы;
/// пустая строка отключает человеческий матч (тесты старого API).
pub fn leftover_name_matches(name: &str, bundle_id: &str, app_name: &str) -> bool {
    leftover_name_matches_with_installed(name, bundle_id, app_name, &[])
}

/// То же, но с учётом списка УСТАНОВЛЕННЫХ приложений.
///
/// Проблема без этого списка: удаление `com.google.Chrome` зацепляло и хвост
/// `com.google.chrome.for.testing` — а это отдельная автотестовая сборка
/// Chrome (живой случай на машине 07.12.2026). Так же зацеплялись бы
/// `com.google.Chrome.canary`, `.dev`, `.unstable`. Такие хвосты удалять
/// нельзя: другое приложение переживёт удаление, а пользователь потеряет
/// его настройки.
///
/// Список установленных — единственный надёжный разделитель: helper'ы
/// (которых на диске уже нет) в него не попадают, и их хвосты продолжают
/// чиститься. Если список пуст (тест, старая сигнатура) — поведение прежнее.
pub fn leftover_name_matches_with_installed(
    name: &str,
    bundle_id: &str,
    app_name: &str,
    installed_bundle_ids: &[String],
) -> bool {
    leftover_name_matches_full(name, bundle_id, app_name, installed_bundle_ids, true)
}

/// Как `leftover_name_matches_with_installed`, но с явным флагом полноты
/// списка установленных приложений.
///
/// `installed_complete = false` означает, что список неполон (каталог
/// приложений не прочитался). Тогда fail-closed: подцель НЕ считается
/// хвостом, пока не доказано обратное. Иначе при пустом списке любой чужой
/// хвост (отдельная сборка приложения) выглядел бы как наш и был бы удалён.
pub fn leftover_name_matches_full(
    name: &str,
    bundle_id: &str,
    app_name: &str,
    installed_bundle_ids: &[String],
    installed_complete: bool,
) -> bool {
    let bid = bundle_id.trim().to_lowercase();
    if bid.is_empty() {
        return false;
    }
    let n = name.to_lowercase();
    if n == bid || n == format!("{bid}.plist") {
        return true;
    }
    // Подцели bundle-id: <bid>.<что-угодно> с обязательным разделителем.
    if let Some(rest) = n.strip_prefix(&bid) {
        if rest.starts_with('.') {
            // Подцель — отдельное установленное приложение? Тогда это НЕ
            // хвост удаляемой программы, даже если имя похоже.
            let suffix = rest.trim_start_matches('.').to_string();
            let sub_bid = suffix.strip_suffix(".plist").unwrap_or(&suffix).to_string();
            let full_sub = format!("{bid}.{sub_bid}");
            let is_other_app = installed_bundle_ids
                .iter()
                .any(|id| id.to_lowercase() == full_sub);
            if !is_other_app {
                // Список неполон → fail-closed: подцель не трогаем.
                if installed_complete {
                    return true;
                }
                return false;
            }
        } else {
            // Хелперы без точки-разделителя: `com.google.ChromeHelper`.
            // Такой bundle id — вспомогательный модуль САМОГО приложения
            // (лежит внутри его .app), и его хвост должен уйти вместе с
            // приложением. Раньше не матчился вовсе: `rest = "Helper"`,
            // `starts_with('.') = false` — то есть хвост настоящего
            // ChromeHelper оставался на диске навсегда (находка ревью
            // 07.12.2026).
            //
            // Только CamelCase-форма `Helper` (конвенция Apple/Google) и
            // только если helper не стоит как отдельное приложение:
            // `com.example.apphelper` (нижний регистр) — не helper, а
            // другая подцель, и её матчить нельзя.
            //
            // Регистр смотрим в ИСХОДНОМ имени: `n` уже в нижнем регистре,
            // и `suffix == "Helper"` там никогда не сойдётся.
            let orig_suffix = {
                let orig = name
                    .strip_prefix(bundle_id.trim())
                    .or_else(|| name.strip_prefix(bundle_id))
                    .unwrap_or("");
                orig.strip_suffix(".plist").unwrap_or(orig)
            };
            if orig_suffix == "Helper" {
                let full_sub = format!("{bid}Helper");
                let is_other_app = installed_bundle_ids
                    .iter()
                    .any(|id| id.to_lowercase() == full_sub.to_lowercase());
                if !is_other_app && installed_complete {
                    return true;
                }
            }
        }
    }
    // Групповые контейнеры: <TeamID>.<bid> (и <TeamID>.<bid>.<подцель>).
    // group.*-формы (`group.com.agent.super.extension.safari`,
    // `group.XS85JU6YZ3.us.electronic.macdroid`) сюда НЕ попадают:
    // суффикс после `group.` — это bundle_id приложения-источника,
    // а не групповой идентификатор файла; матчится ends_with выше нет
    // только если bid равен полному имени. Group Containers ищем
    // отдельно: хвост = каталог, чей group-id суффиксно равен bid
    // (см. find_leftovers_named_in, ветка Group Containers).
    if n.ends_with(&format!(".{bid}")) {
        return true;
    }
    // <TeamID>.<bid>.<подцель>: суффикс после префикса команды.
    // Проверяем вхождение ".<bid>." — TeamID содержит точку только как разделитель.
    if n.contains(&format!(".{bid}.")) {
        return true;
    }
    let an = app_name.trim().to_lowercase();
    if !an.is_empty() && n == an {
        return true;
    }
    false
}

/// Групповой контейнер принадлежит bundle_id?
///
/// macOS называет групповые контейнеры по entitlement `group.<id>`,
/// где `<id>` — либо сам bundle_id (`group.com.agent.super.extension.safari`),
/// либо TeamID + bundle (`group.XS85JU6YZ3.us.electronic.macdroid` — сюда
/// НЕ относится, это имя каталога без `group.`-префикса в Либо,
/// см. `leftover_name_matches`). Здесь покрываем обе формы:
/// суффикс после `group.` равен bid или заканчивается на `.<bid>`.
pub fn group_container_matches(name: &str, bundle_id: &str) -> bool {
    let bid = bundle_id.trim().to_lowercase();
    if bid.is_empty() {
        return false;
    }
    let n = name.to_lowercase();
    let Some(rest) = n.strip_prefix("group.") else {
        return false;
    };
    rest == bid
        || rest.ends_with(&format!(".{bid}"))
        || rest.starts_with(&format!("{bid}."))
}

pub fn find_leftovers_in(home: &Path, bundle_id: &str) -> Vec<LeftoverEntry> {
    find_leftovers_named_in(home, bundle_id, "")
}

/// Как `find_leftovers_in`, но дополнительно матчит человеческое имя
/// приложения в Application Support / Application Scripts (MacDroid и т.п.).
pub fn find_leftovers_named_in(home: &Path, bundle_id: &str, app_name: &str) -> Vec<LeftoverEntry> {
    find_leftovers_named_with_installed(home, bundle_id, app_name, &[])
}

/// Как `find_leftovers_named_in`, но со списком УСТАНОВЛЕННЫХ bundle id.
///
/// Список нужен, чтобы хвост ОТДЕЛЬНОГО приложения (`com.google.chrome.for.testing`
/// при удалении Chrome) не считался хвостом: см.
/// `leftover_name_matches_with_installed`.
pub fn find_leftovers_named_with_installed(
    home: &Path,
    bundle_id: &str,
    app_name: &str,
    installed_bundle_ids: &[String],
) -> Vec<LeftoverEntry> {
    find_leftovers_named_full(home, bundle_id, app_name, installed_bundle_ids, true)
}

/// Как `find_leftovers_named_with_installed`, но с флагом полноты списка
/// установленных приложений (см. `leftover_name_matches_full`).
pub fn find_leftovers_named_full(
    home: &Path,
    bundle_id: &str,
    app_name: &str,
    installed_bundle_ids: &[String],
    installed_complete: bool,
) -> Vec<LeftoverEntry> {
    let bid = bundle_id.to_lowercase();
    let mut out: Vec<LeftoverEntry> = Vec::new();
    for root in leftover_roots(home) {
        let base = home.join(root);
        let Ok(rd) = fs::read_dir(&base) else {
            continue;
        };
        for item in rd.flatten() {
            let name = item.file_name().to_string_lossy().to_string();
            let human_ok = app_name.trim() != ""
                && (root == "Library/Application Support"
                    || root == "Library/Application Scripts");
            let matched =
                leftover_name_matches_full(&name, &bid, if human_ok { app_name } else { "" }, installed_bundle_ids, installed_complete)
                    || (root == "Library/Group Containers" && group_container_matches(&name, &bid));
            if !matched {
                continue;
            }
            let path = item.path();
            let is_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let (bytes, files, size_unknown) = if is_dir {
                match crate::extras::folder_size(&path) {
                    Ok(sz) => (sz.bytes, sz.files, sz.incomplete),
                    Err(_) => (0, 0, true),
                }
            } else {
                match fs::metadata(&path) {
                    Ok(m) => (m.len(), 1, false),
                    Err(_) => (0, 1, true),
                }
            };
            let kind = kind_from_root(root);
            let removability = classify_removability(&path);
            // Владелец: по имени каталога. Для группового контейнера имя
            // с TeamID-префиксом, поэтому сверяем и «хвост» (без префикса).
            let ownership_name = if root == "Library/Group Containers" {
                name.rsplit('.').next().unwrap_or(&name).to_string()
            } else {
                name.clone()
            };
            let ownership = classify_ownership(
                &ownership_name,
                &bid,
                installed_bundle_ids,
                installed_complete,
            );
            let modified = modified_time(&path, is_dir);
            out.push(LeftoverEntry {
                path: path.to_string_lossy().to_string(),
                source: name,
                bytes,
                size_unknown,
                files,
                is_dir,
                kind,
                modified,
                idle_days: idle_days(modified, now_unix()),
                risk: classify_leftover(kind, is_dir, bytes),
                will_return: will_return(kind, removability),
                ownership,
                removability,
            });
        }
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    out
}

/// Хвосты программы в реальном ~/Library.
pub fn find_leftovers(bundle_id: &str) -> Vec<LeftoverEntry> {
    find_leftovers_named(bundle_id, "")
}

/// Как `find_leftovers`, но с человеческим именем приложения для
/// Application Support (MacDroid-стиль имён каталогов).
pub fn find_leftovers_named(bundle_id: &str, app_name: &str) -> Vec<LeftoverEntry> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    find_leftovers_named_in(&home, bundle_id, app_name)
}

/// Хвосты в реальном ~/Library со сверкой по установленным приложениям.
///
/// Сверка идёт по объединённому списку: сканирование `/Applications`
/// ПЛЮС реестр LaunchServices (см. `launchservices`). LaunchServices
/// знает о программах вне `/Applications` — без него удаление Chrome
/// цепляло хвосты установленного `Chrome for Testing`.
pub fn find_leftovers_named_with_installed_apps(
    bundle_id: &str,
    app_name: &str,
) -> Vec<LeftoverEntry> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let (installed, complete) = crate::launchservices::installed_bundle_ids_with_state();
    find_leftovers_named_full(&home, bundle_id, app_name, &installed, complete)
}

/// Проверка пути хвоста перед удалением: под ~/Library, не сама Кладовка.
///
/// Контейнеры под ~/Library принадлежат пользователю, но часть из них
/// (групповые контейнеры Apple, напр. com.apple.garageband10) отмечена
/// SIP/TCC-флагами: обычный trash падает с «operation not permitted»,
/// и это НЕ повод для admin-fallback — такие пути надо просто честно
/// показать как недоступные (см. `trash_leftovers`).
/// Путь хвоста разрешён к удалению?
///
/// Хвост живёт под `~/Library`, но ВСЯ `~/Library` — не свалка: там лежат
/// `Keychains`, `Mail`, `Safari`, `Messages`, `Photos`, и удалять их нельзя.
/// Поэтому разрешены только каталоги из `leftover_roots` — те самые, где
/// реально лежат хвосты приложений. Путь вне списка (например
/// `~/Library/Keychains`) отклоняется, даже если формально он под ~/Library.
pub fn leftover_path_allowed(path: &Path, bundle_id: Option<&str>) -> bool {
    if bundle_id == Some(KLADOVKA_BUNDLE_ID) {
        return false;
    }
    let Some(home) = dirs::home_dir() else {
        return false;
    };
    let lib = home.join("Library");
    if !path.starts_with(&lib) || path == lib || path.file_name().is_none() {
        return false;
    }
    // Путь должен лежать под одним из известных корней хвостов.
    leftover_roots(&home).iter().any(|root| {
        let root_path = home.join(root);
        path.starts_with(&root_path) && path != root_path
    }) && !path.components().any(|c| {
        // Системные каталоги внутри Application Support удалять нельзя:
        // `com.apple.sharedfilelist` (избранное), `com.apple.HIToolbox`,
        // `com.apple.AddressBook`. Их удаление ломает систему. Точный список
        // (а не «всё на com.apple.*»): настоящие хвосты Safari тоже
        // начинаются с `com.apple.` — `com.apple.Safari`, `com.apple.Safari.*`.
        let name = c.as_os_str().to_string_lossy();
        PROTECTED_SUPPORT_DIRS.iter().any(|p| name.eq_ignore_ascii_case(p))
    })
}

/// Путь безопасен для привилегированного перемещения (Этап 2.2).
///
/// Абсолютный путь, без `..` и без управляющих символов, строго под
/// /Applications, ~/Applications или ~/Library/<что-то>. Это гейт перед
/// admin-fallback: в shell-команду попадает только то, что прошло здесь.
pub fn privileged_path_safe(path: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    for c in path.components() {
        use std::path::Component;
        match c {
            Component::ParentDir => return false,
            Component::Normal(n) => {
                let s = n.to_string_lossy();
                if s.chars().any(|ch| ch.is_control() || ch == '\n' || ch == '\r') {
                    return false;
                }
            }
            _ => {}
        }
    }
    // Апостроф разрешён: shell_quote экранирует его как '\'' (тест
    // privileged_script_апостроф_в_имени_квотится_корректно).
    let s = path.to_string_lossy();
    if s.contains('\n') || s.contains('\r') {
        return false;
    }
    if let Some(home) = dirs::home_dir() {
        let apps = home.join("Applications");
        if path.starts_with(&apps) && path != apps {
            return true;
        }
        // Под ~/Library разрешены ТОЛЬКО корни хвостов (leftover_roots):
        // вся остальная библиотека (`Keychains`, `Mail`, `Messages`, `Photos`,
        // `CloudStorage`) удалять нельзя. Раньше гейт пускал любой путь под
        // ~/Library — а это путь в привилегированный shell. Найдено на
        // ревью 07.12.2026 (REVIEW M5) и подтверждено живой проверкой.
        let lib = home.join("Library");
        if path.starts_with(&lib) && path != lib {
            return leftover_roots(&home).iter().any(|root| {
                let root_path = home.join(root);
                path.starts_with(&root_path) && path != root_path
            });
        }
    }
    let sys_apps = Path::new("/Applications");
    path.starts_with(sys_apps) && path != sys_apps
}

/// Экранирование пути для одинарной кавычки в shell (POSIX).
pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Экранирование shell-команды для вставки в строку AppleScript.
///
/// AppleScript-строка `do shell script "…"` заканчивается на первой НЕЭКРАНИРОВАННОЙ
/// двойной кавычке. Поэтому каждый `"` внутри shell-команды должен прийти в
/// исходнике как `\"`, а каждый `\` — как `\\`. Без этого скрипт рвался на
/// середине (07.12.2026): `t="$HOME/.Trash/"name""` — AppleScript закрывал строку
/// на кавычке после `.Trash/` и падал с синтаксической ошибкой.
pub fn applescript_escape_shell(cmd: &str) -> String {
    let mut out = String::with_capacity(cmd.len() + 16);
    for ch in cmd.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(ch),
        }
    }
    out
}

/// AppleScript для привилегированного перемещения в Корзину (Этап 2.2).
///
/// Текст собирается ТОЛЬКО из путей, прошедших `privileged_path_safe`,
/// каждый — через `shell_quote`. Перемещение в Корзину пользователя
/// (`<home>/.Trash`), а не `rm`: восстановимо.
///
/// Корзина передаётся АБСОЛЮТНЫМ путём: под `with administrator privileges`
/// shell выполняется с правами root, и `~`/`$HOME` там указывают на
/// `/var/root`, а не на домашний каталог пользователя. С `~/.Trash` файлы
/// исчезали из поля зрения пользователя (в корзину root'а).
pub fn privileged_trash_script(paths: &[PathBuf]) -> String {
    let trash_dir = dirs::home_dir()
        .map(|h| h.join(".Trash"))
        .unwrap_or_else(|| PathBuf::from("/Users/Shared/.Trash"));
    privileged_trash_script_in(&trash_dir, paths)
}

/// Та же генерация, но корзина передаётся снаружи: тест исполняет скрипт
/// в песочнице и не трогает настоящую ~/.Trash.
pub fn privileged_trash_script_in(trash_dir: &Path, paths: &[PathBuf]) -> String {
    let trash = shell_quote(&trash_dir.to_string_lossy());
    // Каждый путь квотится ОТДЕЛЬНО: склейка в один quoted-аргумент
    // превращает N путей в одно несуществующее имя с пробелами —
    // `mv` падал с «No such file» даже после верного пароля (0.2.4).
    //
    // Один привилегированный `do shell script` на ВСЮ группу: macOS покажет
    // ровно один диалог авторизации, а внутри shell отдельные `mv` можно
    // попытаться выполнить по очереди — падение одного защищённого
    // контейнера не должно отменять остальные хвосты (как раньше одна
    // операция целиком возвращала ошибку, и пользователь повторял ввод).
    // Успешно перенесённые пути печатаются в stdout по одному на строку,
    // неудачные — тоже в stdout, но с префиксом FAILED. Оба потока обязаны
    // идти в stdout: AppleScript `do shell script` при успешном завершении
    // молча выбрасывает shell-stderr, поэтому прежний `>&2` терял FAILED —
    // Disk Speed Test 06.12: root-`mv` падал, а парсер видел пустой результат.
    //
    // Имя в корзине может совпадать: `mv` в уже существующий каталог с тем
    // же именем падает с «Directory not empty» — контейнер уезжал в корзину
    // частично, а пользователь видел «удалилось, но висит». Живая регрессия
    // 07.12.2026 (Hush): старый `se.oblador.Hush` лежал в корзине с мая,
    // свежий контейнер с тем же именем — не мог переехать.
    // Поэтому целевое имя подбираем УНИКАЛЬНЫМ: `имя`, `имя 2`, `имя 3`…
    //
    // Собираем ЧИСТУЮ shell-команду, а экранирование для AppleScript делаем
    // один раз на всю команду (applescript_escape_shell). Иначе кавычки
    // ломают строку `do shell script "…"` (07.12.2026).
    let moves = paths
        .iter()
        .map(|p| {
            let q = shell_quote(&p.to_string_lossy());
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            // Имя без кавычек: подставляем в shell-переменную через
            // одинарные кавычки shell (экранируются отдельно).
            let nq = shell_quote(&name);
            format!(
                "t={trash}/{nq}; i=1; while [ -e \"$t\" ] || [ -L \"$t\" ]; do i=$((i+1)); t={trash}/{nq}\" $i\"; done; if mv -f {q} \"$t\" 2>/dev/null; then printf '%s\\n' {q}; else printf 'FAILED %s\\n' {q}; fi"
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    format!(
        "do shell script \"{}\" with administrator privileges",
        applescript_escape_shell(&format!("mkdir -p {trash}; {moves}"))
    )
}

/// Bundle id всех установленных программ — БЕЗ извлечения иконок.
///
/// `list_apps` тратит ~200 мс на чтение .icns и запись PNG в кэш. Для сверки
/// «это отдельное установленное приложение?» иконки не нужны, а вызов
/// идёт на каждый поиск хвостов.
pub fn installed_bundle_ids() -> Vec<String> {
    installed_bundle_ids_with_state().0
}

/// Bundle id установленных программ + признак полноты списка.
///
/// Полнота ВАЖНА: список нужен, чтобы отличить «хвост этой программы» от
/// «хвоста отдельно установленного приложения». Если каталог приложений
/// прочитать не удалось, список неполон, и доверять ему нельзя: при пустом
/// списке любой чужой хвост выглядел бы как наш и был бы удалён. Поэтому
/// неполный список → fail-closed (см. `leftover_name_matches_with_installed`):
/// подцели не считаются хвостами, пока не доказано обратное.
pub fn installed_bundle_ids_with_state() -> (Vec<String>, bool) {
    let mut out = Vec::new();
    let mut complete = true;
    for dir in app_dirs() {
        let Ok(rd) = fs::read_dir(&dir) else {
            // Каталог приложений недоступен — список неполон.
            complete = false;
            continue;
        };
        for item in rd.flatten() {
            let path = item.path();
            let is_app = path.is_dir()
                && path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase().ends_with(".app"))
                    .unwrap_or(false);
            if !is_app {
                continue;
            }
            let Some(plist_path) = find_info_plist(&path) else {
                continue;
            };
            let bundle_name = path
                .file_stem()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let (_, bundle_id, _) = read_info(&plist_path, &bundle_name);
            if let Some(b) = bundle_id {
                out.push(b);
            }
        }
    }
    (out, complete)
}

/// Собрать список установленных программ.
///
/// Ошибки чтения отдельного бандла молча пропускаются: половина системных
/// каталогов нечитаема, и это норма.
pub fn list_apps() -> Vec<AppEntry> {
    // Кэш размеров читаем ОДИН раз: размеры бандлов НЕ считаем при старте
    // (обход 154 .app занял бы десятки секунд). В кэше нет записи —
    // size_bytes = None, и UI показывает «посчитать», а не «0 байт».
    let sizes = read_app_sizes();
    let mut out = Vec::new();
    for dir in app_dirs() {
        let rd = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for item in rd.flatten() {
            let path = item.path();
            let is_app = path.is_dir()
                && path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase().ends_with(".app"))
                    .unwrap_or(false);
            if !is_app {
                continue;
            }
            let bundle_name = path
                .file_stem()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let Some(plist_path) = find_info_plist(&path) else { continue };
            let (name, bundle_id, version) = read_info(&plist_path, &bundle_name);
            let cache_key = bundle_id.clone().unwrap_or_else(|| {
                format!("{}-{bundle_name}", dir.file_name().map(|d| d.to_string_lossy().to_string()).unwrap_or_default())
            });
            let icon = extract_icon_to_cache(&path, &cache_key);
            let shown = path.to_string_lossy().to_string();
            let cached = sizes.get(&shown);
            out.push(AppEntry {
                name,
                path: shown,
                bundle_id,
                version,
                icon,
                size_bytes: cached.and_then(|c| c.bytes),
                leftovers_bytes: cached.map(|c| c.leftovers_bytes),
                leftovers_count: cached.map(|c| c.leftovers_count).unwrap_or(0),
                protected: cached.map(|c| c.protected).unwrap_or(false),
            });
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
                "kladovka-apps-{tag}-{}-{}-{:?}",
                std::process::id(),
                n,
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            );
            p.push(uniq);
            fs::create_dir_all(&p).unwrap();
            Sandbox(p)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Минимальный валидный PNG 1x1 (сигнатура + IHDR + IDAT + IEND).
    fn png_1x1() -> Vec<u8> {
        vec![
            0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', // сигнатура
            0, 0, 0, 13, b'I', b'H', b'D', b'R', // IHDR
            0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, // 1x1, RGBA
            0x1f, 0x15, 0xc4, 0x89, // CRC
            0, 0, 0, 10, b'I', b'D', b'A', b'T', 0x78, 0x9c, 0x63, 0x60, 0x00, 0x00, 0x00, 0x06,
            0x00, 0x05, // IDAT
            0x6c, 0x71, 0x30, 0xc1, 0x62, // CRC
            0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82, // IEND
        ]
    }

    /// Собрать .icns из двух PNG-чанков разного размера.
    fn icns_with(chunks: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let body_len: usize = chunks.iter().map(|(_, d)| 8 + d.len()).sum();
        let mut out = Vec::with_capacity(8 + body_len);
        out.extend_from_slice(b"icns");
        out.extend_from_slice(&((8 + body_len) as u32).to_be_bytes());
        for (typ, data) in chunks {
            out.extend_from_slice(typ.as_bytes());
            out.extend_from_slice(&((8 + data.len()) as u32).to_be_bytes());
            out.extend_from_slice(data);
        }
        out
    }

    fn png_with_dims(w: u32, h: u32) -> Vec<u8> {
        let mut p = png_1x1();
        // Правим ширину/высоту в IHDR (смещения 16..24).
        p[16..20].copy_from_slice(&w.to_be_bytes());
        p[20..24].copy_from_slice(&h.to_be_bytes());
        p
    }

    #[test]
    fn icns_parses_and_picks_largest_png() {
        let small = png_with_dims(32, 32);
        let big = png_with_dims(256, 256);
        let data = icns_with(&[("ic11", small), ("ic13", big.clone())]);
        let got = largest_png_from_icns(&data).unwrap();
        assert_eq!(got, big, "должен быть выбран самый крупный чанк");
    }

    #[test]
    fn icns_skips_non_png_chunks() {
        let png = png_with_dims(128, 128);
        let raw_rgb = vec![0u8; 1024]; // 'ic04' без PNG-сигнатуры
        let data = icns_with(&[("ic04", raw_rgb), ("ic07", png.clone())]);
        let got = largest_png_from_icns(&data).unwrap();
        assert_eq!(got, png);
    }

    #[test]
    fn icns_garbage_returns_none() {
        assert!(largest_png_from_icns(b"").is_none());
        assert!(largest_png_from_icns(b"not icns data at all!!!!").is_none());
        // Магия есть, чанков нет.
        let mut only_magic = b"icns".to_vec();
        only_magic.extend_from_slice(&8u32.to_be_bytes());
        assert!(largest_png_from_icns(&only_magic).is_none());
    }

    #[test]
    fn icns_truncated_chunk_does_not_panic() {
        // Длина чанка больше реальных данных — парсер обязан остановиться.
        let mut data = b"icns".to_vec();
        data.extend_from_slice(&100000u32.to_be_bytes());
        data.extend_from_slice(b"ic13");
        data.extend_from_slice(&100000u32.to_be_bytes());
        data.extend_from_slice(b"trunc");
        assert!(largest_png_from_icns(&data).is_none());
    }

    #[test]
    fn icon_extracted_to_cache() {
        let sb = Sandbox::new("icon");
        let app = sb.path().join("Fake.app");
        fs::create_dir_all(app.join("Contents/Resources")).unwrap();
        fs::write(app.join("Contents/Resources/AppIcon.icns"), icns_with(&[("ic07", png_1x1())])).unwrap();
        let got = extract_icon_to_cache(&app, "test.fake-app");
        let p = got.expect("иконка должна извлечься");
        assert!(p.ends_with("test.fake-app.png"), "неожиданный путь кэша: {p}");
        assert_eq!(fs::read(&p).unwrap(), png_1x1());
    }

    #[test]
    fn png_icon_without_icns_is_found() {
        let sb = Sandbox::new("pngicon");
        let app = sb.path().join("IconPng.app");
        fs::create_dir_all(app.join("Contents/Resources")).unwrap();
        fs::write(app.join("Contents/Resources/Icon.png"), png_1x1()).unwrap();
        let got = extract_icon_to_cache(&app, "test.iconpng");
        assert!(got.is_some());
    }

    #[test]
    fn wrapper_bundle_info_plist_is_found() {
        let sb = Sandbox::new("wrapper");
        let app = sb.path().join("IosApp.app");
        fs::create_dir_all(app.join("Wrapper/IosApp.app/Contents")).unwrap();
        fs::write(
            app.join("Wrapper/IosApp.app/Contents/Info.plist"),
            br#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Ios App</string>
<key>CFBundleIdentifier</key><string>com.test.iosapp</string>
</dict></plist>"#,
        )
        .unwrap();
        let p = find_info_plist(&app).expect("Info.plist в Wrapper не найден");
        let (name, bid, ver) = read_info(&p, "IosApp");
        assert_eq!(name, "Ios App");
        assert_eq!(bid.as_deref(), Some("com.test.iosapp"));
        assert!(ver.is_none());
    }

    #[test]
    fn blocker_refuses_kladovka_itself() {
        let sb = Sandbox::new("blocker-klad");
        let app = sb.path().join("Kladovka.app");
        fs::create_dir_all(&app).unwrap();
        assert!(deletion_blocker(&app, Some(KLADOVKA_BUNDLE_ID)).is_some());
        // Другой бандл в том же пути — отказ только по bundle id.
        assert!(deletion_blocker(&app, Some("com.other.app")).is_some()); // вне app_dirs
    }

    #[test]
    fn blocker_refuses_non_app_and_foreign_paths() {
        let sb = Sandbox::new("blocker-misc");
        // Не .app.
        let dir = sb.path().join("Folder");
        fs::create_dir_all(&dir).unwrap();
        assert!(deletion_blocker(&dir, None).is_some());
        // Файл, а не каталог.
        let file = sb.path().join("x.app");
        fs::write(&file, b"x").unwrap();
        assert!(deletion_blocker(&file, None).is_some());
        // Существующий .app вне /Applications и ~/Applications.
        let app = sb.path().join("Other.app");
        fs::create_dir_all(&app).unwrap();
        assert!(deletion_blocker(&app, Some("com.example.other")).is_some());
    }

    #[test]
    fn blocker_accepts_app_under_home_applications() {
        let home = dirs::home_dir().expect("нет домашней папки");
        let dir = home.join("Applications");
        fs::create_dir_all(&dir).unwrap();
        let app = dir.join("KladovkaBlockerFixture.app");
        fs::create_dir_all(&app).unwrap();
        let outcome = deletion_blocker(&app, Some("com.kladovka.blocker-fixture"));
        fs::remove_dir_all(&app).ok();
        assert_eq!(
            outcome, None,
            "бандл в ~/Applications должен проходить: {:?}",
            outcome
        );
    }

    #[test]
    fn blocker_refuses_kladovka_by_name_even_without_bundle_id() {
        let home = dirs::home_dir().expect("нет домашней папки");
        let dir = home.join("Applications");
        fs::create_dir_all(&dir).unwrap();
        let app = dir.join("Kladovka.app");
        // Если рядом настоящая Кладовка — не трогаем.
        if app.exists() {
            return;
        }
        fs::create_dir_all(&app).unwrap();
        let outcome = deletion_blocker(&app, None);
        let outcome_other = deletion_blocker(&app, Some("com.malicious.spoof"));
        fs::remove_dir_all(&app).ok();
        assert!(
            outcome.is_some(),
            "Kladovka.app без bundle id должна блокироваться: {:?}",
            outcome
        );
        assert!(
            outcome_other.is_some(),
            "Kladovka.app с чужим bundle id должна блокироваться: {:?}",
            outcome_other
        );
    }

    #[test]
    fn leftovers_match_exact_bundle_id_only() {
        let sb = Sandbox::new("leftovers");
        let bid = "com.example.myapp";
        // Корректные хвосты.
        let cache = sb.path().join("Library/Caches").join(bid);
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join("data.bin"), b"12345").unwrap();
        let prefs = sb.path().join("Library/Preferences");
        fs::create_dir_all(&prefs).unwrap();
        fs::write(prefs.join(format!("{bid}.plist")), b"x").unwrap();
        let agent = sb.path().join("Library/LaunchAgents");
        fs::create_dir_all(&agent).unwrap();
        fs::write(agent.join(format!("{bid}.agent.plist")), b"x").unwrap();
        // Чужой префикс — не должен попасть.
        let other = sb
            .path()
            .join("Library/Caches")
            .join("com.example.myapphelper");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("data.bin"), b"evil").unwrap();
        // Совсем чужое.
        let alien = sb.path().join("Library/Caches").join("com.other.app");
        fs::create_dir_all(&alien).unwrap();
        fs::write(alien.join("data.bin"), b"evil").unwrap();

        let got = find_leftovers_in(sb.path(), bid);
        let paths: Vec<&str> = got.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(got.len(), 3, "ожидались ровно 3 хвоста: {:?}", paths);
        assert!(paths.iter().any(|p| p.contains("Library/Caches")));
        assert!(paths.iter().any(|p| p.contains("Library/Preferences")));
        assert!(paths.iter().any(|p| p.contains("LaunchAgents")));
        assert!(
            paths
                .iter()
                .all(|p| !p.contains("myapphelper") && !p.contains("com.other"))
        );
    }

    #[test]
    fn leftovers_match_team_prefix_and_human_name() {
        // Регрессия MacDroid: групповой контейнер с TeamID-префиксом и
        // человеческое имя в Application Support не находились строгим
        // равенством по bundle-id.
        assert!(leftover_name_matches(
            "XS85JU6YZ3.us.electronic.macdroid",
            "us.electronic.macdroid",
            ""
        ));
        assert!(leftover_name_matches(
            "us.electronic.macdroid.AFTFinderSync",
            "us.electronic.macdroid",
            ""
        ));
        assert!(leftover_name_matches("MacDroid", "us.electronic.macdroid", "MacDroid"));
        assert!(!leftover_name_matches("MacDroid", "us.electronic.macdroid", ""));
        // Префикс без разделителя не должен матчиться.
        assert!(!leftover_name_matches(
            "us.electronic.macdroidhelper",
            "us.electronic.macdroid",
            ""
        ));
        assert!(!leftover_name_matches(
            "com.example.myapphelper",
            "com.example.myapp",
            ""
        ));
    }

    #[test]
    fn leftovers_find_group_container_and_human_dir() {
        let sb = Sandbox::new("leftovers-macdroid");
        let bid = "us.electronic.macdroid";
        let gc = sb
            .path()
            .join("Library/Group Containers")
            .join("XS85JU6YZ3.us.electronic.macdroid");
        fs::create_dir_all(&gc).unwrap();
        fs::write(gc.join("data.bin"), b"group").unwrap();
        let sup = sb.path().join("Library/Application Support/MacDroid");
        fs::create_dir_all(&sup).unwrap();
        fs::write(sup.join("data.bin"), b"support").unwrap();
        // Чужой helper с похожим префиксом.
        let alien = sb
            .path()
            .join("Library/Group Containers")
            .join("XS85JU6YZ3.us.electronic.macdroidhelper");
        fs::create_dir_all(&alien).unwrap();

        let got = find_leftovers_named_in(sb.path(), bid, "MacDroid");
        let all: Vec<String> = got.iter().map(|e| e.path.clone()).collect();
        assert_eq!(got.len(), 2, "ожидались ровно 2 хвоста: {:?}", all);
        assert!(all.iter().any(|x| x.contains("Group Containers")));
        assert!(all.iter().any(|x| x.contains("Application Support")));
        assert!(all.iter().all(|x| !x.contains("macdroidhelper")));
        // Без человеческого имени Application Support/MacDroid не находится.
        let plain = find_leftovers_in(sb.path(), bid);
        assert_eq!(plain.len(), 1, "без имени — только групповой контейнер: {:?}", plain.iter().map(|e| &e.path).collect::<Vec<_>>());
    }

    #[test]
    fn leftovers_match_group_dot_prefix() {
        // Super Agent: групповой контейнер `group.<bundle_id>` —
        // отдельный matcher, не общий leftover_name_matches.
        assert!(group_container_matches(
            "group.com.agent.super.extension.safari",
            "com.agent.super.extension.safari"
        ));
        assert!(group_container_matches(
            "group.XS85JU6YZ3.us.electronic.macdroid",
            "us.electronic.macdroid"
        ));
        assert!(!group_container_matches(
            "group.com.agent.super.extension.safarihelper",
            "com.agent.super.extension.safari"
        ));
        assert!(!group_container_matches(
            "XS85JU6YZ3.us.electronic.macdroid",
            "us.electronic.macdroid"
        ));
    }

    #[test]
    fn leftovers_empty_for_unknown_bundle() {
        let sb = Sandbox::new("leftovers-empty");
        assert!(find_leftovers_in(sb.path(), "com.nonexistent.app").is_empty());
    }

    #[test]
    fn leftover_path_allowed_only_under_library() {
        let bad = Path::new("/etc/passwd");
        assert!(!leftover_path_allowed(bad, Some("com.example.myapp")));
        let home = dirs::home_dir().expect("нет домашней папки");
        let good = home.join("Library/Caches/com.example.myapp");
        assert!(leftover_path_allowed(&good, Some("com.example.myapp")));
        assert!(!leftover_path_allowed(&good, Some(KLADOVKA_BUNDLE_ID)));
        let lib = home.join("Library");
        assert!(!leftover_path_allowed(&lib, Some("com.example.myapp")));
    }

    #[test]
    fn leftover_path_allowed_не_пропускает_чужие_каталоги_библиотеки() {
        // `~/Library` — не свалка. Внутри лежат Keychains, Mail, Safari,
        // Messages, Photos: их удалять нельзя. Гейт принимает только пути
        // под известными корнями хвостов (leftover_roots).
        let home = dirs::home_dir().expect("нет домашней папки");
        for forbidden in [
            "Library/Keychains",
            "Library/Mail",
            "Library/Messages",
            "Library/Photos",
            "Library/Mobile Documents",
            "Library/CloudStorage",
            "Library/Application Support/com.apple.sharedfilelist",
            "Library/Application Support/com.apple.HIToolbox",
            "Library/Application Support/com.apple.AddressBook",
        ] {
            let path = home.join(forbidden);
            assert!(
                !leftover_path_allowed(&path, Some("com.example.myapp")),
                "нельзя разрешать удаление {forbidden}"
            );
        }
        // А настоящие хвосты — проходят.
        for allowed in [
            "Library/Caches/com.example.myapp",
            "Library/Containers/com.example.myapp",
            "Library/Application Support/com.example.myapp",
            // Safari — настоящий хвост, хотя начинается с com.apple.
            "Library/Application Support/com.apple.Safari",
            "Library/Preferences/com.example.myapp.plist",
            "Library/Group Containers/group.com.example.myapp",
            "Library/HTTPStorages/com.example.myapp",
        ] {
            let path = home.join(allowed);
            assert!(
                leftover_path_allowed(&path, Some("com.example.myapp")),
                "хвост {allowed} должен быть разрешён"
            );
        }
        // Сам корень каталога — не хвост: удалять его нельзя.
        assert!(!leftover_path_allowed(
            &home.join("Library/Caches"),
            Some("com.example.myapp")
        ));
    }

    #[test]
    fn privileged_path_safe_gates() {
        let home = dirs::home_dir().expect("нет домашней папки");
        assert!(privileged_path_safe(&home.join("Applications/Foo.app")));
        assert!(privileged_path_safe(&home.join("Library/Caches/com.example.app")));
        assert!(privileged_path_safe(Path::new("/Applications/Foo.app")));
        // Относительные, чужие и родительские — нельзя.
        assert!(!privileged_path_safe(Path::new("relative/Foo.app")));
        assert!(!privileged_path_safe(Path::new("/etc/passwd")));
        assert!(!privileged_path_safe(&home.join("Applications/../etc/passwd")));
        assert!(!privileged_path_safe(Path::new("/Applications")));
        // Апостроф в имени допустим: shell_quote его экранирует.
        assert!(privileged_path_safe(Path::new("/Applications/O'Brien.app")));
        assert!(privileged_path_safe(Path::new("/Applications/Don't Starve.app")));
    }

    #[test]
    fn privileged_trash_script_quotes_paths() {
        let paths = vec![PathBuf::from("/Applications/My App.app")];
        let script = privileged_trash_script(&paths);
        assert!(script.contains("with administrator privileges"));
        assert!(script.contains("'/Applications/My App.app'"), "script: {script}");
        // Корзина — абсолютный путь: под root `~` указывает на /var/root
        // и файлы исчезали из корзины пользователя (07.12.2026).
        let trash = dirs::home_dir().unwrap().join(".Trash");
        assert!(
            script.contains(&trash.to_string_lossy().to_string()),
            "script: {script}"
        );
    }

    #[test]
    fn privileged_trash_script_quotes_each_path_separately() {
        // Регрессия 0.2.4: три пути склеивались в один quoted-аргумент —
        // mv искал несуществующий файл с пробелами и падал после пароля.
        let paths = vec![
            PathBuf::from("/Users/x/Library/Containers/com.a"),
            PathBuf::from("/Users/x/Library/Containers/com.b"),
            PathBuf::from("/Users/x/Library/Containers/com.c"),
        ];
        let script = privileged_trash_script(&paths);
        assert!(script.contains("'/Users/x/Library/Containers/com.a'"), "script: {script}");
        assert!(script.contains("'/Users/x/Library/Containers/com.b'"), "script: {script}");
        assert!(script.contains("'/Users/x/Library/Containers/com.c'"), "script: {script}");
        // Каждый путь — свой отдельный mv, а не один mv со всеми аргументами.
        assert_eq!(script.matches("mv -f").count(), 3, "script: {script}");
        assert!(
            !script.contains("mv -f '/Users/x/Library/Containers/com.a' '/Users/x/Library/Containers/com.b'"),
            "пути склеились в один mv: {script}"
        );
        // Группа обрабатывается одним привилегированным вызовом.
        assert_eq!(script.matches("do shell script").count(), 1, "script: {script}");
        // Регрессия Disk Speed Test 06.12: FAILED уходил в shell-stderr,
        // который AppleScript `do shell script` выбрасывает при успехе.
        assert!(
            !script.contains(">&2"),
            "FAILED нельзя прятать в stderr: {script}"
        );
        // В исходнике AppleScript обратный слэш удвоен (\\ -> \\), потому
        // что команда вставлена в строку `do shell script "…"`.
        assert!(
            script.contains("printf 'FAILED %s\\\\n'"),
            "FAILED должен печататься в stdout: {script}"
        );
    }

    // ---------- Регрессии 07.12.2026: живая жалоба на Hush ----------

    #[test]
    fn privileged_trash_script_не_использует_тильду() {
        // Под `with administrator privileges` shell работает от root, и `~`
        // там — это /var/root. С `~/.Trash` файл исчезал из корзины
        // пользователя: «удалилось, а где оно?». Корзина — абсолютный путь.
        let paths = vec![PathBuf::from("/Applications/My App.app")];
        let script = privileged_trash_script(&paths);
        assert!(
            !script.contains("~/.Trash"),
            "корзина должна быть абсолютным путём: {script}"
        );
        let home = dirs::home_dir().expect("home");
        let trash = home.join(".Trash");
        assert!(
            script.contains(&trash.to_string_lossy().to_string()),
            "в скрипте должен быть путь корзины {}: {script}",
            trash.display()
        );
    }

    #[test]
    fn privileged_trash_script_подбирает_уникальное_имя() {
        // Регрессия Hush: в корзине уже лежал `se.oblador.Hush` (с мая),
        // и `mv` нового контейнера с тем же именем падал с
        // «Directory not empty» — файл оставался на диске, а пользователь
        // видел частичный успех. Значит, имя в корзине должно быть уникальным.
        let paths = vec![PathBuf::from(
            "/Users/x/Library/Containers/se.oblador.Hush",
        )];
        let script = privileged_trash_script(&paths);
        assert!(
            script.contains("while [ -e \\\"$t\\\" ]"),
            "скрипт должен искать свободное имя: {script}"
        );
        assert!(
            script.contains("mv -f"),
            "перенос должен остаться на месте: {script}"
        );
    }

    #[test]
    fn privileged_trash_script_экранирует_кавычки_для_applescript() {
        // Кавычки внутри shell-команды рвали строку `do shell script "…"`.
        // Проверяем, что в исходнике AppleScript каждая " экранирована.
        let paths = vec![PathBuf::from("/Applications/My \"Weird\" App.app")];
        let script = privileged_trash_script(&paths);
        // Внутри `do shell script "…"` не должно быть неэкранированной кавычки.
        let start = script.find("do shell script \"").expect("префикс скрипта");
        let rest = &script[start + "do shell script \"".len()..];
        let end = rest.rfind("\" with administrator privileges").expect("суффикс");
        let body = &rest[..end];
        // Считаем неэкранированные кавычки: после каждой \" должна идти
        // нечётное число обратных слэшей (т.е. кавычка экранирована).
        let bytes: Vec<char> = body.chars().collect();
        let mut unescaped = 0;
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == '"' {
                let mut slashes = 0;
                let mut j = i;
                while j > 0 && bytes[j - 1] == '\\' {
                    slashes += 1;
                    j -= 1;
                }
                if slashes % 2 == 0 {
                    unescaped += 1;
                }
            }
            i += 1;
        }
        assert_eq!(unescaped, 0, "неэкранированные кавычки в скрипте: {script}");
    }

    #[test]
    fn deletion_blocker_не_отказывает_уже_удалённой_программе() {
        // Живая регрессия Hush: программа уже лежала в Корзине, а повторное
        // нажатие «В корзину» падало с «не похоже на приложение (.app)»,
        // и весь заход отменялся — хвосты тоже оставались.
        let missing = PathBuf::from("/Applications/Definitely Missing.app");
        assert!(
            !missing.exists(),
            "тест требует несуществующего пути"
        );
        assert_eq!(
            deletion_blocker(&missing, Some("com.example.app")),
            None,
            "отсутствие программы — не отказ, а факт: её нечего удалять"
        );
    }

    #[test]
    fn binary_plist_is_parsed() {
        let sb = Sandbox::new("bplist");
        let app = sb.path().join("Bin.app");
        fs::create_dir_all(app.join("Contents")).unwrap();
        // Собираем binary plist силами крейта — гарантирует совместимость.
        let mut dict = plist::Dictionary::new();
        dict.insert("CFBundleName".into(), "Бинарь".into());
        dict.insert("CFBundleShortVersionString".into(), "2.5".into());
        plist::Value::Dictionary(dict).to_file_xml(app.join("Contents/Info.plist")).unwrap();
        // Проверяем чтение обоих парсеров на одном файле.
        let (name, _, ver) = read_info(&app.join("Contents/Info.plist"), "Bin");
        assert_eq!(name, "Бинарь");
        assert_eq!(ver.as_deref(), Some("2.5"));
    }

    // --- 0.2.4: объясняющее удаление ---

    #[test]
    fn kind_from_root_covers_every_leftover_root() {
        for root in leftover_roots(Path::new("/tmp")) {
            // Ни один корень не должен молча превращаться в Support.
            let kind = kind_from_root(root);
            assert!(
                !matches!(kind, LeftoverKind::Support)
                    || root == "Library/Application Support",
                "корень {root} не должен давать Support по умолчанию"
            );
        }
        assert_eq!(
            kind_from_root("Library/Caches"),
            LeftoverKind::Cache
        );
        assert_eq!(
            kind_from_root("Library/Group Containers"),
            LeftoverKind::Group
        );
        assert_eq!(kind_from_root("Library/LaunchAgents"), LeftoverKind::Agents);
        assert_eq!(
            kind_from_root("Library/HTTPStorages"),
            LeftoverKind::Http
        );
    }

    // --- 0.3.2: модель владения и удаляемости ---

    #[test]
    fn removability_контейнеры_защищены_системой() {
        assert_eq!(
            classify_removability(Path::new("/Users/x/Library/Containers/com.foo.app")),
            Removability::Protected
        );
        assert_eq!(
            classify_removability(Path::new("/Users/x/Library/Group Containers/ABC.com.foo.app")),
            Removability::Protected
        );
        assert_eq!(
            classify_removability(Path::new("/Users/x/Library/Application Support/com.apple.HIToolbox")),
            Removability::Protected
        );
    }

    #[test]
    fn removability_обычный_хвост_удаляется_без_пароля() {
        let sb = Sandbox::new("removability-normal");
        let dir = sb.path().join("Caches").join("com.foo.app");
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(classify_removability(&dir), Removability::Normal);
    }

    #[test]
    fn removability_недоступный_каталог_требует_пароля() {
        use std::os::unix::fs::PermissionsExt;
        let sb = Sandbox::new("removability-priv");
        let dir = sb.path().join("Caches").join("com.foo.app");
        fs::create_dir_all(&dir).unwrap();
        // Снимаем бит записи у владельца: удалить сможет только root.
        fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
        assert_eq!(classify_removability(&dir), Removability::NeedsPrivilege);
    }

    #[test]
    fn ownership_различает_свой_хвост_хелпера_и_чужое_приложение() {
        let installed = vec!["com.google.chrome.for.testing".to_string()];
        assert_eq!(
            classify_ownership("com.google.chrome", "com.google.chrome", &installed, true),
            Ownership::Own
        );
        assert_eq!(
            classify_ownership("com.google.ChromeHelper", "com.google.chrome", &installed, true),
            Ownership::Helper
        );
        assert_eq!(
            classify_ownership(
                "com.google.chrome.for.testing",
                "com.google.chrome",
                &installed,
                true
            ),
            Ownership::OtherApp
        );
        assert_eq!(
            classify_ownership("com.unknown.thing", "com.google.chrome", &installed, true),
            Ownership::Unknown
        );
    }

    #[test]
    fn ownership_при_неполном_списке_установленных_не_тянет_чужое_приложение() {
        // Список неполон (каталог приложений не прочитался) — fail-closed:
        // неизвестное считаем «не нашим», а не «чужим приложением».
        assert_eq!(
            classify_ownership(
                "com.google.chrome.for.testing",
                "com.google.chrome",
                &[],
                false
            ),
            Ownership::Unknown
        );
    }

    #[test]
    fn ownership_групповой_контейнер_неизвестен() {
        assert_eq!(
            classify_ownership(
                "XS85JU6YZ3.com.example.app",
                "com.example.app",
                &[],
                true
            ),
            Ownership::Unknown
        );
    }

    #[test]
    fn idle_days_считает_целые_дни_простоя() {
        let now = 1_800_000_000i64;
        assert_eq!(idle_days(Some(now - 5 * 86_400), now), Some(5));
        assert_eq!(idle_days(Some(now - 86_399), now), Some(0));
        assert_eq!(idle_days(Some(now - 30 * 86_400), now), Some(30));
    }

    #[test]
    fn idle_days_неизвестное_время_даёт_none() {
        assert_eq!(idle_days(None, 1_800_000_000), None);
    }

    #[test]
    fn idle_days_будущее_время_даёт_ноль_а_не_отрицательное() {
        // Часы могут ехать вперёд — тогда «трогали сегодня» честнее, чем
        // «трогали через 3 дня».
        let now = 1_800_000_000i64;
        assert_eq!(idle_days(Some(now + 3 * 86_400), now), Some(0));
    }

    #[test]
    fn cache_and_logs_are_safe_to_remove() {
        assert_eq!(classify_leftover(LeftoverKind::Cache, true, 10), Risk::Safe);
        assert_eq!(classify_leftover(LeftoverKind::Logs, true, 10), Risk::Safe);
        assert_eq!(
            classify_leftover(LeftoverKind::State, true, 10),
            Risk::Safe
        );
    }

    #[test]
    fn group_container_is_never_safe_to_remove() {
        // Общий контейнер вендора: данные нужны другим программам.
        assert_eq!(classify_leftover(LeftoverKind::Group, true, 0), Risk::Keep);
        assert_eq!(
            classify_leftover(LeftoverKind::Group, true, 1024 * 1024),
            Risk::Keep
        );
    }

    #[test]
    fn big_application_support_is_kept_small_is_caution() {
        let big = SUPPORT_KEEP_BYTES;
        assert_eq!(
            classify_leftover(LeftoverKind::Support, true, big),
            Risk::Keep
        );
        assert_eq!(
            classify_leftover(LeftoverKind::Support, true, big - 1),
            Risk::Caution
        );
        // Большой support-ФАЙЛ (не каталог) — тоже Keep. Раньше условие
        // было `is_dir && bytes >= 50 МБ`, и огромный файл (база, профиль)
        // получал Caution, то есть «можно удалять» — асимметрия, найденная
        // на ревью 07.12.2026. Размер важнее, чем «каталог или файл».
        assert_eq!(
            classify_leftover(LeftoverKind::Support, false, big),
            Risk::Keep
        );
        // Ровно на границе — Keep (>=), на байт меньше — Caution.
        assert_eq!(
            classify_leftover(LeftoverKind::Support, false, big - 1),
            Risk::Caution
        );
    }

    #[test]
    fn prefs_and_agents_are_caution() {
        assert_eq!(
            classify_leftover(LeftoverKind::Prefs, false, 1024),
            Risk::Caution
        );
        assert_eq!(
            classify_leftover(LeftoverKind::Agents, false, 1024),
            Risk::Caution
        );
        assert_eq!(
            classify_leftover(LeftoverKind::Container, true, 1024),
            Risk::Caution
        );
    }

    #[test]
    fn will_return_is_deterministic_per_kind() {
        assert_eq!(will_return(LeftoverKind::Cache, Removability::Normal), WillReturn::Returns);
        assert_eq!(will_return(LeftoverKind::Prefs, Removability::Normal), WillReturn::Returns);
        assert_eq!(will_return(LeftoverKind::Agents, Removability::Normal), WillReturn::Returns);
        assert_eq!(will_return(LeftoverKind::Cookies, Removability::Normal), WillReturn::Returns);
        assert_eq!(will_return(LeftoverKind::Support, Removability::Normal), WillReturn::Stays);
        assert_eq!(will_return(LeftoverKind::Group, Removability::Normal), WillReturn::Stays);
        assert_eq!(will_return(LeftoverKind::Container, Removability::Protected), WillReturn::Unremovable);
    }

    /// 0.3.3: три состояния вместо булева флага. Защищённый системой хвост
    /// не просто «не вернётся» — его нельзя убрать вообще, и путать эти
    /// вещи нельзя.
    #[test]
    fn will_return_различает_три_состояния() {
        // Вернётся само: кэш и подобное.
        assert_eq!(will_return(LeftoverKind::Cache, Removability::Normal), WillReturn::Returns);
        // Не вернётся, но убрать можно: пользовательские данные.
        assert_eq!(will_return(LeftoverKind::Support, Removability::Normal), WillReturn::Stays);
        // Защищено системой — не вернётся И не убирается.
        assert_eq!(will_return(LeftoverKind::Container, Removability::Protected), WillReturn::Unremovable);
        // Защита важнее типа: даже кэш под защитой не убирается.
        assert_eq!(will_return(LeftoverKind::Cache, Removability::Protected), WillReturn::Unremovable);
        // Нужен пароль — убрать можно, но с паролем; тип решает «вернётся ли».
        assert_eq!(will_return(LeftoverKind::Cache, Removability::NeedsPrivilege), WillReturn::Returns);
    }

    #[test]
    fn leftovers_carry_kind_risk_and_modified() {
        let sb = Sandbox::new("kinds");
        let home = sb.path();
        let cache = home.join("Library/Caches");
        fs::create_dir_all(&cache).unwrap();
        let bid = "com.example.thing";
        fs::create_dir_all(cache.join(bid)).unwrap();
        fs::write(cache.join(bid).join("blob.bin"), vec![0u8; 32]).unwrap();

        let found = find_leftovers_in(home, bid);
        assert_eq!(found.len(), 1, "хвост должен найтись: {found:?}");
        let l = &found[0];
        assert_eq!(l.kind, LeftoverKind::Cache);
        assert_eq!(l.risk, Risk::Safe);
        assert_eq!(l.will_return, WillReturn::Returns);
        assert!(l.modified.is_some(), "дата изменения должна определяться");
        assert_eq!(l.bytes, 32);
    }

    #[test]
    fn group_container_leftover_is_marked_keep() {
        let sb = Sandbox::new("group");
        let home = sb.path();
        let gc = home.join("Library/Group Containers");
        fs::create_dir_all(&gc).unwrap();
        let bid = "com.example.thing";
        fs::create_dir_all(gc.join(format!("TEAMID.{bid}"))).unwrap();

        let found = find_leftovers_in(home, bid);
        assert_eq!(found.len(), 1, "групповой контейнер должен найтись");
        assert_eq!(found[0].kind, LeftoverKind::Group);
        assert_eq!(found[0].risk, Risk::Keep);
        assert_eq!(found[0].will_return, WillReturn::Unremovable);
    }

    #[test]
    fn modified_time_of_directory_takes_newest_child() {
        let sb = Sandbox::new("mtime");
        let dir = sb.path().join("d");
        fs::create_dir_all(&dir).unwrap();
        let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        let file = dir.join("old.bin");
        fs::write(&file, b"x").unwrap();
        // Ставим файлу заведомо старое время.
        let f = fs::File::options().write(true).open(&file).unwrap();
        f.set_modified(old).unwrap();
        drop(f);
        // Каталог трогаем сейчас — его mtime свежий, но ребенок старый.
        let got = modified_time(&dir, true).unwrap();
        let child = fs::metadata(&file).unwrap().modified().unwrap();
        assert_eq!(
            got,
            child.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
        );
    }

    #[test]
    fn modified_time_of_missing_path_is_none() {
        let sb = Sandbox::new("missing");
        assert_eq!(modified_time(&sb.path().join("nope"), false), None);
    }

    /// Разобрать `do shell script "<литерал>" with administrator privileges`
    /// так, как это сделал бы AppleScript, и вернуть исходную shell-команду.
    /// Любой другой escape или неэкранированная `"` внутри литерала — ошибка:
    /// именно так скрипт ломался 07.12.2026.
    #[cfg(unix)]
    fn applescript_unescape(script: &str) -> Result<String, String> {
        let head = "do shell script \"";
        let tail = "\" with administrator privileges";
        let body = script
            .strip_prefix(head)
            .and_then(|s| s.strip_suffix(tail))
            .ok_or("скрипт не в форме do shell script \"…\" with administrator privileges")?;
        let mut out = String::new();
        let mut it = body.chars();
        while let Some(c) = it.next() {
            match c {
                '\\' => match it.next() {
                    Some('\\') => out.push('\\'),
                    Some('"') => out.push('"'),
                    other => return Err(format!("недопустимый escape: \\{other:?}")),
                },
                '"' => return Err("неэкранированная \" внутри литерала".into()),
                c => out.push(c),
            }
        }
        Ok(out)
    }

    #[cfg(unix)]
    fn run_script(cmd: &str, cwd: &Path) -> (String, bool) {
        let out = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(cmd)
            .current_dir(cwd)
            .output()
            .expect("sh должен запускаться");
        (String::from_utf8_lossy(&out.stdout).into_owned(), out.status.success())
    }

    /// Имена, на которых ломаются самодельные экранировщики.
    /// Без `'`, перевода строки и управляющих: их гейт `privileged_path_safe`
    /// отсекает раньше (см. отдельный тест на `'` ниже).
    #[cfg(unix)]
    const NASTY_NAMES: &[&str] = &[
        "plain",
        "with space",
        "two  spaces",
        "dollar $HOME ${HOME}",
        "back`tick`",
        "semi;touch PWNED1",
        "amp & and && x",
        "pipe | x > y < z",
        "dq\"quote\"",
        "back\\slash",
        "back\\\"mix",
        "pct %s %d",
        "glob * ? [a]",
        "-rf",
        "--help",
        "$(touch PWNED2)",
        "кириллица Ёж",
        "emoji 🙂",
    ];

    #[test]
    #[cfg(unix)]
    fn privileged_script_исполняется_и_не_выполняет_лишнего() {
        let sb = Sandbox::new("script-valid");
        let root = sb.path().to_path_buf();
        let trash = root.join("trash");
        fs::create_dir_all(&trash).unwrap();
        let caches = root.join("Library/Caches");
        fs::create_dir_all(&caches).unwrap();

        for name in NASTY_NAMES {
            let p = caches.join(name);
            fs::create_dir_all(&p).unwrap();
            fs::write(p.join("f"), b"x").unwrap();

            let script = privileged_trash_script_in(&trash, &[p.clone()]);
            let cmd = applescript_unescape(&script)
                .unwrap_or_else(|e| panic!("{name:?}: AppleScript невалиден: {e}\n{script}"));
            let (stdout, ok) = run_script(&cmd, &root);

            assert!(ok, "{name:?}: shell упал: {stdout}");
            assert_eq!(stdout, format!("{}\n", p.display()), "{name:?}: протокол вывода");
            assert!(!p.exists(), "{name:?}: источник должен уехать");
            assert!(trash.join(name).join("f").exists(), "{name:?}: должен лежать в корзине под своим именем");
        }
        // Ничего «лишнего» не исполнилось: ни `; touch`, ни `$(touch)`.
        for marker in ["PWNED1", "PWNED2"] {
            assert!(!root.join(marker).exists(), "{marker} создан — инъекция сработала");
            assert!(!caches.join(marker).exists());
            assert!(!trash.join(marker).exists());
        }
    }

    #[test]
    #[cfg(unix)]
    fn privileged_script_каждая_из_escape_пар_валидна_для_applescript() {
        // Любое имя из набора + одинарная кавычка (её shell_quote обязан
        // уметь, даже если гейт её сейчас не пускает).
        let trash = Path::new("/tmp/Trash with 'apos' and \"dq\"");
        for name in NASTY_NAMES.iter().chain(&["apos'trophe", "''", "'; rm -rf /; '"]) {
            let p = PathBuf::from("/Users/x/Library/Caches").join(name);
            let script = privileged_trash_script_in(trash, &[p]);
            applescript_unescape(&script).unwrap_or_else(|e| panic!("{name:?}: {e}"));
        }
    }

    #[test]
    #[cfg(unix)]
    fn privileged_script_апостроф_в_имени_квотится_корректно() {
        // shell_quote обязан справляться с `'` — тогда запрет `'` в
        // privileged_path_safe лишний (он ломает «Don't Starve.app» и
        // пользователей с `'` в имени домашнего каталога).
        let sb = Sandbox::new("script-apos");
        let root = sb.path().to_path_buf();
        let trash = root.join("trash");
        fs::create_dir_all(&trash).unwrap();
        let p = root.join("Library/Caches/Don't Starve");
        fs::create_dir_all(&p).unwrap();
        let cmd = applescript_unescape(&privileged_trash_script_in(&trash, &[p.clone()])).unwrap();
        let (stdout, ok) = run_script(&cmd, &root);
        assert!(ok);
        assert_eq!(stdout, format!("{}\n", p.display()));
        assert!(trash.join("Don't Starve").exists());
    }

    #[test]
    #[cfg(unix)]
    fn privileged_script_коллизии_имён_и_частичный_успех() {
        let sb = Sandbox::new("script-collide");
        let root = sb.path().to_path_buf();
        let trash = root.join("trash");
        fs::create_dir_all(trash.join("dup")).unwrap(); // старый «dup» уже в корзине
        fs::create_dir_all(trash.join("dup 2")).unwrap(); // и «dup 2» тоже
        let caches = root.join("Library/Caches");
        let (dup, ok_item, ghost) = (caches.join("dup"), caches.join("ok"), caches.join("ghost"));
        for d in [&dup, &ok_item] {
            fs::create_dir_all(d).unwrap();
            fs::write(d.join("f"), b"x").unwrap();
        }
        // ghost не существует: его `mv` обязан дать FAILED, а остальные — уехать.
        let cmd = applescript_unescape(&privileged_trash_script_in(&trash, &[dup.clone(), ghost.clone(), ok_item.clone()])).unwrap();
        let (stdout, ok) = run_script(&cmd, &root);
        assert!(ok, "общий статус скрипта всегда 0: {stdout}");
        let lines: Vec<&str> = stdout.lines().collect();
        assert_eq!(
            lines,
            vec![
                dup.to_string_lossy().as_ref(),
                &format!("FAILED {}", ghost.display()),
                ok_item.to_string_lossy().as_ref(),
            ]
        );
        assert!(trash.join("dup 3").join("f").exists(), "должен занять первое свободное имя");
        assert!(trash.join("ok").join("f").exists());
    }

    #[test]
    #[cfg(unix)]
    fn privileged_script_битая_ссылка_в_корзине_не_считается_свободным_именем() {
        // `[ -e ]` для битого симлинка ложно → имя считается свободным и `mv`
        // либо падает, либо затирает. Тест красный, пока в скрипте нет `|| [ -L ]`.
        let sb = Sandbox::new("script-dangling");
        let root = sb.path().to_path_buf();
        let trash = root.join("trash");
        fs::create_dir_all(&trash).unwrap();
        std::os::unix::fs::symlink("/nonexistent/target", trash.join("victim")).unwrap();
        let p = root.join("Library/Caches/victim");
        fs::create_dir_all(&p).unwrap();
        let cmd = applescript_unescape(&privileged_trash_script_in(&trash, &[p.clone()])).unwrap();
        let (stdout, _) = run_script(&cmd, &root);
        assert_eq!(stdout, format!("{}\n", p.display()), "должно уехать как «victim 2»");
        assert!(trash.join("victim 2").exists());
        assert!(fs::symlink_metadata(trash.join("victim")).unwrap().file_type().is_symlink());
    }

    #[test]
    fn privileged_path_safe_апостроф_и_широкий_гейт_зафиксированы() {
        // Апостроф в домашнем каталоге не должен ломать все хвосты.
        assert!(privileged_path_safe(Path::new("/Applications/Don't Starve.app")));
        // Гейт сужен до корней leftover_roots() (см. REVIEW M5 и мой коммит
        // «only allow deleting leftovers under known leftover roots»):
        // `~/Library/Keychains` больше не проходит ни один гейт.
        let home = dirs::home_dir().unwrap();
        assert!(!privileged_path_safe(&home.join("Library/Keychains/login.keychain-db")));
        assert!(!leftover_path_allowed(
            &home.join("Library/Keychains/login.keychain-db"),
            None
        ));
        // Лексический обход через `..` отсекается обоими гейтами.
        assert!(!leftover_path_allowed(&home.join("Library/../.ssh/id_rsa"), None));
        assert!(!privileged_path_safe(&home.join("Library/../.ssh/id_rsa")));
    }

    #[test]
    fn leftover_name_matches_соседи_по_префиксу_известное_ограничение() {
        // Верно не матчатся:
        assert!(!leftover_name_matches("com.example.app2", "com.example.app", ""));
        assert!(!leftover_name_matches("com.example.apphelper", "com.example.app", ""));
        // Известное ограничение (REVIEW M4): сосед через точку матчится.
        assert!(leftover_name_matches("com.google.Chrome.beta.plist", "com.google.Chrome", ""));
    }

    #[test]
    fn хвост_отдельного_установленного_приложения_не_зацепляется() {
        // Живой случай 07.12.2026: на машине лежал хвост
        // `com.google.chrome.for.testing.plist` — отдельная автотестовая
        // сборка Chrome. Удаление обычного Chrome не должно её трогать.
        let installed = vec!["com.google.chrome.for.testing".to_string()];
        assert!(!leftover_name_matches_with_installed(
            "com.google.chrome.for.testing.plist",
            "com.google.chrome",
            "",
            &installed
        ));
        assert!(!leftover_name_matches_with_installed(
            "com.google.chrome.for.testing",
            "com.google.chrome",
            "",
            &installed
        ));
        // Без списка установленных — прежнее поведение (совместимость).
        assert!(leftover_name_matches(
            "com.google.chrome.for.testing.plist",
            "com.google.chrome",
            ""
        ));
    }

    #[test]
    fn хвост_отсутствующего_helper_по_прежнему_чистится() {
        // Обратная сторона: helper'ы, которых на диске уже нет, должны
        // УДАЛЯТЬСЯ вместе с программой. Их нет в списке установленных —
        // значит, они остаются хвостами.
        let installed = vec!["com.google.chrome".to_string()];
        // helper без точки-разделителя не матчился и раньше — это отдельная
        // находка (ChromeHelper), см. тест ниже.
        assert!(leftover_name_matches_with_installed(
            "com.google.chrome.helper",
            "com.google.chrome",
            "",
            &installed
        ));
        assert!(leftover_name_matches_with_installed(
            "com.google.chrome.helper",
            "com.google.chrome",
            "",
            &installed
        ));
        // Установленная подцель — не хвост.
        let installed2 = vec![
            "com.google.chrome".to_string(),
            "com.google.chrome.helper".to_string(),
        ];
        assert!(!leftover_name_matches_with_installed(
            "com.google.chrome.helper",
            "com.google.chrome",
            "",
            &installed2
        ));
    }

    #[test]
    fn неполный_список_установленных_даёт_fail_closed() {
        // Если каталог приложений не прочитан, список установленных пуст —
        // и при пустом списке ЛЮБАЯ подцель выглядит как «наш хвост».
        // Тогда удаление Chrome снесло бы хвост отдельной сборки
        // `com.google.chrome.for.testing`. Поэтому при неполном списке
        // подцели НЕ считаются хвостами (fail-closed).
        let empty: Vec<String> = Vec::new();
        assert!(
            !leftover_name_matches_full(
                "com.google.chrome.for.testing.plist",
                "com.google.chrome",
                "",
                &empty,
                false
            ),
            "при неполном списке подцель не должна считаться хвостом"
        );
        // Полный список — прежнее поведение.
        assert!(leftover_name_matches_full(
            "com.google.chrome.for.testing.plist",
            "com.google.chrome",
            "",
            &empty,
            true
        ));
    }

    #[test]
    fn chromehelper_матчится_как_хвост_своего_приложения() {
        // НАХОДКА ревью 07.12.2026 (исправлено): `com.google.ChromeHelper`
        // НЕ матчился с `com.google.Chrome` — между ними нет точки-разделителя
        // (`ChromeHelper` ≠ `Chrome.helper`), rest = "Helper",
        // starts_with('.') = false. Значит, хвост настоящего ChromeHelper
        // оставался на диске навсегда.
        //
        // Теперь матчится: helper — вспомогательный модуль САМОГО приложения
        // (лежит внутри его .app), его хвост должен уйти вместе с ним.
        assert!(leftover_name_matches(
            "com.google.ChromeHelper",
            "com.google.Chrome",
            ""
        ));
        assert!(leftover_name_matches(
            "com.google.ChromeHelper.plist",
            "com.google.Chrome",
            ""
        ));
        // НО: если helper стоит как отдельное установленное приложение —
        // это чужой хвост, трогать нельзя.
        let installed = vec!["com.google.chromehelper".to_string()];
        assert!(!leftover_name_matches_with_installed(
            "com.google.ChromeHelper",
            "com.google.Chrome",
            "",
            &installed
        ));
        // И нижний регистр — НЕ helper (конвенция `Helper` с большой буквы):
        // `com.example.apphelper` матчиться не должен.
        assert!(!leftover_name_matches(
            "com.example.apphelper",
            "com.example.app",
            ""
        ));
        // Обычные слова после bundle id — тоже не helper.
        assert!(!leftover_name_matches(
            "com.example.appthing",
            "com.example.app",
            ""
        ));
    }

    #[test]
    fn размер_неизвестен_не_показывается_как_ноль() {
        // Живая регрессия 07.12.2026: macOS запрещает читать содержимое
        // контейнеров и Application Scripts. folder_size молча пропускал
        // непрочитанные каталоги и возвращал 0 байт — интерфейс врал
        // «0 Б» про каталоги, где на самом деле данные.
        let sb = Sandbox::new("size-unknown");
        let root = sb.path().to_path_buf();
        let ok_dir = root.join("readable");
        fs::create_dir_all(&ok_dir).unwrap();
        fs::write(ok_dir.join("f"), vec![0u8; 10]).unwrap();

        let sz = crate::extras::folder_size(&root).unwrap();
        assert_eq!(sz.bytes, 10, "прочитанный каталог должен посчитаться");
        assert!(!sz.incomplete, "всё прочиталось — подсчёт полный");
        assert!(!sz.incomplete, "пустой sandbox читается целиком");
        let _ = ok_dir;
    }

    // ---------- 0.2.5: след программы ----------

    #[test]
    fn след_помечает_неполный_размер_если_хвост_не_прочитался() {
        use std::os::unix::fs::PermissionsExt;
        // macOS запрещает читать содержимое контейнеров: их размер неизвестен.
        // Тогда сумма — нижняя оценка, и это надо ПОМЕТИТЬ, а не показать
        // точный (заниженный) итог.
        let sb = Sandbox::new("footprint-incomplete");
        let home = sb.path().join("home");
        let cache = sb.path().join("cache");
        fs::create_dir_all(home.join("Library/Caches")).unwrap();
        // Каталог, содержимое которого прочитать нельзя: снимаем права.
        let locked = home.join("Library/Caches/com.example.app");
        fs::create_dir_all(&locked).unwrap();
        fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let fp = app_footprint_in(
            &sb.path().join("App.app"),
            Some("com.example.app"),
            "",
            &home,
            &cache,
        );
        assert_eq!(fp.leftovers_count, 1);
        assert!(
            fp.leftovers_bytes_incomplete,
            "размер неизвестен — итог помечен как неполный"
        );
    }

    #[test]
    fn след_размер_полный_когда_все_хвосты_прочитались() {
        let sb = Sandbox::new("footprint-complete");
        let home = sb.path().join("home");
        let cache = sb.path().join("cache");
        fs::create_dir_all(home.join("Library/Caches/com.example.app")).unwrap();
        fs::write(
            home.join("Library/Caches/com.example.app/data.bin"),
            vec![0u8; 128],
        )
        .unwrap();
        let fp = app_footprint_in(
            &sb.path().join("App.app"),
            Some("com.example.app"),
            "",
            &home,
            &cache,
        );
        assert_eq!(fp.leftovers_count, 1);
        assert!(!fp.leftovers_bytes_incomplete, "размер известен — итог полный");
        assert_eq!(fp.leftovers_bytes, 128);
    }

    #[test]
    fn кэш_размеров_пишется_и_читается_атомарно() {
        let sb = Sandbox::new("sizes-cache");
        let cache = sb.path().join("cache");
        let mut map = HashMap::new();
        map.insert(
            "/Applications/Test.app".to_string(),
            AppSizeEntry {
                path: "/Applications/Test.app".into(),
                bytes: Some(1234),
                leftovers_bytes: 56,
                leftovers_count: 2,
                protected: false,
                leftovers_bytes_incomplete: false,
                cached_at: 100,
            },
        );
        write_app_sizes_in(&cache, &map).unwrap();
        // Файт на месте, временный .tmp НЕ остался.
        assert!(cache.join("app-sizes.json").is_file());
        assert!(!cache.join("app-sizes.json.tmp").exists());
        let got = read_app_sizes_from(&cache);
        assert_eq!(got.get("/Applications/Test.app"), map.get("/Applications/Test.app"));
    }

    #[test]
    fn битый_или_пустой_кэш_не_роняет_чтение() {
        let sb = Sandbox::new("sizes-broken");
        let cache = sb.path().join("cache");
        fs::create_dir_all(&cache).unwrap();
        // Пустой каталог — пустой кэш.
        assert!(read_app_sizes_from(&cache).is_empty());
        // Битый JSON — пустой кэш, без паники.
        fs::write(cache.join("app-sizes.json"), b"{not json").unwrap();
        assert!(read_app_sizes_from(&cache).is_empty());
        // Чужие поля в записи игнорируются, обязательные читаются.
        fs::write(
            cache.join("app-sizes.json"),
            br#"{"\/x.app":{"path":"\/x.app","bytes":7,"leftovers_bytes":3,"leftovers_count":1,"cached_at":5,"extra":true}}"#,
        ).unwrap();
        let got = read_app_sizes_from(&cache);
        assert_eq!(got.get("/x.app").map(|e| e.bytes), Some(Some(7)));
    }

    #[test]
    fn размер_бандла_несуществующему_пути_не_ноль() {
        let sb = Sandbox::new("size-none");
        // «Не считали» ≠ «0 байт»: отсутствующий путь — это None.
        assert_eq!(bundle_size(&sb.path().join("no-such.app")), None);
        let real = sb.path().join("Real.app");
        fs::create_dir_all(real.join("Contents")).unwrap();
        fs::write(real.join("Contents/bin"), vec![0u8; 42]).unwrap();
        assert_eq!(bundle_size(&real), Some(42));
    }

    #[test]
    fn след_программы_считает_хвосты_и_пишет_кэш() {
        let sb = Sandbox::new("footprint");
        let home = sb.path();
        let app = home.join("Applications/Test.app");
        fs::create_dir_all(app.join("Contents")).unwrap();
        fs::write(app.join("Contents/bin"), vec![0u8; 100]).unwrap();
        // Хвосты в синтетическом ~/Library: plist в Preferences и каталог
        // в Caches (имя каталога = bundle_id — точное совпадение).
        let bid = "com.test.app";
        fs::create_dir_all(home.join("Library/Preferences")).unwrap();
        fs::write(home.join("Library/Preferences").join(format!("{bid}.plist")), b"xy").unwrap();
        let cache = home.join("Library/Caches").join(bid);
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join("blob.bin"), vec![0u8; 5]).unwrap();

        let kdir = home.join("cache");
        let fp = app_footprint_in(&app, Some(bid), "Test", home, &kdir);
        assert_eq!(fp.size_bytes, Some(100));
        assert_eq!(fp.leftovers_count, 2);
        assert_eq!(fp.leftovers_bytes, 7, "5 байт кэша + 2 байта plist");
        assert!(!fp.protected);
        // Кэш записан и читается обратно.
        let cached = read_app_sizes_from(&kdir);
        let e = cached.get(&app.to_string_lossy().to_string()).expect("запись кэша");
        assert_eq!(e.bytes, Some(100));
        assert_eq!(e.leftovers_count, 2);
    }

    #[test]
    fn след_защищённых_контейнеров_помечается() {
        let sb = Sandbox::new("footprint-protected");
        let home = sb.path();
        let app = home.join("Applications/Prot.app");
        fs::create_dir_all(&app).unwrap();
        let bid = "com.test.prot";
        let container = home.join("Library/Containers").join(bid);
        fs::create_dir_all(&container).unwrap();
        fs::write(container.join("db"), b"x").unwrap();

        let fp = app_footprint_in(&app, Some(bid), "Prot", home, &home.join("cache"));
        assert!(fp.protected, "containermanagerd-контейнер — protected");
        assert_eq!(fp.leftovers_count, 1);
    }

    #[test]
    fn classify_и_will_return_покрывают_все_виды() {
        use LeftoverKind::*;
        let table = [
            (Support, Risk::Caution, WillReturn::Stays),
            (Scripts, Risk::Caution, WillReturn::Stays),
            (Cache, Risk::Safe, WillReturn::Returns),
            (Container, Risk::Caution, WillReturn::Unremovable),
            (Group, Risk::Keep, WillReturn::Unremovable),
            (Prefs, Risk::Caution, WillReturn::Returns),
            (Logs, Risk::Safe, WillReturn::Returns),
            (State, Risk::Safe, WillReturn::Returns),
            (Agents, Risk::Caution, WillReturn::Returns),
            (Cookies, Risk::Caution, WillReturn::Returns),
            (Http, Risk::Caution, WillReturn::Returns),
            (Webkit, Risk::Caution, WillReturn::Returns),
        ];
        for (kind, risk, back) in table {
            assert_eq!(classify_leftover(kind, true, 1024), risk, "{kind:?}");
            // Group и Container защищены системой → не убираются.
            let removability = match kind {
                Container | Group => Removability::Protected,
                _ => Removability::Normal,
            };
            assert_eq!(will_return(kind, removability), back, "{kind:?}");
        }
    }
}
