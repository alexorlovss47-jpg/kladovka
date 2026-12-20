/**
 * Тесты фронта без зависимостей: node --experimental-strip-types --test.
 *
 * Покрывает чистую логику, которую легко сломать при правках: горячие
 * клавиши (пересечения, формирование комбинации) и сортировку/крошки.
 */

import test from "node:test";
import assert from "node:assert/strict";
import { eventToCombo, prettyCombo, conflictOf, DEFAULT_KEYS } from "../src/hooks/useKeymap.ts";
import { compareEntries, buildCrumbs, baseName, iconFor, fileTemplates } from "../src/format.ts";
import { fmtSizeWith } from "../src/format.ts";
import { applyQuickFilter, isFilterActive, DEFAULT_QUICK } from "../src/hooks/useSearch.ts";
import { filterApps } from "../src/hooks/useApps.ts";
import { rangePaths } from "../src/selection.ts";
import { dict } from "../src/i18n.ts";
import { shouldShowOnboarding, dismissOnboarding, ONBOARDING_KEY } from "../src/onboarding.ts";
import { isNewer } from "../src/hooks/useUpdateCheck.ts";
import { sharePercent, sortRowsBySize, kindLabelKey, kindIcon, hasContent } from "../src/kindcats.ts";
import { flattenTree, topNodes, diskUsedPercent, hasSpaceContent } from "../src/space.ts";
import type { ActionName, AppEntry, Entry, KindBreakdown, KindRow, SpaceNode, SpaceReport } from "../src/types.ts";

type Combo = {
  key: string;
  metaKey?: boolean;
  ctrlKey?: boolean;
  altKey?: boolean;
  shiftKey?: boolean;
};

const combo = (c: Combo) => eventToCombo(c as unknown as KeyboardEvent);

// ---------- словари ----------

test("ru и en содержат одинаковые ключи", () => {
  const ruKeys = Object.keys(dict.ru).sort();
  const enKeys = Object.keys(dict.en).sort();
  assert.deepEqual(enKeys, ruKeys);
});

test("нет пустых переводов", () => {
  for (const lang of ["ru", "en"] as const) {
    for (const [k, v] of Object.entries(dict[lang])) {
      assert.ok(String(v).length > 0, `${lang}.${k} пустой`);
    }
  }
});

// ---------- горячие клавиши ----------

test("каждое действие имеет сочетание по умолчанию", () => {
  const actions: ActionName[] = [
    "newTab", "closeTab", "nextTab", "prevTab", "focusOtherPane", "toggleDualPane",
    "newWindow", "newFolder", "goUp", "goBack", "goForward", "openEntry", "rename",
    "trash", "selectAll", "copy", "cut", "paste", "focusSearch", "help", "refresh",
    "toggleHidden",
  ];
  for (const a of actions) {
    assert.ok(DEFAULT_KEYS[a], `нет умолчания для ${a}`);
  }
});

test("у сочетаний по умолчанию нет пересечений", () => {
  const seen = new Map<string, ActionName>();
  for (const [action, binding] of Object.entries(DEFAULT_KEYS) as [ActionName, string][]) {
    const prev = seen.get(binding);
    assert.equal(prev, undefined, `пересечение ${binding}: ${prev} и ${action}`);
    seen.set(binding, action);
  }
});

test("conflictOf находит занятое действие", () => {
  const keys = { ...DEFAULT_KEYS, copy: "cmd+shift+z" };
  assert.equal(conflictOf(keys, "cut", "cmd+shift+z"), "copy");
  assert.equal(conflictOf(keys, "paste", "cmd+shift+q"), null);
});

test("eventToCombo собирает комбинацию", () => {
  assert.equal(combo({ key: "T", metaKey: true }), "cmd+t");
  assert.equal(combo({ key: "ArrowLeft", metaKey: true, altKey: true }), "cmd+alt+ArrowLeft");
  assert.equal(combo({ key: "F2" }), "F2");
  assert.equal(combo({ key: "Backspace", metaKey: true, ctrlKey: true }), "cmd+ctrl+Backspace");
});

test("одиночный модификатор — не комбинация", () => {
  assert.equal(combo({ key: "Meta", metaKey: true }), "");
  assert.equal(combo({ key: "Shift", shiftKey: true }), "");
});

test("prettyCombo рисует символы macOS", () => {
  assert.equal(prettyCombo("cmd+shift+t"), "⌘⇧T");
  assert.equal(prettyCombo("cmd+alt+ArrowLeft"), "⌘⌥←");
  assert.equal(prettyCombo("f2"), "F2");
});

// ---------- сортировка ----------

const mk = (name: string, opts: Partial<Entry> = {}): Entry => ({
  name,
  path: `/x/${name}`,
  is_dir: false,
  is_symlink: false,
  size: 0,
  modified: 0,
  extension: null,
  is_hidden: false,
  ...opts,
});

test("папки всегда идут первыми", () => {
  const list = [mk("b.txt"), mk("a", { is_dir: true }), mk("c.txt")];
  const sorted = [...list].sort(compareEntries("name", 1));
  assert.deepEqual(sorted.map((e) => e.name), ["a", "b.txt", "c.txt"]);
});

test("числовое сравнение имён: file2 раньше file10", () => {
  const list = [mk("file10.txt"), mk("file2.txt")];
  const sorted = [...list].sort(compareEntries("name", 1));
  assert.deepEqual(sorted.map((e) => e.name), ["file2.txt", "file10.txt"]);
});

test("сортировка по размеру и дате учитывает направление", () => {
  const list = [mk("small", { size: 10 }), mk("big", { size: 1000 })];
  assert.deepEqual(
    [...list].sort(compareEntries("size", -1)).map((e) => e.name),
    ["big", "small"],
  );
  assert.deepEqual(
    [...list].sort(compareEntries("size", 1)).map((e) => e.name),
    ["small", "big"],
  );

  const dated = [mk("old", { modified: 100 }), mk("new", { modified: 900 })];
  assert.deepEqual(
    [...dated].sort(compareEntries("date", -1)).map((e) => e.name),
    ["new", "old"],
  );
});

test("сортировка не мутирует исходный массив", () => {
  const list = [mk("b"), mk("a")];
  [...list].sort(compareEntries("name", 1));
  assert.deepEqual(list.map((e) => e.name), ["b", "a"]);
});

// ---------- пути ----------

test("buildCrumbs разбивает путь", () => {
  assert.deepEqual(buildCrumbs("/Users/demo/docs"), [
    { label: "/", path: "/" },
    { label: "Users", path: "/Users" },
    { label: "demo", path: "/Users/demo" },
    { label: "docs", path: "/Users/demo/docs" },
  ]);
});

test("buildCrumbs на корне", () => {
  assert.deepEqual(buildCrumbs("/"), [{ label: "/", path: "/" }]);
  assert.deepEqual(buildCrumbs(undefined), []);
});

test("baseName берёт последний сегмент", () => {
  assert.equal(baseName("/a/b/c.txt"), "c.txt");
  assert.equal(baseName("/"), "");
});

test("iconFor различает типы", () => {
  assert.equal(iconFor(mk("d", { is_dir: true })), "📁");
  assert.equal(iconFor(mk("a.png", { extension: "png" })), "🖼");
  assert.equal(iconFor(mk("a.zip", { extension: "zip" })), "📦");
  assert.equal(iconFor(mk("a.rs", { extension: "rs" })), "📄");
  assert.equal(iconFor(mk("a.bin", { extension: "bin" })), "📃");
});

// ---------- предпросмотр (этап 4) ----------

test("все новые ключи предпросмотра есть в обоих языках", () => {
  const keys = [
    "preview", "previewEmpty", "previewFolderHint", "kindImage", "kindPdf", "kindText",
    "kindBinary", "kindDirectory", "kindSymlink", "explKindOther", "pages", "pagesUnknown",
    "tooLarge", "loadAnyway", "shown", "of", "noPreviewBinary", "infoKind", "infoSize",
    "infoDimensions", "infoModified", "infoCreated", "infoLocation", "px",
    "notApplicable", "togglePreview", "actionTogglePreview",
  ] as const;
  for (const k of keys) {
    assert.ok(dict.ru[k], `ru.${k} отсутствует`);
    assert.ok(dict.en[k], `en.${k} отсутствует`);
  }
});

test("хоткей предпросмотра есть и не конфликтует", () => {
  assert.equal(DEFAULT_KEYS.togglePreview, "cmd+i");
  assert.equal(conflictOf(DEFAULT_KEYS, "togglePreview", "cmd+i"), null);
  // И он не совпадает ни с одним другим действием.
  const others = (Object.entries(DEFAULT_KEYS) as [ActionName, string][])
    .filter(([a]) => a !== "togglePreview")
    .map(([, v]) => v);
  assert.ok(!others.includes("cmd+i"), "cmd+i занят другим действием");
});

test("размеры форматируются по единицам словаря", () => {
  const fmt = fmtSizeWith(dict.ru);
  assert.equal(fmt(null), "");
  assert.ok(fmt(512).includes(dict.ru.b), "байты");
  assert.ok(fmt(2048).includes(dict.ru.kb), "килобайты");
  assert.ok(fmt(5 * 1024 * 1024).includes(dict.ru.mb), "мегабайты");
});

test("крупные размеры не дают NaN", () => {
  const fmt = fmtSizeWith(dict.ru);
  for (const n of [0, 1, 1023, 1024, 1048576, 1073741824, 5 * 1099511627776]) {
    const out = fmt(n);
    assert.ok(!out.includes("NaN"), `NaN на ${n}: ${out}`);
    assert.ok(out.length > 0);
  }
});

// ---------- фильтрация (этап 5) ----------

const NOW = 1_800_000_000; // фиксированное «сейчас» для детерминизма
const DAY = 86400;

const mkE = (name: string, opts: Partial<Entry> = {}): Entry => ({
  name,
  path: `/x/${name}`,
  is_dir: false,
  is_symlink: false,
  size: 100,
  modified: NOW - 1000, // свежий
  extension: name.includes(".") ? name.split(".").pop()!.toLowerCase() : null,
  is_hidden: false,
  ...opts,
});

test("фильтр по расширению не трогает папки", () => {
  const list = [
    mkE("a.png"),
    mkE("b.jpg"),
    mkE("dir", { is_dir: true, extension: null }),
  ];
  const out = applyQuickFilter(list, { ...DEFAULT_QUICK, ext: "png" }, NOW);
  assert.deepEqual(out.map((e) => e.name), ["a.png"], "папка не имеет типа файла");
});

test("расширение с точкой и в верхнем регистре", () => {
  const list = [mkE("a.PNG"), mkE("b.jpg")];
  assert.deepEqual(
    applyQuickFilter(list, { ...DEFAULT_QUICK, ext: ".PNG" }, NOW).map((e) => e.name),
    ["a.PNG"],
  );
});

test("фильтр по минимальному размеру", () => {
  const list = [
    mkE("small.bin", { size: 100 }),
    mkE("big.bin", { size: 5000 }),
  ];
  const out = applyQuickFilter(list, { ...DEFAULT_QUICK, minSize: 1000 }, NOW);
  assert.deepEqual(out.map((e) => e.name), ["big.bin"]);
});

test("фильтр по размеру исключает папки", () => {
  // Размер каталога неизвестен — показывать его при фильтре по размеру
  // значило бы противоречить фильтру.
  const list = [mkE("dir", { is_dir: true, size: null, extension: null }), mkE("f.bin", { size: 5000 })];
  const out = applyQuickFilter(list, { ...DEFAULT_QUICK, minSize: 1000 }, NOW);
  assert.deepEqual(out.map((e) => e.name), ["f.bin"]);
});

test("фильтр по периоду: сутки", () => {
  const list = [
    mkE("fresh.txt", { modified: NOW - 3600 }),
    mkE("old.txt", { modified: NOW - 3 * DAY }),
  ];
  assert.deepEqual(
    applyQuickFilter(list, { ...DEFAULT_QUICK, period: "day" }, NOW).map((e) => e.name),
    ["fresh.txt"],
  );
});

test("фильтр по периоду: неделя включает сутки", () => {
  const list = [
    mkE("h.txt", { modified: NOW - 3600 }),
    mkE("d3.txt", { modified: NOW - 3 * DAY }),
    mkE("d10.txt", { modified: NOW - 10 * DAY }),
  ];
  assert.deepEqual(
    applyQuickFilter(list, { ...DEFAULT_QUICK, period: "week" }, NOW).map((e) => e.name),
    ["h.txt", "d3.txt"],
  );
});

test("период all не фильтрует по дате", () => {
  const list = [mkE("ancient.txt", { modified: NOW - 3650 * DAY })];
  assert.equal(applyQuickFilter(list, DEFAULT_QUICK, NOW).length, 1);
});

test("фильтр по типу: только файлы / только папки", () => {
  const list = [mkE("f.txt"), mkE("dir", { is_dir: true, extension: null })];
  assert.deepEqual(
    applyQuickFilter(list, { ...DEFAULT_QUICK, kind: "files" }, NOW).map((e) => e.name),
    ["f.txt"],
  );
  assert.deepEqual(
    applyQuickFilter(list, { ...DEFAULT_QUICK, kind: "dirs" }, NOW).map((e) => e.name),
    ["dir"],
  );
});

test("несколько фильтров одновременно", () => {
  const list = [
    mkE("keep.png", { size: 5000, modified: NOW - 3600 }),
    mkE("small.png", { size: 10, modified: NOW - 3600 }),
    mkE("old.png", { size: 5000, modified: NOW - 100 * DAY }),
    mkE("keep.jpg", { size: 5000, modified: NOW - 3600 }),
  ];
  const out = applyQuickFilter(
    list,
    { ext: "png", minSize: 1000, maxSize: null, period: "day", kind: "files" },
    NOW,
  );
  assert.deepEqual(out.map((e) => e.name), ["keep.png"]);
});

test("пустой фильтр возвращает всё", () => {
  const list = [mkE("a.txt"), mkE("b.png"), mkE("d", { is_dir: true, extension: null })];
  assert.equal(applyQuickFilter(list, DEFAULT_QUICK, NOW).length, 3);
});

test("фильтр не мутирует исходный массив", () => {
  const list = [mkE("a.png"), mkE("b.jpg")];
  const copy = [...list];
  applyQuickFilter(list, { ...DEFAULT_QUICK, ext: "png" }, NOW);
  assert.deepEqual(list, copy);
});

test("isFilterActive различает состояния", () => {
  assert.equal(isFilterActive(DEFAULT_QUICK), false);
  assert.equal(isFilterActive({ ...DEFAULT_QUICK, ext: "png" }), true);
  assert.equal(isFilterActive({ ...DEFAULT_QUICK, minSize: 100 }), true);
  assert.equal(isFilterActive({ ...DEFAULT_QUICK, period: "day" }), true);
  assert.equal(isFilterActive({ ...DEFAULT_QUICK, kind: "files" }), true);
  assert.equal(isFilterActive({ ...DEFAULT_QUICK, ext: "   " }), false, "пробелы не считаются");
});

test("запись без даты не проходит фильтр по периоду", () => {
  const list = [mkE("nodate.txt", { modified: null })];
  assert.equal(applyQuickFilter(list, { ...DEFAULT_QUICK, period: "year" }, NOW).length, 0);
});

// ---------- дополнительные возможности (этап 6) ----------

test("новые ключи дополнительных действий есть в обоих языках", () => {
  const keys = [
    "extraMenu", "extraArchive", "extraExtract", "extraRename", "extraCompare",
    "extraFolderSize", "extraCopyPath", "archiveName", "archiveRun", "archiveHint",
    "extractHint", "extractRun", "renamePattern", "renameStart", "renameFilterName",
    "renameFilterExt", "renamePreview", "renameRun", "renameConflict", "renameSelected",
    "compareLeft", "compareRight", "compareRun", "compareOnlyLeft", "compareOnlyRight",
    "compareDifferent", "compareSame", "folderSizeTitle", "folderSizeFiles",
    "folderSizeDirs", "folderSizeBytes", "copiedPath", "extraBusy", "actionExtras",
  ] as const;
  for (const k of keys) {
    assert.ok(dict.ru[k], `ru.${k} отсутствует`);
    assert.ok(dict.en[k], `en.${k} отсутствует`);
  }
});

test("хоткей дополнительных действий не конфликтует", () => {
  assert.equal(DEFAULT_KEYS.extras, "cmd+e");
  const others = (Object.entries(DEFAULT_KEYS) as [ActionName, string][])
    .filter(([a]) => a !== "extras")
    .map(([, v]) => v);
  assert.ok(!others.includes("cmd+e"), "cmd+e уже занят");
});

test("шаблон переименования: номер и старое имя", () => {
  const apply = (pattern: string, name: string, ext: string | null, n: number) => {
    const stem = name.replace(/\.[^.]+$/, "");
    const out = pattern.replace("{n}", String(n)).replace("{name}", stem);
    return ext ? `${out}.${ext}` : out;
  };
  assert.equal(apply("photo_{n}", "a.png", "png", 1), "photo_1.png");
  assert.equal(apply("old_{name}", "a.png", "png", 1), "old_a.png");
  assert.equal(apply("x{n}", "file", null, 0), "x0");
  assert.equal(apply("{name}_{n}", "IMG_1.jpg", "jpg", 42), "IMG_1_42.jpg");
});

test("шаблон с несколькими вхождениями {n}", () => {
  const out = "{n}-{n}".replaceAll("{n}", "5");
  assert.equal(out, "5-5", "replaceAll заменяет все вхождения");
});

test("размеры форматируются для архива и папки", () => {
  const fmt = fmtSizeWith(dict.ru);
  assert.ok(fmt(2 * 1024 * 1024).includes(dict.ru.mb));
  assert.ok(fmt(0).includes(dict.ru.b));
});

test("диапазон выделения: от якоря до цели включительно", () => {
  const paths = ["a", "b", "c", "d", "e"];
  assert.deepEqual(rangePaths(paths, "b", "d"), ["b", "c", "d"]);
  // Обратный порядок (тянем вверх) даёт тот же диапазон.
  assert.deepEqual(rangePaths(paths, "d", "b"), ["b", "c", "d"]);
  // Один и тот же путь — один элемент, а не пусто.
  assert.deepEqual(rangePaths(paths, "c", "c"), ["c"]);
  // Конца нет в списке — выделять нечего.
  assert.deepEqual(rangePaths(paths, "zzz", "c"), []);
  assert.deepEqual(rangePaths(paths, "c", "zzz"), []);
  // Края списка.
  assert.deepEqual(rangePaths(paths, "a", "e"), paths);
});

test("диапазон работает на путях, а не на именах", () => {
  const paths = ["/x/2", "/x/10", "/x/1"];
  assert.deepEqual(rangePaths(paths, "/x/2", "/x/1"), ["/x/2", "/x/10", "/x/1"]);
});

// ---------- программы (сайдбар) ----------

test("фильтр программ: подстрока без учёта регистра, пустой запрос — всё", () => {
  const base = { size_bytes: null, leftovers_bytes: null, leftovers_count: 0, protected: false };
  const apps: AppEntry[] = [
    { ...base, name: "AmneziaVPN", path: "/Applications/AmneziaVPN.app", bundle_id: null, version: null, icon: null },
    { ...base, name: "Кладовка", path: "/Applications/Kladovka.app", bundle_id: null, version: null, icon: null },
    { ...base, name: "box drive", path: "/Applications/Box.app", bundle_id: null, version: null, icon: null },
  ];
  assert.equal(filterApps(apps, "").length, 3);
  assert.equal(filterApps(apps, "  ").length, 3, "пробелы — не фильтр");
  assert.deepEqual(filterApps(apps, "VPN").map((a) => a.name), ["AmneziaVPN"]);
  assert.deepEqual(filterApps(apps, "клад").map((a) => a.name), ["Кладовка"]);
  assert.deepEqual(filterApps(apps, "BOX").map((a) => a.name), ["box drive"]);
  assert.deepEqual(filterApps(apps, "неттакого"), []);
});

test("в словарях есть ключи раздела программ", () => {
  for (const k of [
    "appsSection", "appsFilter", "appsEmpty", "appsNoMatch", "appsVersion",
    "appsDetails", "footprintTitle", "footprintBundleSize", "footprintLeftovers",
    "footprintLeftoversSummary", "footprintNotCounted", "footprintCalculate",
    "footprintCalculating", "footprintProtectedWarn", "footprintNone", "footprintTotal",
  ]) {
    assert.ok(k in dict.ru && k in dict.en, `нет ключа ${k}`);
  }
});

// ---------- меню «+»: иконки шаблонов ----------

test("в меню создания файла у каждого шаблона свой значок, а не общий", () => {
  for (const lang of ["ru", "en"] as const) {
    const tpl = fileTemplates(dict[lang]);
    assert.equal(tpl.length, 10, "десять шаблонов в меню");
    for (const t of tpl) {
      assert.ok(t.icon && t.icon.length > 0, `${t.ext}: пустой значок`);
    }
    const icons = tpl.map((t) => t.icon);
    assert.equal(new Set(icons).size, icons.length, "значки не должны повторяться");
  }
});

test("значок Python — змея, Rust — краб", () => {
  const tpl = fileTemplates(dict.ru);
  assert.equal(tpl.find((t) => t.ext === "py")?.icon, "🐍");
  assert.equal(tpl.find((t) => t.ext === "rs")?.icon, "🦀");
  assert.equal(tpl.find((t) => t.ext === "html")?.icon, "🌐");
});

// ---------- проверка обновлений ----------

test("версии сравниваются по числам, а не как строки", () => {
  assert.equal(isNewer("0.1.10", "0.1.9"), true, "10 новее 9");
  assert.equal(isNewer("0.1.9", "0.1.10"), false);
  assert.equal(isNewer("v0.2.0", "0.1.9"), true);
  assert.equal(isNewer("0.1.8", "0.1.8"), false, "равные версии — не обновление");
  assert.equal(isNewer("1.0", "0.99.99"), true, "недостающие компоненты = 0");
});

test("хвосты версии не мешают сравнению", () => {
  assert.equal(isNewer("0.1.8-beta.1", "0.1.7"), true);
  assert.equal(isNewer("0.1.7+build5", "0.1.7"), false);
});

test("в словарях есть строки плашки обновления", () => {
  for (const k of [
    "updateAvailable",
    "updateDownload",
    "updateLater",
    "checkUpdates",
    "checkingUpdates",
    "upToDate",
  ] as const) {
    assert.ok(k in dict.ru && k in dict.en, `нет ключа ${k}`);
  }
  assert.ok(dict.ru.updateAvailable.includes("{v}"), "шаблон версии на месте");
  assert.ok(dict.en.updateAvailable.includes("{v}"));
});

// ---------- 0.2.6: разбивка по типам ----------

const row = (kind: KindRow["kind"], bytes: number, files = 1): KindRow => ({ kind, bytes, files });

test("sharePercent считает долю и не делит на ноль", () => {
  assert.equal(sharePercent(row("doc", 50), 200), 25);
  assert.equal(sharePercent(row("media", 0), 200), 0);
  assert.equal(sharePercent(row("doc", 10), 0), 0, "пустая разбивка — 0%, не NaN");
  assert.equal(sharePercent(row("doc", 200), 200), 100);
});

test("sortRowsBySize сортирует по убыванию и не мутирует вход", () => {
  const input = [row("doc", 10), row("media", 300), row("code", 50)];
  const out = sortRowsBySize(input);
  assert.deepEqual(out.map((r) => r.bytes), [300, 50, 10]);
  assert.deepEqual(input.map((r) => r.bytes), [10, 300, 50], "вход не мутирован");
});

test("каждая категория имеет ключ словаря и иконку", () => {
  const kinds: KindRow["kind"][] = ["doc", "media", "code", "archive", "app", "other"];
  for (const k of kinds) {
    const key = kindLabelKey(k);
    assert.ok(key in dict.ru, `ru: нет ключа ${key}`);
    assert.ok(key in dict.en, `en: нет ключа ${key}`);
    const ico = kindIcon(k);
    assert.ok(typeof ico === "string" && ico.length > 0);
  }
});

test("ключи explain-строк есть в обоих словарях", () => {
  const keys = [
    "explainTitle", "explainRecalc", "explainCalculating", "explainEmpty",
    "explKindDoc", "explKindMedia", "explKindCode", "explKindArchive",
    "explKindApp", "explKindOther", "explainFiles", "explainTotal",
    "explainBigTitle", "explainStale", "explainStaleSummary", "explainStaleNone",
    "explainIncomplete", "explainCached", "explainNoBig",
  ];
  for (const k of keys) {
    assert.ok(k in dict.ru, `ru: нет ${k}`);
    assert.ok(k in dict.en, `en: нет ${k}`);
  }
});

test("hasContent отличает пустую папку от непустой", () => {
  const empty: KindBreakdown = {
    root: "/x", rows: [], total_bytes: 0, total_files: 0, big: [],
    stale_bytes: 0, stale_files: 0, incomplete: false, calculated_at: 0,
  };
  const full: KindBreakdown = {
    ...empty, rows: [row("doc", 10)], total_bytes: 10, total_files: 1,
  };
  assert.equal(hasContent(empty), false);
  assert.equal(hasContent(full), true);
});

// ---------- 0.2.7: карта места ----------

const node = (name: string, bytes: number, children: SpaceNode[] = []): SpaceNode => ({
  path: `/${name}`,
  name,
  is_dir: children.length > 0 || !name.includes("."),
  bytes,
  files: 0,
  dirs: children.length,
  children,
  truncated: false,
});

const report = (tree: SpaceNode, total: number, diskTotal = 0, diskFree = 0): SpaceReport => ({
  root: tree.path,
  tree,
  total_bytes: total,
  total_files: 0,
  total_dirs: 0,
  disk_total: diskTotal,
  disk_free: diskFree,
  truncated: false,
  incomplete: false,
  calculated_at: 0,
});

test("flattenTree разворачивает дерево в порядок родитель-дети", () => {
  const tree = node("root", 300, [node("a", 200, [node("a1", 150)]), node("b", 100)]);
  const rows = flattenTree(tree, 300);
  assert.deepEqual(rows.map((r) => r.node.name), ["root", "a", "a1", "b"]);
  assert.equal(rows[0].depth, 0);
  assert.equal(rows[2].depth, 2);
  assert.equal(rows[0].percent, 100);
  assert.ok(Math.abs(rows[1].percent - 200 / 3) < 1e-9, "percent = bytes/total*100");
});

test("flattenTree не делит на ноль", () => {
  const tree = node("root", 0);
  const rows = flattenTree(tree, 0);
  assert.equal(rows.length, 1);
  assert.equal(rows[0].percent, 0);
});

test("topNodes сортирует по убыванию и ограничивает", () => {
  const tree = node("root", 600, [node("a", 100), node("b", 500), node("c", 300)]);
  // Корень — тоже узел, поэтому в топ-2 попадут root и b.
  const top = topNodes(tree, 2);
  assert.deepEqual(top.map((n) => n.name), ["root", "b"]);
  assert.equal(topNodes(tree, 10).length, 4, "всё дерево при limit > узлов");
});

test("diskUsedPercent считает занятость и не делит на ноль", () => {
  const r = report(node("root", 50), 50, 100, 25);
  assert.equal(diskUsedPercent(r), 75);
  const empty = report(node("root", 0), 0, 0, 0);
  assert.equal(diskUsedPercent(empty), 0);
  const full = report(node("root", 0), 0, 100, 0);
  assert.equal(diskUsedPercent(full), 100);
});

test("hasSpaceContent отличает пустую карту от непустой", () => {
  const empty = report(node("root", 0), 0);
  const full = report(node("root", 10, [node("a", 10)]), 10);
  assert.equal(hasSpaceContent(empty), false);
  assert.equal(hasSpaceContent(full), true);
});

test("ключи space-строк есть в обоих словарях", () => {
  const keys = [
    "spaceTitle", "spaceRecalc", "spaceCancel", "spaceCalculating", "spaceEmpty",
    "spaceTotal", "spaceOfDisk", "spaceDiskFree", "spaceTopTitle", "spaceTruncated",
    "spaceIncomplete", "spaceNoContent", "spaceCancelHint",
  ];
  for (const k of keys) {
    assert.ok(k in dict.ru, `ru: нет ${k}`);
    assert.ok(k in dict.en, `en: нет ${k}`);
  }
});

// ---------- treemap (0.2.9) ----------

import { layoutTreemap, treemapFromChildren } from "../src/treemap.ts";
import type { TreemapInput } from "../src/treemap.ts";

const tm = (vals: number[]): TreemapInput[] =>
  vals.map((v, i) => ({ key: "k" + i, value: v, label: "l" + i }));

test("treemap: пустой/нулевой вход даёт пустую раскладку", () => {
  assert.deepEqual(layoutTreemap([], 0, 0, 800, 600), []);
  assert.deepEqual(layoutTreemap(tm([0, -5]), 0, 0, 800, 600), []);
  assert.deepEqual(layoutTreemap(tm([5]), 0, 0, 0, 600), []);
});

test("treemap: один элемент занимает весь регион", () => {
  const [r] = layoutTreemap(tm([42]), 10, 20, 300, 400);
  assert.ok(Math.abs(r.x - 10) < 1e-9 && Math.abs(r.y - 20) < 1e-9);
  assert.ok(Math.abs(r.w - 300) < 1e-9 && Math.abs(r.h - 400) < 1e-9);
});

test("treemap: все положительные элементы разложены и вписаны в регион", () => {
  const cases = [
    [1000, 600, 400, 300, 200, 100],
    [5, 5, 5, 5],
    [50, 1, 1, 1, 1],
    [7, 6, 5, 4, 3, 2, 1, 1, 1, 1],
  ];
  for (const vals of cases) {
    for (const [W, H] of [[800, 600], [600, 800], [1600, 300]] as const) {
      const rects = layoutTreemap(tm(vals), 0, 0, W, H);
      assert.equal(rects.length, vals.length, `все элементы: ${vals} @ ${W}x${H}`);
      const keys = new Set(rects.map((r) => r.key));
      assert.equal(keys.size, vals.length, "ключи уникальны");
      const area = rects.reduce((s, r) => s + r.w * r.h, 0);
      assert.ok(Math.abs(area / (W * H) - 1) < 1e-6, `площадь = регион: ${vals} @ ${W}x${H}`);
      for (const r of rects) {
        assert.ok(r.w > 0 && r.h > 0, "положительные размеры");
        assert.ok(r.x >= -1e-9 && r.y >= -1e-9, "не левее/выше региона");
        assert.ok(r.x + r.w <= W + 1e-9 && r.y + r.h <= H + 1e-9, "не правее/ниже региона");
      }
    }
  }
});

test("treemap: площадь плитки пропорциональна value", () => {
  const rects = layoutTreemap(tm([700, 300]), 0, 0, 100, 100);
  const by = Object.fromEntries(rects.map((r) => [r.key, r]));
  // Регион 100×100 = 10000 px², доли 70/30.
  assert.ok(Math.abs(by.k0.w * by.k0.h - 7000) < 1e-6, "70% площади");
  assert.ok(Math.abs(by.k1.w * by.k1.h - 3000) < 1e-6, "30% площади");
});

test("treemap: пересечений нет", () => {
  const rects = layoutTreemap(tm([9, 8, 7, 6, 5, 4, 3, 2, 1]), 0, 0, 500, 400);
  for (let a = 0; a < rects.length; a++) {
    for (let b = a + 1; b < rects.length; b++) {
      const A = rects[a], B = rects[b];
      const overlap = Math.max(0, Math.min(A.x + A.w, B.x + B.w) - Math.max(A.x, B.x)) *
        Math.max(0, Math.min(A.y + A.h, B.y + B.h) - Math.max(A.y, B.y));
      assert.ok(overlap < 1e-6, `плитки ${A.key} и ${B.key} не пересекаются`);
    }
  }
});

test("treemap: вход не мутируется, сортировка не важна", () => {
  const input = tm([100, 60, 40]);
  const snapshot = JSON.stringify(input);
  layoutTreemap(input, 0, 0, 800, 600);
  assert.equal(JSON.stringify(input), snapshot);
  const a = layoutTreemap(tm([100, 60, 40]), 0, 0, 800, 600);
  const b = layoutTreemap(tm([40, 100, 60]), 0, 0, 800, 600);
  // Ключи привязаны к порядку входа, поэтому сравниваем только геометрию.
  const geom = (rs: typeof a) =>
    rs.map((r) => `${r.x.toFixed(3)},${r.y.toFixed(3)},${r.w.toFixed(3)},${r.h.toFixed(3)}`).sort();
  assert.deepEqual(geom(a), geom(b), "одинаковая геометрия независимо от порядка входа");
});

test("treemapFromChildren: остаток.parent-сумма-детей уходит в серую плитку", () => {
  const kids = [
    { path: "/a", name: "a", bytes: 100, is_dir: true },
    { path: "/b", name: "b", bytes: 50, is_dir: false },
  ];
  const full = treemapFromChildren(kids, 150);
  assert.equal(full.length, 2, "дети есть, остатка нет");
  assert.ok(!full.some((i) => i.kind === "rest"));
  const partial = treemapFromChildren(kids, 200);
  assert.equal(partial.length, 3);
  const rest = partial.find((i) => i.kind === "rest");
  assert.ok(rest && rest.value === 50, "остаток = 50 байт");
  assert.equal(treemapFromChildren([{ path: "/z", name: "z", bytes: 0, is_dir: true }], 10).length, 1);
});
