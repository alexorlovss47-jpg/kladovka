// Рендер LeftoversPanel через vite ssrLoadModule: TSX нельзя импортировать
// напрямую node --experimental-strip-types (не понимает JSX).
//
// Регресс-проверка на баг 0.2.4: useMemo стоял ПОСЛЕ раннего
// `if (leftovers === null) return ...`. При переходе null → массив число
// хуков менялось (2 → 3), React падал с «Rendered more hooks than during
// the previous render» — приложение оставалось с пустым чёрным окном.
import { createServer } from "vite";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";

const server = await createServer({
  root: process.cwd(),
  logLevel: "error",
  server: { middlewareMode: true },
  appType: "custom",
});

const mod = await server.ssrLoadModule("/src/components/LeftoversPanel.tsx");
const { dict } = await server.ssrLoadModule("/src/i18n.ts");

const t = dict.ru;
const base = {
  path: "/Users/x/Library/Caches/com.example.app",
  source: "com.example.app",
  bytes: 1024,
  files: 3,
  is_dir: true,
  kind: "cache",
  modified: Math.floor(Date.now() / 1000),
  idle_days: 3,
  risk: "safe",
  will_return: "returns",
  ownership: "own",
  removability: "normal",
};

const props = (leftovers) => ({
  t,
  leftovers,
  checked: new Set(),
  onToggle: () => {},
  onCheckAll: () => {},
  onTrash: () => {},
  busy: false,
});

const render = (leftovers) => renderToStaticMarkup(h(mod.LeftoversPanel, props(leftovers)));

const cases = [
  ["тип хвоста", render([base]), "Кэш"],
  ["вердикт safe", render([base]), "Можно смело"],
  ["вердикт keep", render([{ ...base, kind: "group", risk: "keep" }]), "Лучше не трогать"],
  ["вердикт caution", render([{ ...base, kind: "prefs", risk: "caution" }]), "С осторожностью"],
  [
    "дата",
    render([{ ...base, modified: Math.floor(Date.now() / 1000) - 3 * 86400 }]),
    "трогали",
  ],
  ["вернётся само", render([base]), "Вернётся само"],
  ["не вернётся само", render([{ ...base, will_return: "stays" }]), "Не вернётся само"],
  [
    "защищённый: нет отдельной подписи (иначе тавтология)",
    render([{ ...base, will_return: "unremovable", removability: "protected" }]),
    "защищено системой",
  ],
  ["размер", render([{ ...base, bytes: 2048 }]), "2.0 КБ"],
  [
    "размер неизвестен (не 0 Б)",
    render([{ ...base, bytes: 0, size_unknown: true }]),
    "размер неизвестен",
  ],
  [
    "честный ноль — остаётся 0 Б",
    render([{ ...base, bytes: 0, size_unknown: false }]),
    "0 Б",
  ],
  ["владелец виден в строке", render([base]), "её хвост"],
  ["удаляемость видна", render([{ ...base, removability: "needs_privilege" }]), "нужен пароль"],
  ["защищённый хвост помечен", render([{ ...base, removability: "protected" }]), "защищено системой"],
  ["подсказка что можно отметить", render([base]), "Отметьте хвосты, которые хотите убрать"],
  ["подпись кнопки убрать", render([base]), "Убрать только хвосты"],
  ["шапка: выделить все есть", render([base]), "Выделить все"],
  ["шапка: счётчик выбранных", render([base]), "выбрано"],
  ["загрузка (null)", render(null), "Ищу хвосты"],
  ["пустой список", render([]), "Хвостов не нашлось"],
];

let fail = 0;
for (const [name, html, needle] of cases) {
  const ok = html.includes(needle);
  console.log(`${ok ? "PASS" : "FAIL"} ${name} (ищем "${needle}")`);
  if (!ok) {
    console.log(html.slice(0, 1500));
    fail++;
  }
}

// Защищённый системой хвост: НЕ должно быть подписи «вернётся/не вернётся» —
// про «убрать нельзя» уже говорит метка удаляемости.
const unrem = render([{ ...base, will_return: "unremovable", removability: "protected" }]);
if (unrem.includes("Вернётся само") || unrem.includes("Не вернётся само")) {
  console.log("FAIL unremovable: лишняя подпись will_return");
  fail++;
} else {
  console.log("PASS unremovable: подписи will_return нет");
}

// Порядок: keep выше caution выше safe.
const ordered = render([
  { ...base, path: "/a/safe", risk: "safe", bytes: 10 },
  { ...base, path: "/b/keep", kind: "group", risk: "keep", bytes: 10 },
  { ...base, path: "/c/caution", kind: "prefs", risk: "caution", bytes: 10 },
]);
const iKeep = ordered.indexOf("/b/keep");
const iCaut = ordered.indexOf("/c/caution");
const iSafe = ordered.indexOf("/a/safe");
const orderOk = iKeep >= 0 && iKeep < iCaut && iCaut < iSafe;
console.log(`${orderOk ? "PASS" : "FAIL"} порядок: keep выше caution выше safe`);
if (!orderOk) {
  console.log(ordered.slice(0, 1500));
  fail++;
}

// Защищённый хвост: чекбокс заблокирован, строка приглушена.
const prot = render([{ ...base, removability: "protected" }]);
if (!prot.includes("disabled")) {
  console.log("FAIL защищённый хвост: чекбокс не заблокирован");
  fail++;
} else {
  console.log("PASS защищённый хвост: чекбокс заблокирован");
}

// Отмеченная строка получает отдельный класс (видна подсветка).
const marked = renderToStaticMarkup(
  h(mod.LeftoversPanel, {
    ...props([base]),
    checked: new Set([base.path]),
  }),
);
if (!marked.includes("leftover-row-checked")) {
  console.log("FAIL отмеченная строка: нет класса подсветки");
  fail++;
} else {
  console.log("PASS отмеченная строка: класс подсветки есть");
}

// Регресс баг-0.2.4: последовательные рендеры null → массив → пустой.
// Раньше на переходе менялось число хуков и React падал.
try {
  for (const step of [null, [base], []]) {
    const html = render(step);
    if (!html || html.length < 10) {
      console.log(`FAIL переход null → массив: пустой HTML на шаге ${step === null ? "null" : "список"}`);
      fail++;
    }
  }
  console.log("PASS переход null → массив → пустой без исключений");
} catch (e) {
  console.log(`FAIL переход null → массив: исключение ${e.message}`);
  fail++;
}

await server.close();
console.log(fail === 0 ? "ALL PASS" : `FAILURES: ${fail}`);
process.exit(fail === 0 ? 0 : 1);
