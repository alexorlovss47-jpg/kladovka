import test from "node:test";
import assert from "node:assert/strict";
import { shouldShowOnboarding, dismissOnboarding, ONBOARDING_KEY } from "../src/onboarding.ts";

test("первый запуск показывает онбординг, после закрытия — нет", () => {
  const values = new Map<string, string>();
  const storage = {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => values.set(key, value),
  };

  assert.equal(shouldShowOnboarding(storage), true);
  dismissOnboarding(storage);
  assert.equal(values.get(ONBOARDING_KEY), "1");
  assert.equal(shouldShowOnboarding(storage), false);
});
