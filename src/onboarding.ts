export const ONBOARDING_KEY = "kladovka-onboarding-seen";

export function shouldShowOnboarding(storage: Pick<Storage, "getItem">): boolean {
  return storage.getItem(ONBOARDING_KEY) !== "1";
}

export function dismissOnboarding(storage: Pick<Storage, "setItem">): void {
  storage.setItem(ONBOARDING_KEY, "1");
}
