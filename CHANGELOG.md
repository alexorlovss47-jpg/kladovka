# Changelog

All notable changes to Kladovka are recorded here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Every release is published on GitHub with a universal DMG (Apple Silicon +
Intel), an ad-hoc signature, and English release notes. Install with Homebrew
to skip the Gatekeeper prompt:

```bash
brew tap alexorlovss47-jpg/kladovka
brew install --cask kladovka
```

## [0.3.3] — 2027-01-02

### Added

- **Share** — the macOS share sheet (AirDrop, Mail, Messages, …) for the
  selection, from the context menu and the action bar. The sheet opens next
  to the cursor.
- **Open With** — opens the selected file via the system dialog listing
  every installed app that handles the file type, like Finder.

### Fixed

- Share/Open With anchors: the sheet now appears at the click position on
  Retina displays (was flying to the top-left corner).

## [0.3.2] — 2026-12-27

### Added

- **Ownership model** — every leftover now says whose it is: the app being
  removed, one of its own helper processes, *another installed app*, or
  unproven. An unproven owner is reported as "owner unknown" rather than
  guessed.
- **Removability model** — a separate axis from the verdict: removes right
  away / needs an administrator password / **protected by the system**.
  Protected containers cannot be renamed even by root, so their checkbox is
  disabled and "check all" skips them.
- **LaunchServices cross-check** — the installed-app list is now merged with
  the system's own registry, so a separate build living outside
  `/Applications` (a browser test build, say) is no longer mistaken for the
  browser's leftovers.
- **`idle_days`** — the "last touched" line is computed by the backend, so
  the interface does not deal in raw timestamps.
- **Background warm-up** — the LaunchServices registry query runs on a
  background thread at startup (2.8 s once) instead of blocking the first
  click (2.9 s → 33 ms after warm-up).

### Fixed

- **Honest totals** — the footprint card marks its total with "+ ?" when some
  leftovers could not be measured, because macOS does not allow reading
  inside those containers. The sum used to count them as zero and look exact.
- **Fail-closed ownership** — if the installed-app list is incomplete,
  foreign leftovers are left alone rather than treated as the target app's.
- **Selection affordance** — "check all" now lives in the list header with a
  counter, protected rows are dimmed, and the footer says what will happen.

## [0.3.1] — 2026-12-23

### Added

- **Structured errors** — the backend returns a machine-readable code, the
  frontend translates it. Error messages now follow the interface language
  instead of arriving as backend English or Russian.
- **List caching** — the "Space" screen's file lists are cached on disk with
  a 600 s TTL. Cold lookup 17.7 ms → 35 µs on a hit.

## [0.3.0] — 2026-12-21

### Added

- **README refresh** — rewritten around the three features that set Kladovka
  apart from Finder: explaining cleanup, the app footprint card, and the
  space map.

This is the milestone release tying together explaining-before-deleting,
the app footprint card, and the space map.

## [0.2.9] — 2026-12-20

### Added

- **The "Space" screen** — a full-screen treemap of your disk, with
  drill-down by clicking tiles, breadcrumb navigation, and actions straight
  from the map (open / reveal / trash).
- **Biggest and oldest-large files** — the top files on the Space screen,
  with a threshold of 10 MB and a year untouched.

## [0.2.8] — 2026-12-20

### Fixed

- **Disk sizes were 256× too large** — the Space map used `f_bsize` (a
  nominal 1 MiB on APFS) instead of `f_frsize` (the real 4 KiB block size),
  so a 256 GB Mac reported "9.0 TB free". Occupancy percentages were
  unaffected.

## [0.2.7] — 2026-12-19

### Added

- **Space map backend** — a live map of any folder in a single traversal
  with aggregation, progress reporting and cancellation, cached with a
  10-minute TTL.

## [0.2.6] — 2026-12-19

### Added

- **"What is in here"** — right-click any folder to get a breakdown by type
  (documents, media, code, archives, apps, other) with shares, the five
  largest files, and files untouched for 90+ days.

## [0.2.5] — 2026-12-18

### Added

- **App footprint card** — before removing an app, see its bundle size and
  the trail it leaves in `~/Library`, measured on demand and cached.
- **Honest sizing** — "not measured" is shown as such, never as zero bytes.

## [0.2.4] — 2026-12-08

### Added

- **Every leftover explains itself** — a verdict (Safe / Caution / Keep) with
  a plain-language reason, the kind of data, and the last-touched date,
  before you agree to delete anything.

### Fixed

- **Empty black window** — a hook placed after an early return changed the
  hook count between renders and crashed the app. A lint test now hunts for
  this pattern across all components.
- **Buttons covering the last list row** — the list footer is a separate
  block, so the last leftover is no longer cut off.
- **Removal aborted when the app was already gone** — the bundle name is
  now checked first, so a missing bundle means "already removed", not a
  refusal.
- **Name collision in the Trash** — a fresh app with the same name as an old
  one in the Trash now gets a unique name instead of failing.

## [0.2.3] — 2026-12-06

### Added

- **One grouped password prompt** — removing an app and its checked leftovers
  asks for the administrator password once, not once per item.
- **Wider leftover detection** — team-prefixed bundle ids, human-readable
  names, subtargets (`.widget`, `.extension`) and group containers.
- **Honest handling of protected containers** — macOS containers that cannot
  be removed are reported as such, with "Show in Finder" and "Continue
  without them" instead of a password loop.

## [0.2.2] — 2026-12-06

### Fixed

- **Endless password prompts** — "operation not permitted" on Apple group
  containers was misread as a permissions problem and sent into the admin
  fallback. Only real "permission denied" triggers it now.
- **Leftover selection no longer resets after a successful cleanup.**

## [0.2.1] — 2026-12-06

### Added

- **App removal from the Programs list** — right-click an app to move it to
  the Trash, with a preview of its leftovers and an administrator fallback
  for system apps. Kladovka itself is protected from removal.

## [0.2.0] — 2026-12-04

### Added

- **First-launch quick start** — a welcome dialog pointing at `F6`, `Space`,
  `⌘F` and the operations queue. Shown once and remembered.
- **Clearer update banner** — shows the current and the latest version, and
  explains that installing means downloading the DMG and restarting.

## [0.1.10] — 2026-12-02

### Added

- **Homebrew tap** — `brew tap alexorlovss47-jpg/kladovka && brew install
  --cask kladovka`. Homebrew clears the quarantine flag, so the app opens
  with no Gatekeeper prompt.

## [0.1.9] — 2026-12-02

### Added

- **Onboarding on first launch** — quick-start dialog with the essential
  shortcuts.
- **macOS 11 declared as the minimum** (not 10.13).

## [0.1.8] — 2026-12-02

### Added

- **Update notice** — the app checks GitHub for a newer release on launch
  and shows a banner instead of leaving you on an old build.

## [0.1.7] — 2026-12-02

### Added

- **The file list is now a real list** — `role="list"` with `role="listitem"`
  rows carrying `aria-selected`, so a screen reader finally sees the list,
  the items and the selection.
- **Keyboard-dismissable error bar** and restored per-type icons.

## [0.1.6] — 2026-12-02

### Added

- **Accessibility pass** — real keyboard and screen-reader fixes found by an
  audit, not cosmetic ones.

## [0.1.5] — 2026-11-30

### Added

- **Programs section in the sidebar** — every installed app from
  `/Applications` and `~/Applications` with its real icon and version; click
  to launch, right-click to reveal in Finder, with a name filter.
- **Icons read straight from the bundle's `.icns`** (no external processes),
  cached, including App Store iOS wrappers.
- **Extension filter finds `.app` bundles** in both quick and advanced
  search.

## [0.1.4] — 2026-11-29

### Added

- **ZIP archives** — create and extract from the context menu, with path
  traversal and zip-bomb protection.
- **Rubber-band selection** — drag across rows to select a range, like
  Finder.
- **One search field instead of two** — the quick filter and the deep search
  merged into a single field with a mode picker.
- **Custom line icon set** — 36 hand-drawn 24×24 SVG icons, replacing emoji
  and text glyphs, following the theme color.
- **New app icon** — a raccoon in a crate, rebuilt with a correct `.icns`
  slot table.

### Fixed

- **Selection lost after a rubber-band drag** — the trailing click event
  cleared the selection that had just been made.

## [0.1.3] — 2026-11-28

### Added

- **Sound feedback** for navigation, copy, move, rename and errors.
- **Keyboard shortcuts and multi-select hints.**

## [0.1.2] — 2026-11-27

### Added

- **Light and dark themes**, following the system by default with a manual
  override.
- **macOS metadata companions and Windows junk hidden** from listings.

## [0.1.1] — 2026-11-26

### Fixed

- **External drives missing from the disk sidebar** — volumes from
  `/Volumes` are now listed with their usage bars.

## [0.1.0] — 2026-11-26

First release of Kladovka — a fast file manager for macOS.

- Dual pane, tabs, multiple windows, breadcrumb paths
- Copy and move with real byte-level progress, pause and resume, cancel
  mid-flight, and an operation queue
- Preview pane for images, PDF and text
- Search, duplicate finder, archive tools, batch rename
- Ad-hoc signed, not notarized: right-click → Open on first launch

Apple Silicon (arm64) only in this release; Intel came later.

[Unreleased]: https://github.com/alexorlovss47-jpg/kladovka/compare/v0.3.2...HEAD
[0.3.2]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.3.2
[0.3.1]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.3.1
[0.3.0]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.3.0
[0.2.9]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.2.9
[0.2.8]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.2.8
[0.2.7]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.2.7
[0.2.6]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.2.6
[0.2.5]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.2.5
[0.2.4]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.2.4
[0.2.3]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.2.3
[0.2.2]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.2.2
[0.2.1]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.2.1
[0.2.0]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.2.0
[0.1.10]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.1.10
[0.1.9]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.1.9
[0.1.8]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.1.8
[0.1.7]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.1.7
[0.1.6]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.1.6
[0.1.5]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.1.5
[0.1.4]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.1.4
[0.1.3]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.1.3
[0.1.2]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.1.2
[0.1.1]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.1.1
[0.1.0]: https://github.com/alexorlovss47-jpg/kladovka/releases/tag/v0.1.0
