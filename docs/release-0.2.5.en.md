# Kladovka 0.2.5 — App footprint

Until now the Programs list told you nothing about an app except its name: not how much space the bundle takes, not how much it leaves behind in `~/Library`. The leftovers only became visible *after* you started uninstalling it.

Now you can look before you leap.

## What's new

**"Details" card (⋯ in the Programs list).** Click the ⋯ button next to an app — a card opens with:

- **App size** — the size of the `.app` bundle.
- **Leftovers in ~/Library** — how many items, how much space in total.
- **Total occupied** — bundle + leftovers.
- **The leftovers themselves** — each with the verdict, type and date from 0.2.4: *Safe to remove*, *Remove with care*, *Better leave it alone*. Read-only: no checkboxes, nothing is ticked, nothing can be deleted from here.
- **Protected files warning** — if the app has macOS-protected containers, the card says so up front: those cannot be removed even with an administrator password.

**Size in the sidebar.** Once an app has been measured, its size appears next to the name in the Programs list. Apps that have never been measured show nothing — never a fake "0 B".

**Honest numbers.** "Not measured yet" is not "0 bytes". If the size was never computed, the card says *not measured yet*, not zero. Measuring happens on demand (when you open the card), not at startup — the app list stays fast.

**Lazy measurement with a cache.** Opening the card measures live and writes the result into `~/Library/Caches/com.kladovka.desktop/app-sizes.json` (written atomically — a crash cannot leave a half-written file). The sidebar picks sizes up from that cache on the next launch. The cache survives upgrades: unknown fields in an older file are ignored.

**Uninstall is still the same flow.** The card's **Move to Trash** button opens the existing uninstall dialog: the app plus checked leftovers in one request, one administrator prompt at most, protected containers handled honestly. Nothing about the deletion path changed.

**Reveal in Finder moved.** The ⋯ button used to mean "Reveal in Finder" — it now opens the Details card. **Reveal in Finder** is now a button inside the card, with the app named in it.

## Details worth knowing

- **Where sizes are counted:** `.app` bundles only from `/Applications` and `~/Applications`, as with the rest of the Programs section.
- **What counts as a leftover:** the same roots and matching rules as 0.2.4 (bundle id, team-prefixed group containers, app name in Application Support, helper suffixes).
- **When the size is wrong/unknown:** if a bundle could not be read (permissions, missing), the card shows *not measured yet* instead of a made-up number.
- **Performance:** the sidebar list itself was not slowed down — `list_apps` still completes in ~0.2 s on 122 apps (release build, measured). The expensive part is only the bundle walk, which happens on demand.

## Under the hood

- `apps::app_footprint` — live computation of bundle size and leftovers; also writes the cache.
- `AppSizeEntry` — the cache record: path, bytes, leftover bytes/count, protected flag, timestamp.
- `AppFootprint` — what the card receives: bundle size, leftover summary, protected flag, leftover list.
- Frontend: `AppFootprintModal.tsx`; `LeftoversPanel` grew a `readOnly` mode (no checkboxes, no remove button); the sidebar shows cached sizes and a "⋯ → Details" button.
- Tests: Rust unit tests for the cache (atomic write, broken cache tolerated, unknown fields ignored, "missing bundle ≠ 0 bytes", footprint counts leftovers, protected containers flagged); i18n parity test covers the new keys.
