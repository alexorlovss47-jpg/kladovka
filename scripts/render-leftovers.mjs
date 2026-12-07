// Рендер LeftoversPanel через vite ssrLoadModule: TSX нельзя импортировать
// напрямую node --experimental-strip-types (не понимает JSX).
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
  risk: "safe",
  will_return: true,
};

const render = (items) =>
  renderToStaticMarkup(
    h(mod.LeftoversPanel, {
      t,
      leftovers: items,
      checked: new Set(),
      onToggle: () => {},
      onCheckAll: () => {},
      onTrash: () => {},
      busy: false,
    }),
  );

const cases = [
  ["тип хвоста", render([{ ...base }]), "Кэш"],
  ["вердикт safe", render([{ ...base }]), "Можно смело"],
  ["вердикт keep", render([{ ...base, kind: "group", risk: "keep" }]), "Лучше не трогать"],
  ["вердикт caution", render([{ ...base, kind: "prefs", risk: "caution" }]), "С осторожностью"],
  ["дата", render([{ ...base, modified: Math.floor(Date.now() / 1000) - 3 * 86400 }]), "трогали"],
  ["вернётся само", render([{ ...base }]), "Вернётся само"],
  [
    "порядок: keep выше caution выше safe",
    render([
      { ...base, path: "/a/safe", risk: "safe", bytes: 10 },
      { ...base, path: "/b/keep", kind: "group", risk: "keep", bytes: 10 },
      { ...base, path: "/c/caution", kind: "prefs", risk: "caution", bytes: 10 },
    ]),
    null,
  ],
  ["размер", render([{ ...base, bytes: 2048 }]), "2.0 КБ"],
  ["пустой список", render([]), "Хвостов не нашлось"],
];

let fail = 0;
for (const [name, html, needle] of cases) {
  if (needle === null) {
    const iKeep = html.indexOf("/b/keep");
    const iCaut = html.indexOf("/c/caution");
    const iSafe = html.indexOf("/a/safe");
    const ok = iKeep >= 0 && iKeep < iCaut && iCaut < iSafe;
    console.log(`${ok ? "PASS" : "FAIL"} ${name}`);
    if (!ok) {
      console.log(html.slice(0, 1500));
      fail++;
    }
    continue;
  }
  const ok = html.includes(needle);
  console.log(`${ok ? "PASS" : "FAIL"} ${name} (ищем "${needle}")`);
  if (!ok) {
    console.log(html.slice(0, 1500));
    fail++;
  }
}
await server.close();
console.log(fail === 0 ? "ALL PASS" : `FAILURES: ${fail}`);
process.exit(fail === 0 ? 0 : 1);
