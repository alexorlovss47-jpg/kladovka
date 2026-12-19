/**
 * Чистая логика карты места (0.2.7).
 *
 * Всё, что можно посчитать без IPC, живёт здесь, чтобы покрыть тестами:
 * flatten дерева в строки, проценты от диска, сортировка, формат долей.
 */

import type { SpaceNode, SpaceReport } from "./types";

/** Плоская строка дерева для списка/таблицы. */
export type SpaceRow = {
  node: SpaceNode;
  /** Глубина вложенности (корень = 0). */
  depth: number;
  /** Доля от total_bytes в процентах (0..100). */
  percent: number;
};

/**
 * Разворачивает дерево в плоский список в порядке обхода (родитель перед
 * детьми). Пустое дерево → пустой список.
 */
export const flattenTree = (tree: SpaceNode, totalBytes: number): SpaceRow[] => {
  const out: SpaceRow[] = [];
  const walk = (n: SpaceNode, depth: number) => {
    out.push({
      node: n,
      depth,
      percent: totalBytes > 0 ? (n.bytes / totalBytes) * 100 : 0,
    });
    for (const c of n.children) walk(c, depth + 1);
  };
  walk(tree, 0);
  return out;
};

/** Топ-N узлов по байтам (среди всех узлов дерева, без ограничения глубины). */
export const topNodes = (tree: SpaceNode, limit: number): SpaceNode[] => {
  const all: SpaceNode[] = [];
  const walk = (n: SpaceNode) => {
    all.push(n);
    for (const c of n.children) walk(c);
  };
  walk(tree);
  return all.sort((a, b) => b.bytes - a.bytes).slice(0, limit);
};

/** Доля занятого места на диске в процентах (0..100). */
export const diskUsedPercent = (rep: SpaceReport): number => {
  if (rep.disk_total <= 0) return 0;
  return Math.min(100, Math.round(((rep.disk_total - rep.disk_free) / rep.disk_total) * 100));
};

/** Есть ли что показывать. */
export const hasSpaceContent = (rep: SpaceReport): boolean =>
  rep.total_files > 0 || rep.total_bytes > 0 || rep.tree.children.length > 0;
