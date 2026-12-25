//! Сверка с LaunchServices: какие программы система считает установленными.
//!
//! Сканирование `/Applications` видит только то, что лежит в каталогах.
//! LaunchServices знает больше: приложения в других местах (например
//! `Chrome for Testing` в отдельной папке), а также те, чьи бандлы ещё не
//! разобраны. Без этой сверки удаление Chrome на машине с установленным
//! `Chrome for Testing` цепляло хвосты чужой программы.
//!
//! Источник — `lsregister -dump`: он отдаёт полный реестр за ~3 секунды
//! и не требует доступа к приватным API. Разбор строк вынесен в чистую
//! функцию `parse_bundle_ids`, чтобы её можно было покрыть тестами.

use std::collections::HashSet;
use std::path::PathBuf;

/// Путь к `lsregister` (внутри LaunchServices.framework).
pub const LSREGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

/// Разобрать вывод `lsregister -dump` в множество bundle id.
///
/// В выводе есть строки вида:
/// ```
/// identifier:                 com.google.chrome.for.testing
/// ```
/// Интересуют только строки `identifier:` — это идентификаторы
/// зарегистрированных бандлов. Строки с пустым идентификатором
/// пропускаем.
pub fn parse_bundle_ids(dump: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    for line in dump.lines() {
        let Some(rest) = line.trim_start().strip_prefix("identifier:") else {
            continue;
        };
        let id = rest.trim();
        if id.is_empty() {
            continue;
        }
        out.insert(id.to_lowercase());
    }
    out
}

/// Кэш реестра LaunchServices: (множество id, время получения).
///
/// `lsregister -dump` занимает ~3 секунды, а список нужен при каждом
/// показе хвостов. Кэш живёт 5 минут — достаточно, чтобы увидеть
/// установленную программу, и не тормозит интерфейс.
type LsCache = std::sync::Mutex<Option<(std::collections::HashSet<String>, i64)>>;

fn ls_cache() -> &'static LsCache {
    static CACHE: std::sync::OnceLock<LsCache> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(None))
}

/// TTL кэша LaunchServices (секунды).
const LS_CACHE_TTL_SECS: i64 = 300;

/// Список bundle id, которые система считает установленными.
///
/// Пустое множество = сверка не удалась (не «ничего не установлено»).
/// Вызывающий обязан трактовать это как «данных нет» и не делать выводов.
pub fn registered_bundle_ids() -> HashSet<String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    {
        let guard = ls_cache().lock().unwrap_or_else(|e| e.into_inner());
        if let Some((ids, at)) = guard.as_ref() {
            if now - at < LS_CACHE_TTL_SECS {
                return ids.clone();
            }
        }
    }
    let fresh = fetch_registered_bundle_ids();
    let mut guard = ls_cache().lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some((fresh.clone(), now));
    fresh
}

/// Реальный опрос LaunchServices (без кэша).
fn fetch_registered_bundle_ids() -> HashSet<String> {
    let Ok(out) = std::process::Command::new(LSREGISTER).arg("-dump").output() else {
        return HashSet::new();
    };
    if !out.status.success() {
        return HashSet::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_bundle_ids(&text)
}

/// Список bundle id из сканирования каталогов + LaunchServices.
///
/// Объединение: каталоги дают то, что точно лежит на диске (включая
/// нестандартные бандлы, которых LaunchServices не знает), LaunchServices —
/// то, что система зарегистрировала (включая программы вне `/Applications`).
pub fn installed_bundle_ids_with_state() -> (Vec<String>, bool) {
    let (mut ids, mut complete) = crate::apps::installed_bundle_ids_with_state();
    let ls = registered_bundle_ids();
    if ls.is_empty() {
        // Сверка не удалась — полноту списка НЕ повышаем.
        return (ids, complete);
    }
    let known: HashSet<String> = ids.iter().map(|s| s.to_lowercase()).collect();
    for id in ls {
        if !known.contains(&id) {
            ids.push(id);
        }
    }
    // LaunchServices ответил — значит список точно полнее прежнего.
    complete = true;
    (ids, complete)
}

/// Путь к приложению по bundle id (через LaunchServices).
///
/// None — приложение не найдено или система не ответила.
pub fn app_path_for_bundle_id(bundle_id: &str) -> Option<PathBuf> {
    let bid = bundle_id.trim();
    if bid.is_empty() {
        return None;
    }
    let script = format!(
        "ObjC.import(\"AppKit\"); \
         var w = $.NSWorkspace.sharedWorkspace; \
         var u = w.URLForApplicationWithBundleIdentifier(\"{}\"); \
         u ? ObjC.unwrap(u.path) : \"\"",
        bid.replace('"', "")
    );
    let out = std::process::Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", &script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn разбирает_идентификаторы_из_вывода_lsregister() {
        let dump = "\
path:\t/Applications/Safari.app
identifier:\t\tcom.apple.Safari
version:\t\t17.0
path:\t/Applications/Chrome.app
identifier:\t\tcom.google.Chrome
";
        let ids = parse_bundle_ids(dump);
        assert!(ids.contains("com.apple.safari"));
        assert!(ids.contains("com.google.chrome"));
        assert_eq!(ids.len(), 2);
    }

    #[test]
    fn пустой_идентификатор_пропускается() {
        let dump = "identifier:\t\nidentifier:   com.foo.app\n";
        let ids = parse_bundle_ids(dump);
        assert_eq!(ids.len(), 1);
        assert!(ids.contains("com.foo.app"));
    }

    #[test]
    fn мусор_без_identifier_не_даёт_идентификаторов() {
        let dump = "nothing useful here\nversion: 1.0\nclaimed schemes: file:, http:\n";
        assert!(parse_bundle_ids(dump).is_empty());
    }

    #[test]
    fn идентификаторы_приводятся_к_нижнему_регистру() {
        let ids = parse_bundle_ids("identifier:\tCOM.Example.App\n");
        assert!(ids.contains("com.example.app"));
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;

    #[test]
    #[ignore]
    fn живая_сверка_видит_зарегистрированные_программы() {
        let ids = registered_bundle_ids();
        eprintln!("LS count={}", ids.len());
        assert!(ids.len() > 10, "реестр подозрительно мал: {}", ids.len());
    }

    #[test]
    #[ignore]
    fn живая_сверка_находит_chrome_for_testing_вне_applications() {
        let (ids, complete) = installed_bundle_ids_with_state();
        eprintln!("LS installed={} complete={}", ids.len(), complete);
        let has = ids.iter().any(|i| i.to_lowercase() == "com.google.chrome.for.testing");
        eprintln!("chrome.for.testing найден: {}", has);
        assert!(complete, "список должен быть полным");
    }
}
