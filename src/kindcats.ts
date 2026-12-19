/**
 * Чистая логика разбивки папки по типам (0.2.6 «объяснить, что здесь лежит»).
 *
 * Всё, что можно посчитать без IPC, живёт здесь, чтобы покрыть тестами:
 * порядок строк, ключи словаря, иконки, проценты, «мёртвые» файлы.
 */

import type { IconName } from "./components/Icon";
import type { KindBreakdown, KindCat, KindRow } from "./types";

/** Ключи словаря с названием категории. */
export type KindLabelKey =
  | "explKindDoc"
  | "explKindMedia"
  | "explKindCode"
  | "explKindArchive"
  | "explKindApp"
  | "explKindOther";

const KIND_KEYS: Record<KindCat, KindLabelKey> = {
  doc: "explKindDoc",
  media: "explKindMedia",
  code: "explKindCode",
  archive: "explKindArchive",
  app: "explKindApp",
  other: "explKindOther",
};

const KIND_ICONS: Record<KindCat, IconName> = {
  doc: "file",
  media: "eye",
  code: "keyboard",
  archive: "archive",
  app: "app",
  other: "layers",
};

/** Ключ словаря с названием категории. */
export const kindLabelKey = (kind: KindCat): KindLabelKey => KIND_KEYS[kind];

/** Иконка категории. */
export const kindIcon = (kind: KindCat): IconName => KIND_ICONS[kind];

/** Доля категории в процентах (0..100). Пустая разбивка — 0. */
export const sharePercent = (row: KindRow, totalBytes: number): number => {
  if (totalBytes <= 0) return 0;
  return Math.round((row.bytes / totalBytes) * 100);
};

/**
 * Сортировка строк разбивки по убыванию байтов. Бэкенд отдаёт фиксированный
 * порядок категорий; для «что жрёт больше» нам нужно по размеру.
 */
export const sortRowsBySize = (rows: KindRow[]): KindRow[] =>
  [...rows].sort((a, b) => b.bytes - a.bytes);

/** Есть ли что показывать (хоть одна категория или файлы). */
export const hasContent = (bd: KindBreakdown): boolean =>
  bd.total_files > 0 || bd.total_bytes > 0;
