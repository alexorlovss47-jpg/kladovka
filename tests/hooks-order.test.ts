/**
 * Линтер-тест: все хуки React должны стоять ДО ранних `return`.
 *
 * Баг (0.2.4): в `LeftoversPanel` `useMemo` стоял после
 * `if (leftovers === null) return ...`. При переходе null → массив число
 * хуков менялось (2 → 3), React падал с «Rendered more hooks than during
 * the previous render», и приложение оставалось с пустым чёрным окном.
 *
 * Проверка статическая по ГЛУБИНЕ СКОБОК: тело компонента — глубина 1.
 * Ранний выход компонента — `return (` / `return <` на глубине 1 (тело
 * компонента) либо на глубине 2 внутри if-блока тела компонента. Хук ПОСЛЕ
 * такого выхода и на глубине тела компонента — нарушение.
 *
 * `return () => {...}` — это cleanup внутри useEffect, а не выход.
 */

import test from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const ROOT = new URL("..", import.meta.url).pathname;

const HOOK = /\buse(Memo|State|Effect|Ref|Callback|Reducer|LayoutEffect)\s*\(/;
/** Ранний выход компонента. `return () =>` — cleanup, а не выход. */
const EARLY_RETURN = /^\s*return\s*(\(|<)/;
const CLEANUP_RETURN = /^\s*return\s*\(\s*\)\s*=>/;

/**
 * Глубина скобок на строке ДО её обработки. Строковые литералы и
 * комментарии вычищаются, чтобы не считать скобки внутри.
 */
function depthAfter(lines: string[], upto: number): number {
  let depth = 0;
  for (let i = 0; i < upto; i++) {
    const line = lines[i]
      .replace(/"(?:[^"\\]|\\.)*"/g, '""')
      .replace(/\/\/.*$/, "");
    for (const ch of line) {
      if (ch === "{") depth++;
      else if (ch === "}") depth--;
    }
  }
  return depth;
}

/**
 * Найти хуки после раннего return компонента.
 * Возвращает список нарушений вида "строка N: текст".
 */
function hookAfterEarlyReturn(source: string): string[] {
  const lines = source.split("\n");
  const offenders: string[] = [];

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (!HOOK.test(line)) continue;

    // Глубина скобок ДО строки с хуком. Хук в теле компонента = 1
    // (тело функции/компонента). Если больше — это вложенная функция,
    // закон одинаковых хуков её не касается.
    const depth = depthAfter(lines, i);
    if (depth !== 1) continue;

    // Ищем выше ранний выход компонента: `return (` / `return <` на глубине 1
    // либо на глубине 2 внутри if-блока тела компонента.
    let found = false;
    for (let j = 0; j < i; j++) {
      const l = lines[j];
      if (!EARLY_RETURN.test(l) || CLEANUP_RETURN.test(l)) continue;
      const d = depthAfter(lines, j);
      if (d === 1 || d === 2) {
        found = true;
        break;
      }
    }
    if (found) offenders.push(`строка ${i + 1}: ${line.trim()}`);
  }
  return offenders;
}

/** Все .tsx файлы фронта. */
function tsxFiles(dir: string): string[] {
  return readdirSync(dir)
    .filter((n: string) => n.endsWith(".tsx"))
    .map((n: string) => join(dir, n));
}

test("ни в одном компоненте нет хука после раннего return", () => {
  const files = [
    ...tsxFiles(join(ROOT, "src/components")),
    join(ROOT, "src/App.tsx"),
  ];
  const problems: string[] = [];
  for (const file of files) {
    for (const o of hookAfterEarlyReturn(readFileSync(file, "utf8"))) {
      problems.push(`${file}: ${o}`);
    }
  }
  assert.deepEqual(problems, [], "хуки после раннего return:\n" + problems.join("\n"));
});

test("LeftoversPanel: все хуки выше ранних return", () => {
  const src = readFileSync(join(ROOT, "src/components/LeftoversPanel.tsx"), "utf8");
  const lines: string[] = src.split("\n");
  const lastHook = lines.reduce(
    (acc: number, line: string, i: number) => (HOOK.test(line) ? i : acc),
    -1,
  );
  const firstReturn = lines.findIndex((l: string) => EARLY_RETURN.test(l));
  assert.ok(lastHook >= 0, "в файле должны быть хуки");
  assert.ok(firstReturn >= 0, "в файле должен быть ранний return");
  assert.ok(
    lastHook < firstReturn,
    `последний хук (строка ${lastHook + 1}) должен быть выше раннего return (строка ${firstReturn + 1})`,
  );
});

test("линтер ловит нарушение: хук после раннего return находится", () => {
  // Синтетический пример с тем же багом — линтер обязан его увидеть.
  const bad = [
    "function X({ rows }) {",
    "  const a = useMemo(() => 1, []);",
    "  if (rows === null) {",
    "    return <div>loading</div>;",
    "  }",
    "  const b = useMemo(() => 2, []);",
    "  return <div>{a + b}</div>;",
    "}",
  ].join("\n");
  const offenders = hookAfterEarlyReturn(bad);
  assert.equal(offenders.length, 1, "линтер должен найти хук после раннего return");
  assert.ok(offenders[0].includes("useMemo"), offenders[0]);
});

test("линтер не ругается на cleanup `return () =>` внутри useEffect", () => {
  const good = [
    "function Y({ rows }) {",
    "  useEffect(() => {",
    "    const h = () => {};",
    "    window.addEventListener('k', h);",
    "    return () => window.removeEventListener('k', h);",
    "  }, []);",
    "  if (!rows) return <div>empty</div>;",
    "  return <div>{rows}</div>;",
    "}",
  ].join("\n");
  assert.deepEqual(hookAfterEarlyReturn(good), []);
});

test("линтер не ругается на хук внутри вложенной функции", () => {
  const nested = [
    "function Z({ rows }) {",
    "  const f = useCallback(() => {",
    "    const g = useMemo(() => 1, []);",
    "    return g;",
    "  }, []);",
    "  if (!rows) return <div>empty</div>;",
    "  return <div onClick={f}>{rows}</div>;",
    "}",
  ].join("\n");
  assert.deepEqual(hookAfterEarlyReturn(nested), []);
});
