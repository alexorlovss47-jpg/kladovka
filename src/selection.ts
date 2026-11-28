/** Выделение диапазона: общая логика для Shift-клика и протяжки мышью. */

/**
 * Пути от `from` до `to` включительно, в порядке списка.
 * Если хотя бы один из концов не найден — пустой массив (выделять нечего).
 */
export function rangePaths(paths: string[], from: string, to: string): string[] {
  const a = paths.indexOf(from);
  const b = paths.indexOf(to);
  if (a < 0 || b < 0) return [];
  const lo = Math.min(a, b);
  const hi = Math.max(a, b);
  return paths.slice(lo, hi + 1);
}
