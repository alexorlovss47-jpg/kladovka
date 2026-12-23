// Разбор ошибок бэкенда: Rust-команды возвращают JSON {"code": "...", "detail": "..."}
// для известных ситуаций (kd_err) либо обычную строку (io::Error и т.п.).
import type { Dict } from "./i18n";

export function parseBackendError(e: unknown): { code: string | null; detail: string } {
  const raw = String(e);
  const s = raw.trimStart();
  if (s.startsWith("{")) {
    try {
      const obj = JSON.parse(s) as { code?: unknown; detail?: unknown };
      if (typeof obj.code === "string") {
        return { code: obj.code, detail: typeof obj.detail === "string" ? obj.detail : raw };
      }
    } catch {
      // не JSON — обычная строка
    }
  }
  return { code: null, detail: raw };
}

const CODE_KEYS: Record<string, keyof Dict> = {
  "no-sources": "errNoSources",
  "path-unsafe": "errPathUnsafe",
  "path-outside-library": "errPathOutsideLibrary",
  "self-delete": "errSelfDelete",
  "not-an-app": "errNotAnApp",
  "outside-app-dirs": "errOutsideAppDirs",
  "no-releases": "errNoReleases",
  "github-status": "errGithubStatus",
  "network": "errNetwork",
};

export function errText(e: unknown, t: Dict): string {
  const { code, detail } = parseBackendError(e);
  if (code && CODE_KEYS[code]) return t[CODE_KEYS[code]];
  return detail;
}
