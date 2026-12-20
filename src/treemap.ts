/**
 * Squarified treemap (0.2.9) — раскладка прямоугольников без зависимостей.
 *
 * Алгоритм Bruls, Huizing, van Wijk (2000): строку наполняем жадно, пока
 * худшее соотношение сторон в ней (при стороне укладки min(w,h)) не начнёт
 * расти — тогда строка фиксируется полосой вдоль кратчайшей стороны региона,
 * и остаток региона продолжается перпендикулярно. Квадратнее, чем простой
 * slice-and-dice: широкие и узкие плитки редки.
 *
 * Инварианты (тесты в tests/frontend.test.ts): все положительные элементы
 * разложены, площадь точно пропорциональна value, ничего не выходит за
 * регион, пересечений нет.
 */

export type TreemapInput = {
  /** Уникальный ключ плитки (путь). */
  key: string;
  /** Вес = байты. Значения <= 0 отбрасываются. */
  value: number;
  /** Подпись для рендера. */
  label: string;
  /** Флаг для цвета: папка/файл/остаток. */
  kind?: "dir" | "file" | "rest";
};

export type TreemapRect = TreemapInput & {
  x: number;
  y: number;
  w: number;
  h: number;
};

/** Худшее соотношение сторон строки площадей `areas` при длине укладки `side`. */
const worstRatio = (areas: number[], side: number): number => {
  let sum = 0;
  let min = Infinity;
  let max = 0;
  for (const a of areas) {
    sum += a;
    if (a < min) min = a;
    if (a > max) max = a;
  }
  if (sum <= 0 || side <= 0 || min <= 0) return Infinity;
  const s2 = sum * sum;
  const w2 = side * side;
  return Math.max((w2 * max) / s2, s2 / (w2 * min));
};

/**
 * Разложить `items` по прямоугольнику (x, y, w, h). Площади плиток
 * пропорциональны value. Вход не мутируется.
 */
export const layoutTreemap = (
  items: TreemapInput[],
  x: number,
  y: number,
  w: number,
  h: number,
): TreemapRect[] => {
  const pos = items.filter((i) => i.value > 0);
  const total = pos.reduce((s, i) => s + i.value, 0);
  if (!pos.length || total <= 0 || w <= 0 || h <= 0) return [];

  // Площади в единицах региона: вся область w*h распределяется целиком.
  const scale = (w * h) / total;
  const sorted = [...pos].sort((a, b) => b.value - a.value);
  const areas = sorted.map((i) => i.value * scale);

  const out: TreemapRect[] = [];
  let rx = x;
  let ry = y;
  let rw = w;
  let rh = h;
  let row: number[] = []; // площади текущей растущей строки
  let rowStart = 0; // индекс первого элемента строки в sorted/areas
  let i = 0;

  // Текущая сторона укладки — кратчайшая сторона региона. Полоса строится
  // вдоль неё: если короче высота — это вертикальная колонка слева,
  // если короче ширина — горизонтальная полоса сверху.
  const flushRow = () => {
    if (!row.length) return;
    const sum = row.reduce((s, a) => s + a, 0);
    if (rh <= rw) {
      const thickness = sum / rh;
      let oy = ry;
      for (let k = 0; k < row.length; k++) {
        const ih = row[k] / thickness;
        out.push({ ...sorted[rowStart + k], x: rx, y: oy, w: thickness, h: ih });
        oy += ih;
      }
      rx += thickness;
      rw -= thickness;
    } else {
      const thickness = sum / rw;
      let ox = rx;
      for (let k = 0; k < row.length; k++) {
        const iw = row[k] / thickness;
        out.push({ ...sorted[rowStart + k], x: ox, y: ry, w: iw, h: thickness });
        ox += iw;
      }
      ry += thickness;
      rh -= thickness;
    }
    row = [];
  };

  while (i < areas.length) {
    const side = Math.min(rw, rh);
    if (side <= 0) break;
    if (!row.length) rowStart = i;
    const next = areas[i];
    if (row.length && worstRatio([...row, next], side) > worstRatio(row, side)) {
      flushRow(); // `next` не потреблён — начнёт следующую строку
      continue;
    }
    row.push(next);
    i++;
  }
  flushRow();

  // На случай выровленного остатка (регион схлопнулся, а строка осталась):
  // дожимаем, пока есть площадь — иначе инвариант «все элементы на месте».
  while (row.length && Math.min(rw, rh) > 0) flushRow();
  return out;
};

/** Плитки children дерева + серый «остаток», если parent больше суммы детей. */
export const treemapFromChildren = (
  children: { path: string; name: string; bytes: number; is_dir: boolean }[],
  parentBytes: number,
): TreemapInput[] => {
  const items: TreemapInput[] = children
    .filter((c) => c.bytes > 0)
    .map((c) => ({
      key: c.path,
      value: c.bytes,
      label: c.name,
      kind: c.is_dir ? ("dir" as const) : ("file" as const),
    }));
  const shown = children.reduce((s, c) => s + Math.max(0, c.bytes), 0);
  const rest = parentBytes - shown;
  if (rest > 0) {
    items.push({ key: "__rest__", value: rest, label: "", kind: "rest" });
  }
  return items;
};
