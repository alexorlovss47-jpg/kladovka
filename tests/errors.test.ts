/** Тесты разбора кодированных ошибок бэкенда (0.3.1). */
import assert from "node:assert/strict";
import { test } from "node:test";
import { parseBackendError, errText } from "../src/errors.ts";
import { dict } from "../src/i18n.ts";

test("parseBackendError reads kd_err JSON", () => {
  const e = '{"code":"path-unsafe","detail":"путь не прошёл проверку безопасности: /x"}';
  const { code, detail } = parseBackendError(e);
  assert.equal(code, "path-unsafe");
  assert.ok(detail.includes("/x"));
});

test("parseBackendError passes plain strings through", () => {
  const { code, detail } = parseBackendError("No such file or directory");
  assert.equal(code, null);
  assert.equal(detail, "No such file or directory");
});

test("parseBackendError ignores JSON without code", () => {
  const { code } = parseBackendError('{"foo":1}');
  assert.equal(code, null);
});

test("errText maps every known code to a translation (ru and en)", () => {
  const codes = [
    "no-sources", "path-unsafe", "path-outside-library", "self-delete",
    "not-an-app", "outside-app-dirs", "no-releases", "github-status", "network",
  ];
  for (const code of codes) {
    const e = JSON.stringify({ code, detail: "raw" });
    const ruText = errText(e, dict.ru);
    const enText = errText(e, dict.en);
    assert.notEqual(ruText, "raw", `ru missing translation for ${code}`);
    assert.notEqual(enText, "raw", `en missing translation for ${code}`);
    assert.notEqual(ruText, enText);
  }
});

test("errText falls back to detail for unknown codes", () => {
  const e = JSON.stringify({ code: "brand-new", detail: "сырое" });
  assert.equal(errText(e, dict.ru), "сырое");
});
