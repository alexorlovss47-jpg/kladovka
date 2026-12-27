/**
 * Чистая логика показа хвостов программы (0.2.4 — объясняющее удаление).
 *
 * Всё, что можно посчитать без IPC, живёт здесь, чтобы покрыть тестами:
 * подпись типа, вердикт, относительная дата «трогали N дней назад».
 */

import type { Dict } from "./i18n";
import type { IconName } from "./components/Icon";
import type {
  LeftoverKind,
  LeftoverOwnership,
  LeftoverRemovability,
  LeftoverRisk,
  LeftoverWillReturn,
} from "./types";

/** Ключи словаря с названием типа хвоста. */
export type KindLabelKey =
  | "leftoverKindSupport"
  | "leftoverKindScripts"
  | "leftoverKindCache"
  | "leftoverKindContainer"
  | "leftoverKindGroup"
  | "leftoverKindPrefs"
  | "leftoverKindLogs"
  | "leftoverKindState"
  | "leftoverKindAgents"
  | "leftoverKindCookies"
  | "leftoverKindHttp"
  | "leftoverKindWebkit";

/** Ключи словаря с названием и пояснением вердикта. */
export type RiskLabelKey = "leftoverRiskSafe" | "leftoverRiskCaution" | "leftoverRiskKeep";
export type RiskHintKey = "leftoverRiskSafeHint" | "leftoverRiskCautionHint" | "leftoverRiskKeepHint";

/** Ключи словаря с названием владельца хвоста. */
export type OwnershipLabelKey =
  | "leftoverOwnOwn"
  | "leftoverOwnHelper"
  | "leftoverOwnOtherApp"
  | "leftoverOwnUnknown";

/** Ключи словаря с названием того, что будет с хвостом после удаления. */
export type WillReturnLabelKey = "leftoverWillReturn" | "leftoverWillNotReturn";

/** Ключи словаря с названием удаляемости. */
export type RemovabilityLabelKey =
  | "leftoverRemovableNormal"
  | "leftoverRemovablePrivilege"
  | "leftoverRemovableProtected";

const KIND_KEYS: Record<LeftoverKind, KindLabelKey> = {
  support: "leftoverKindSupport",
  scripts: "leftoverKindScripts",
  cache: "leftoverKindCache",
  container: "leftoverKindContainer",
  group: "leftoverKindGroup",
  prefs: "leftoverKindPrefs",
  logs: "leftoverKindLogs",
  state: "leftoverKindState",
  agents: "leftoverKindAgents",
  cookies: "leftoverKindCookies",
  http: "leftoverKindHttp",
  webkit: "leftoverKindWebkit",
};

const RISK_KEYS: Record<LeftoverRisk, RiskLabelKey> = {
  safe: "leftoverRiskSafe",
  caution: "leftoverRiskCaution",
  keep: "leftoverRiskKeep",
};

const RISK_HINT_KEYS: Record<LeftoverRisk, RiskHintKey> = {
  safe: "leftoverRiskSafeHint",
  caution: "leftoverRiskCautionHint",
  keep: "leftoverRiskKeepHint",
};

const OWNERSHIP_KEYS: Record<LeftoverOwnership, OwnershipLabelKey> = {
  own: "leftoverOwnOwn",
  helper: "leftoverOwnHelper",
  other_app: "leftoverOwnOtherApp",
  unknown: "leftoverOwnUnknown",
};

const REMOVABILITY_KEYS: Record<LeftoverRemovability, RemovabilityLabelKey> = {
  normal: "leftoverRemovableNormal",
  needs_privilege: "leftoverRemovablePrivilege",
  protected: "leftoverRemovableProtected",
};

/** Ключ словаря с названием типа хвоста. */
export const kindLabelKey = (kind: LeftoverKind): KindLabelKey => KIND_KEYS[kind];

/** Ключ словаря с названием вердикта. */
export const riskLabelKey = (risk: LeftoverRisk): RiskLabelKey => RISK_KEYS[risk];

/** Ключ словаря с пояснением вердикта. */
export const riskHintKey = (risk: LeftoverRisk): RiskHintKey => RISK_HINT_KEYS[risk];

/** Ключ словаря с названием владельца хвоста. */
export const ownershipLabelKey = (o: LeftoverOwnership): OwnershipLabelKey => OWNERSHIP_KEYS[o];

/** Ключ словаря с названием удаляемости. */
export const removabilityLabelKey = (r: LeftoverRemovability): RemovabilityLabelKey =>
  REMOVABILITY_KEYS[r];

/**
 * Подпись того, что будет с хвостом после удаления.
 *
 * Три состояния (0.3.3):
 * - `returns` — программа восстановит хвост сама;
 * - `stays` — убрали, обратно не вернётся (пользуется, когда хвост
 *   содержит данные пользователя);
 * - `unremovable` — система не даст убрать, даже с паролем администратора.
 *
 * Подпись возвращается всегда: пустой строки в метаданных быть не должно.
 */
export const willReturnLabelKey = (
  w: LeftoverWillReturn,
): WillReturnLabelKey | null => {
  switch (w) {
    case "returns":
      return "leftoverWillReturn";
    case "stays":
      return "leftoverWillNotReturn";
    case "unremovable":
      // Отдельной подписи нет: про «убрать нельзя» уже говорит метка
      // удаляемости («защищено системой») — дважды в одной строке
      // выглядит как тавтология.
      return null;
  }
};

/**
 * Можно ли хвост убрать без пароля администратора.
 *
 * `protected` — система не даст удалить вовсе; `needs_privilege` — убрать
 * можно, но спросит пароль. Возвращаем `false` для обоих: кнопка удаления
 * должна быть заблокирована там, где действие невозможно.
 */
export const canRemove = (r: LeftoverRemovability): boolean => r === "normal";

/**
 * Можно ли хвост ОТМЕТИть для удаления.
 *
 * В отличие от `canRemove`, `needs_privilege` разрешён: backend умеет
 * привилегированный fallback с паролем администратора, и хвост при этом
 * убирается. Запрещён только `protected` — там система не даст убрать
 * путь даже с паролем, отметка была бы обещанием, которое не сдержится.
 */
export const canSelect = (r: LeftoverRemovability): boolean => r !== "protected";

/**
 * Пути хвостов, которые можно отметить (всё, кроме защищённых).
 *
 * Нужен для «Отметить всё»: иначе кнопка выбирает защищённые хвосты,
 * и удаление падает на каждом из них.
 */
export const selectablePaths = (
  items: { path: string; removability: LeftoverRemovability }[],
): string[] => items.filter((l) => canSelect(l.removability)).map((l) => l.path);

/** Иконка типа хвоста. */
export const kindIcon = (kind: LeftoverKind): IconName => {
  switch (kind) {
    case "cache":
      return "cache";
    case "prefs":
    case "agents":
    case "scripts":
      return "gear";
    case "group":
    case "container":
      return "shield";
    case "logs":
    case "state":
    case "cookies":
    case "http":
    case "webkit":
      return "clock";
    default:
      return "folder";
  }
};

/** Иконка вердикта. */
export const riskIcon = (risk: LeftoverRisk): IconName => {
  switch (risk) {
    case "safe":
      return "check";
    case "keep":
      return "shield";
    default:
      return "warning";
  }
};

/**
 * Относительная дата «трогали N … назад» по unix-секундам.
 *
 * `now` передаётся явно, чтобы результат был детерминированным в тестах.
 * Возвращает готовую строку на языке интерфейса.
 */
export const touchedText = (t: Dict, modified: number | null, now: number): string => {
  if (!modified) return "";
  const sec = Math.max(0, now - modified);
  const day = 86400;
  if (sec < day) return t.leftoverTouchedToday;
  const days = Math.floor(sec / day);
  if (days < 30) return t.leftoverTouchedDays.replace("{days}", String(days));
  const months = Math.floor(days / 30);
  if (months < 12) return t.leftoverTouchedMonths.replace("{months}", String(months));
  const years = Math.floor(months / 12);
  return t.leftoverTouchedYears.replace("{years}", String(years));
};

/**
 * Подпись «трогали N … назад» по числу дней простоя.
 *
 * Дни считает бэкенд (`idle_days`), поэтому интерфейс не вязается в
 * unix-время. `null` — время изменения неизвестно, подписи нет.
 */
export const idleText = (t: Dict, days: number | null): string => {
  if (days === null) return "";
  if (days < 1) return t.leftoverTouchedToday;
  if (days < 30) return t.leftoverTouchedDays.replace("{days}", String(days));
  const months = Math.floor(days / 30);
  if (months < 12) return t.leftoverTouchedMonths.replace("{months}", String(months));
  const years = Math.floor(months / 12);
  return t.leftoverTouchedYears.replace("{years}", String(years));
};

/**
 * Порядок строк: сначала «лучше не трогать», потом «с осторожностью»,
 * потом безопасные — так важное всегда сверху.
 */
export const riskOrder = (risk: LeftoverRisk): number =>
  risk === "keep" ? 0 : risk === "caution" ? 1 : 2;

/** Отсортировать хвосты по убыванию риска, затем по размеру. */
export const sortLeftovers = <T extends { risk: LeftoverRisk; bytes: number }>(items: T[]): T[] =>
  [...items].sort((a, b) => riskOrder(a.risk) - riskOrder(b.risk) || b.bytes - a.bytes);
