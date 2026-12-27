/**
 * Тесты чистой логики показа хвостов (0.2.4 — объясняющее удаление).
 *
 * node --experimental-strip-types --test tests/leftovers.test.ts
 */

import test from "node:test";
import assert from "node:assert/strict";
import { dict } from "../src/i18n.ts";
import {
  canRemove,
  canSelect,
  idleText,
  kindIcon,
  kindLabelKey,
  ownershipLabelKey,
  removabilityLabelKey,
  riskHintKey,
  riskIcon,
  riskLabelKey,
  riskOrder,
  selectablePaths,
  sortLeftovers,
  touchedText,
  willReturnLabelKey,
} from "../src/leftovers.ts";
import type {
  LeftoverKind,
  LeftoverOwnership,
  LeftoverRemovability,
  LeftoverRisk,
  LeftoverWillReturn,
} from "../src/types.ts";

const t = dict.ru;

test("каждый тип хвоста имеет ключ словаря в обоих языках", () => {
  const kinds: LeftoverKind[] = [
    "support", "scripts", "cache", "container", "group", "prefs",
    "logs", "state", "agents", "cookies", "http", "webkit",
  ];
  for (const k of kinds) {
    const key = kindLabelKey(k) as keyof typeof dict.ru;
    assert.ok(dict.ru[key], `ru: нет ключа ${key}`);
    assert.ok(dict.en[key], `en: нет ключа ${key}`);
    assert.notEqual(dict.ru[key], "", `ru: пустой ${key}`);
    assert.notEqual(dict.en[key], "", `en: пустой ${key}`);
  }
});

test("каждый вердикт имеет подпись и пояснение в обоих языках", () => {
  const risks: LeftoverRisk[] = ["safe", "caution", "keep"];
  for (const r of risks) {
    const lk = riskLabelKey(r) as keyof typeof dict.ru;
    const hk = riskHintKey(r) as keyof typeof dict.ru;
    assert.ok(dict.ru[lk] && dict.en[lk]);
    assert.ok(dict.ru[hk] && dict.en[hk]);
  }
});

test("иконки типов и вердиктов существуют в наборе", () => {
  const kinds: LeftoverKind[] = [
    "support", "scripts", "cache", "container", "group", "prefs",
    "logs", "state", "agents", "cookies", "http", "webkit",
  ];
  for (const k of kinds) {
    assert.ok(kindIcon(k), `нет иконки для ${k}`);
  }
  assert.equal(riskIcon("safe"), "check");
  assert.equal(riskIcon("keep"), "shield");
  assert.equal(riskIcon("caution"), "warning");
});

test("у каждого владельца хвоста есть подпись в обоих языках", () => {
  const owners: LeftoverOwnership[] = ["own", "helper", "other_app", "unknown"];
  for (const o of owners) {
    const key = ownershipLabelKey(o) as keyof typeof dict.ru;
    assert.ok(dict.ru[key], `ru: нет ключа ${key}`);
    assert.ok(dict.en[key], `en: нет ключа ${key}`);
  }
});

test("у каждой удаляемости есть подпись в обоих языках", () => {
  const rems: LeftoverRemovability[] = ["normal", "needs_privilege", "protected"];
  for (const r of rems) {
    const key = removabilityLabelKey(r) as keyof typeof dict.ru;
    assert.ok(dict.ru[key], `ru: нет ключа ${key}`);
    assert.ok(dict.en[key], `en: нет ключа ${key}`);
  }
});

test("удалять можно только обычные хвосты", () => {
  assert.equal(canRemove("normal"), true);
  assert.equal(canRemove("needs_privilege"), false);
  assert.equal(canRemove("protected"), false);
});

test("защищённый хвост нельзя отметить, а требующий пароль — можно", () => {
  // `protected` система не даст убрать даже с паролем — отмечать бессмысленно.
  // `needs_privilege` backend умеет привилегированный fallback, значит
  // хвост убрать можно, просто спросит пароль.
  assert.equal(canSelect("normal"), true);
  assert.equal(canSelect("needs_privilege"), true);
  assert.equal(canSelect("protected"), false);
});

test("подпись простоя строится по дням, а не по unix-времени", () => {
  assert.equal(idleText(t, null), "");
  assert.equal(idleText(t, 0), t.leftoverTouchedToday);
  assert.equal(idleText(t, 5), t.leftoverTouchedDays.replace("{days}", "5"));
  assert.equal(idleText(t, 60), t.leftoverTouchedMonths.replace("{months}", "2"));
  assert.equal(idleText(t, 400), t.leftoverTouchedYears.replace("{years}", "1"));
});

test("отметить всё выбирает только те хвосты, которые можно убрать", () => {
  const items = [
    { path: "/a", removability: "normal" as LeftoverRemovability },
    { path: "/b", removability: "protected" as LeftoverRemovability },
    { path: "/c", removability: "needs_privilege" as LeftoverRemovability },
    { path: "/d", removability: "protected" as LeftoverRemovability },
  ];
  assert.deepEqual(selectablePaths(items), ["/a", "/c"]);
});
test("дата: сегодня", () => {
  const now = 1_800_000_000;
  assert.equal(touchedText(t, now - 60, now), t.leftoverTouchedToday);
});

test("дата: дни назад", () => {
  const now = 1_800_000_000;
  const s = touchedText(t, now - 5 * 86400, now);
  assert.ok(s.includes("5"), s);
  assert.ok(s.includes("дн"), s);
});

test("дата: месяцы назад", () => {
  const now = 1_800_000_000;
  const s = touchedText(t, now - 90 * 86400, now);
  assert.ok(s.includes("3"), s);
  assert.ok(s.includes("мес"), s);
});

test("дата: годы назад", () => {
  const now = 1_800_000_000;
  const s = touchedText(t, now - 800 * 86400, now);
  assert.ok(s.includes("2"), s);
  assert.ok(s.includes("г."), s);
});

test("дата: пусто без времени изменения", () => {
  assert.equal(touchedText(t, null, 1_800_000_000), "");
});

test("дата в прошлом из будущего не даёт отрицательных дней", () => {
  const now = 1_800_000_000;
  assert.equal(touchedText(t, now + 5000, now), t.leftoverTouchedToday);
});

test("порядок вердиктов: keep выше caution выше safe", () => {
  assert.ok(riskOrder("keep") < riskOrder("caution"));
  assert.ok(riskOrder("caution") < riskOrder("safe"));
});

test("сортировка хвостов: сначала опасные, потом по размеру", () => {
  const items = [
    { risk: "safe" as LeftoverRisk, bytes: 10 },
    { risk: "keep" as LeftoverRisk, bytes: 5 },
    { risk: "caution" as LeftoverRisk, bytes: 100 },
    { risk: "keep" as LeftoverRisk, bytes: 50 },
  ];
  const sorted = sortLeftovers(items);
  assert.deepEqual(
    sorted.map((i) => `${i.risk}:${i.bytes}`),
    ["keep:50", "keep:5", "caution:100", "safe:10"],
  );
});

test("сортировка не мутирует исходный массив", () => {
  const items = [
    { risk: "safe" as LeftoverRisk, bytes: 1 },
    { risk: "keep" as LeftoverRisk, bytes: 2 },
  ];
  const copy = [...items];
  sortLeftovers(items);
  assert.deepEqual(items, copy);
});


// 0.3.3 — «что будет с хвостом»: три состояния вместо булева флага.
test("will_return: три состояния, у каждого своя подпись", () => {
  assert.equal(willReturnLabelKey("returns"), "leftoverWillReturn");
  assert.equal(willReturnLabelKey("stays"), "leftoverWillNotReturn");
  // Защищённый системой: отдельной подписи нет — про это говорит
  // метка удаляемости, дважды в одной строке выглядит тавтологией.
  assert.equal(willReturnLabelKey("unremovable"), null);
});

test("подписи will_return переведены в оба языка", () => {
  for (const key of ["leftoverWillReturn", "leftoverWillNotReturn"] as const) {
    assert.ok(dict.ru[key], "нет ru-строки: " + key);
    assert.ok(dict.en[key], "нет en-строки: " + key);
  }
});

test("все состояния will_return покрыты", () => {
  const all: LeftoverWillReturn[] = ["returns", "stays", "unremovable"];
  for (const w of all) {
    assert.ok(
      w === "unremovable" || willReturnLabelKey(w) !== null,
      "у состояния " + w + " нет подписи",
    );
  }
});
