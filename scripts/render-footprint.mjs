// SSR-рендер AppFootprintModal и LeftoversPanel в режиме readOnly:
// jsx-ошибки и «хук после return» ловятся без запуска приложения.
//
// Запуск: node scripts/render-footprint.mjs
import { createServer } from "vite";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";

const server = await createServer({
  root: process.cwd(),
  logLevel: "error",
  server: { middlewareMode: true },
  appType: "custom",
});

const { dict } = await server.ssrLoadModule("/src/i18n.ts");
const { LeftoversPanel } = await server.ssrLoadModule("/src/components/LeftoversPanel.tsx");

const t = dict.ru;
const leftover = {
  path: "/Users/x/Library/Caches/com.example.app",
  source: "com.example.app",
  bytes: 1024,
  files: 3,
  is_dir: true,
  kind: "cache",
  risk: "safe",
  modified: Math.floor(Date.now() / 1000),
  will_return: true,
};

const full = renderToStaticMarkup(
  h(LeftoversPanel, {
    t,
    leftovers: [leftover],
    checked: new Set([leftover.path]),
    onToggle: () => {},
    onCheckAll: () => {},
    onTrash: () => {},
    busy: false,
  }),
);
const ro = renderToStaticMarkup(
  h(LeftoversPanel, {
    t,
    leftovers: [leftover],
    checked: new Set(),
    onToggle: () => {},
    onCheckAll: () => {},
    onTrash: () => {},
    busy: false,
    readOnly: true,
  }),
);

console.log("full: чекбоксы:", (full.match(/type="checkbox"/g) || []).length, "| кнопка удаления:", full.includes("Убрать"));
console.log("readOnly: чекбоксы:", (ro.match(/type="checkbox"/g) || []).length, "| кнопка удаления:", ro.includes("Убрать"));

if ((full.match(/type="checkbox"/g) || []).length !== 1) throw new Error("в обычном режиме должен быть 1 чекбокс");
if (!full.includes("Убрать")) throw new Error("в обычном режиме должна быть кнопка удаления");
if ((ro.match(/type="checkbox"/g) || []).length !== 0) throw new Error("в readOnly чекбоксов быть не должно");
if (ro.includes("Убрать")) throw new Error("в readOnly кнопки удаления быть не должно");
// Содержимое при этом на месте:
if (!ro.includes("Кэш") || !ro.includes("Можно смело")) throw new Error("readOnly потерял данные хвоста");
console.log("render-footprint: OK");
await server.close();
