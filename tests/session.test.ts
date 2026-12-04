/** Тесты сохранения и восстановления сессии (вкладки, пути, сортировка). */

import { test } from "node:test";
import assert from "node:assert";
import { serializeSession, deserializeSession, type PersistedSession } from "../src/session.ts";

test("пустая сессия сериализуется в базовый JSON", () => {
  const empty = serializeSession([]);
  assert.ok(empty.includes('"panels":[]'));
  assert.strictEqual(deserializeSession(empty)?.length, 0);
});

test("round-trip: одна панель с одной вкладкой", () => {
  const panels = [
    {
      id: "p1",
      tabs: [
        {
          id: "t1",
          history: ["/Users/test/Documents"],
          histIdx: 0,
          listing: null,
          loading: false,
          error: null,
          query: "",
          searchResults: null,
          sortKey: "name" as const,
          sortDir: 1 as const,
          selection: new Set<string>(),
          anchor: null,
        },
      ],
      activeTabId: "t1",
    },
  ];
  const json = serializeSession(panels);
  const restored = deserializeSession(json);
  assert.ok(restored);
  assert.strictEqual(restored.length, 1);
  assert.strictEqual(restored[0].id, "p1");
  assert.strictEqual(restored[0].tabs.length, 1);
  assert.deepStrictEqual(restored[0].tabs[0].history, ["/Users/test/Documents"]);
  assert.strictEqual(restored[0].tabs[0].histIdx, 0);
  assert.strictEqual(restored[0].tabs[0].sortKey, "name");
  assert.strictEqual(restored[0].tabs[0].sortDir, 1);
});

test("round-trip: две панели с несколькими вкладками", () => {
  const panels = [
    {
      id: "p1",
      tabs: [
        {
          id: "t1a",
          history: ["/home", "/home/docs"],
          histIdx: 1,
          listing: null,
          loading: false,
          error: null,
          query: "",
          searchResults: null,
          sortKey: "size" as const,
          sortDir: -1 as const,
          selection: new Set(["/home/docs/a.txt"]),
          anchor: "/home/docs/a.txt",
        },
        {
          id: "t1b",
          history: ["/tmp"],
          histIdx: 0,
          listing: null,
          loading: false,
          error: null,
          query: "",
          searchResults: null,
          sortKey: "date" as const,
          sortDir: 1 as const,
          selection: new Set(),
          anchor: null,
        },
      ],
      activeTabId: "t1b",
    },
    {
      id: "p2",
      tabs: [
        {
          id: "t2a",
          history: ["/Volumes/USB"],
          histIdx: 0,
          listing: null,
          loading: false,
          error: null,
          query: "",
          searchResults: null,
          sortKey: "name" as const,
          sortDir: 1 as const,
          selection: new Set(),
          anchor: null,
        },
      ],
      activeTabId: "t2a",
    },
  ];
  const json = serializeSession(panels);
  const restored = deserializeSession(json);
  assert.ok(restored);
  assert.strictEqual(restored.length, 2);
  
  // p1
  assert.strictEqual(restored[0].id, "p1");
  assert.strictEqual(restored[0].tabs.length, 2);
  assert.strictEqual(restored[0].activeTabId, "t1b");
  assert.deepStrictEqual(restored[0].tabs[0].history, ["/home", "/home/docs"]);
  assert.strictEqual(restored[0].tabs[0].histIdx, 1);
  assert.strictEqual(restored[0].tabs[0].sortKey, "size");
  assert.strictEqual(restored[0].tabs[0].sortDir, -1);
  assert.strictEqual(restored[0].tabs[0].selection.has("/home/docs/a.txt"), true);
  
  // p2
  assert.strictEqual(restored[1].id, "p2");
  assert.strictEqual(restored[1].tabs.length, 1);
  assert.deepStrictEqual(restored[1].tabs[0].history, ["/Volumes/USB"]);
});

test("битый JSON возвращает null", () => {
  assert.strictEqual(deserializeSession("{invalid}"), null);
  assert.strictEqual(deserializeSession(""), null);
  assert.strictEqual(deserializeSession("null"), null);
});

test("несуществующий каталог сохраняется как есть (load позже проверит)", () => {
  const panels = [
    {
      id: "p1",
      tabs: [
        {
          id: "t1",
          history: ["/nonexistent/path/that/will/fail"],
          histIdx: 0,
          listing: null,
          loading: false,
          error: null,
          query: "",
          searchResults: null,
          sortKey: "name" as const,
          sortDir: 1 as const,
          selection: new Set(),
          anchor: null,
        },
      ],
      activeTabId: "t1",
    },
  ];
  const json = serializeSession(panels);
  const restored = deserializeSession(json);
  assert.ok(restored);
  assert.strictEqual(restored[0].tabs[0].history[0], "/nonexistent/path/that/will/fail");
});

test("Set(selection) конвертируется в массив и обратно", () => {
  const sel = new Set(["/a/b.txt", "/c/d.pdf", "/e/f.png"]);
  const panels = [
    {
      id: "p1",
      tabs: [
        {
          id: "t1",
          history: ["/"],
          histIdx: 0,
          listing: null,
          loading: false,
          error: null,
          query: "",
          searchResults: null,
          sortKey: "name" as const,
          sortDir: 1 as const,
          selection: sel,
          anchor: "/a/b.txt",
        },
      ],
      activeTabId: "t1",
    },
  ];
  const json = serializeSession(panels);
  const restored = deserializeSession(json);
  assert.ok(restored);
  const backSel = restored[0].tabs[0].selection;
  assert.strictEqual(backSel.size, 3);
  assert.strictEqual(backSel.has("/a/b.txt"), true);
  assert.strictEqual(backSel.has("/c/d.pdf"), true);
  assert.strictEqual(backSel.has("/e/f.png"), true);
});