# Kladovka 🦝

**A Finder alternative for macOS: a native file manager that shows real byte-level progress on every copy and move, lets you pause and resume any operation, and cancel mid-flight — no spinner with no percentage.**

**Easiest install (no Gatekeeper prompt):** `brew tap alexorlovss47-jpg/kladovka && brew install --cask kladovka`. Installing from the DMG instead needs one extra step on first launch — see [Install](#install) below.

Dual pane, tabs, multiple windows, breadcrumb paths, a duplicate finder, and safe delete to the macOS Trash.

Written in Tauri 2 + Rust + React — a few MB as a universal build (Apple Silicon and Intel), no Electron, no terminal. Free and open source (MIT), light and dark themes, RU and EN.

## Why

Finder is fine until you copy a hundred files and get a spinner with no percentage, no disk panel, no way to cancel mid-operation, and no real keyboard workflow. Kladovka does exactly that — and nothing it doesn't need.

## Screenshots

**Dark:**

![Kladovka dark theme](docs/screenshots/dark.png)

**Light (follows the system, overridable in Settings):**

![Kladovka light theme](docs/screenshots/light.png)

## Features

### File operations

- **Copy and move with real progress** — byte-level progress events; the UI never freezes on multi-gigabyte transfers
- **Pause and resume** — any operation can be paused and picked up again
- **Cancel mid-flight** — a Stop button on every operation, not just the queue
- **Operation queue** — see what is running, what is waiting, and what finished
- **Batch operations** — copy, move, rename, and delete any selection in one action
- **Safe delete** — everything goes to the **macOS Trash** (recoverable); hard delete is an explicit choice
- **Data-loss guards** — atomic copies through a temporary file, "copying into itself" detection, symlink and cycle handling
- **Concurrent-safe temp names** — the `.part` file carries op id, PID, and nanoseconds, so two windows can never clobber each other's in-flight copy

### Navigation

- **Dual pane** — classic two-panel layout, `F6` moves focus between them
- **Tabs** — `⌘T` new, `⌘W` close, `⌘⌥←/→` switch
- **Multiple windows** — `⌘N`, each with its own set of panes
- **History** — back and forward, like a browser
- **Breadcrumb path bar** — every segment is clickable
- **Sidebar** — Places (Home, Documents, Downloads, Desktop, Pictures, Projects) plus every mounted volume
- **Applications section** — collapsible list of all installed apps with real icons and versions; click to launch, right-click to open the removal dialog, `⋯` opens the footprint card (app size, leftovers in `~/Library`, total), with a name filter. `.app` bundles are also findable by the extension filter
- **Favourites** — star any folder; right-click the star to remove it
- **Disks and external drives** — all volumes from `/Volumes` with usage bars, free and total via `statvfs`
- **Symlink resolution** — following a link lands you in the real folder

### Preview

- **Preview pane** — `⌘I`, shows contents without opening anything
- **Images** — PNG, JPEG, GIF, WebP, including pixel dimensions
- **PDF** — rendered with page count
- **Text** — up to 512 KiB, with binary-file detection
- **Metadata** — size, modified date, kind, MIME
- **View modes** — detailed list, grid, and compact

### Search

- **One search, not two** — the caret inside the field reveals everything else
- **Search by name** — recursive through subfolders; `Enter` runs it, `Esc` clears it
- **Filter** — by extension, size, modified period, and kind
- **Duplicate finder** — byte-for-byte content comparison, not just matching names
- **Largest files** — top 50 by size in the current directory
- **Jump to result** — open the containing folder or reveal in Finder

### Archives

- **Create ZIP** — right-click a selection; the name comes from the first item (several items → `name-5.zip`)
- **Extract ZIP** — right-click an archive, unpacks into a sibling folder
- **Safe extraction** — path traversal and zip-bomb protection
- **Permissions preserved** — file modes carry into the archive

### Explaining before deleting

Every leftover is described along three independent axes, because "is it safe to delete?" is really three different questions:

- **Verdict — what's inside it.** Safe / Caution / Keep, with a plain-language reason, the kind of data, and the last-touched date.
- **Owner — whose is it.** The app you're removing, one of its own helper processes, *another installed app*, or unproven — in which case Kladovka says "owner unknown" instead of guessing. The installed-app list is cross-checked against LaunchServices, the system's own registry, so a separate build living outside `/Applications` (a test build of your browser, say) is no longer mistaken for the browser's leftovers.
- **Removability — can it actually go.** Removes right away / needs an administrator password / **protected by the system**. Protected containers cannot even be renamed by root, so their checkbox is disabled and "check all" skips them, rather than the app promising a deletion that can't happen.
- **And what happens after** — whether the app restores it on the next launch ("comes back"), whether it stays gone ("won't come back"), or whether it can't be removed at all.

- **App footprint card** — `⋯` next to an app: bundle size, leftovers in `~/Library`, total, measured on demand
- **"What is in here"** — right-click any folder: categories (Docs, Media, Code, Archives, Apps, Other) with shares, the top-5 largest files, and dead files untouched for 90+ days
- **Honest numbers** — unreadable parts are reported as "partial", never silently shown as zero; results are cached with a Recalculate button
- **Read-only by design** — these cards explain; they never delete
- **Honest ownership** — an unproven owner is reported as unknown, not guessed; an incomplete total is marked "+ ?", never silently shown as an exact number

### Extra tools

- **Batch rename** — `{n}` patterns, name and extension filters, preview before applying
- **Compare directories** — what was added, removed, and changed
- **Folder size** — recursive with progress
- **Space map** — a full screen with a treemap of your disk: drill down by clicking tiles, open / reveal / trash from the map, biggest files, and old-and-large files (10 MB+, untouched for a year)
- **Copy path** — straight to the clipboard
- **Create files** — txt, md, json, csv, py, rs, sh, html, plus **valid empty .docx / .xlsx** (real Office skeletons, not zero-byte files)
- **Create folders**
- **Uninstall apps cleanly** — see below

### Uninstalling apps

Right-click an app in the **Applications** sidebar section (or use the `⋯` button to open the footprint card first). Kladovka opens a confirmation dialog:

1. **The app bundle** — click **Move to Trash**. The `.app` goes to the macOS Trash, so it's recoverable — nothing is permanently deleted. Kladovka itself cannot be removed this way. `Esc` cancels.
2. **Leftovers** — Kladovka scans `~/Library` by the app's exact bundle id (Application Support, Application Scripts, Caches, Containers, Group Containers, Preferences, Logs, Saved Application State, LaunchAgents, Cookies, HTTPStorages, WebKit). It also recognizes team-prefixed variants (for example `XS85JU6YZ3.us.example.app`), human-readable names (for example `MacDroid`), subtargets such as `.widget` or `.extension`, and `group.*` containers. The panel lists candidates with sizes. Tick what to remove and click **Remove selected (n)** — those go to the Trash too. Matching is exact on the bundle id, so another app with a similar prefix is never touched; shared vendor folders are shown only if they carry this app's bundle id or a confirmed variant.
3. **One password prompt for the whole job** — when the app bundle is root-owned (common for system-installed apps in `/Applications`) and you have also checked leftovers, Kladovka removes the app and all checked items in a single grouped privileged operation. You should see one administrator password dialog, not one per item. Everything still goes to the **Trash** — there is no direct permanent delete.
4. **Protected containers** — some registered macOS app containers cannot even be renamed by root (`Operation not permitted`), including cases where the administrator password was accepted successfully. These are no longer a silent dead end: Kladovka keeps the app removal for everything it can move, shows a warning that N protected containers remain, and offers **Show in Finder** and **Continue without them**. Use Finder only if you want to inspect or remove those containers manually; there is no repeated password loop.

> **Touch ID note:** the current administrator flow uses macOS's standard password dialog. Even if Touch ID is configured for unlocking apps, this dialog may still ask for a password. Fingerprint support is not promised by this release.

The `⋯` button next to an app opens the footprint card; actual removal goes through the dialog above.

### Interface

- **Hand-drawn icon set** — 36 line icons at 24×24, 1.75 stroke, inheriting `currentColor` so they follow the theme (SF Symbols cannot be embedded in a webview for licensing reasons)
- **Light and dark theme** — follows the system, with a manual override in Settings
- **Russian and English** — auto-detected
- **Rubber-band selection** — drag with mouse or trackpad like in Finder; `⌘`/`⇧` add to the selection
- **Sortable columns** — click Name / Size / Modified, click again to reverse
- **Natural ordering** — `file2` sorts before `file10`
- **Folders always first**
- **Clean listings** — macOS `._*` companions, `System Volume Information`, `$RECYCLE.BIN`, `desktop.ini`, and `Thumbs.db` are hidden behind the *show hidden* toggle
- **Context menu** — open, reveal in Finder, copy, cut, paste, rename, trash, create archive, extract, favourite, new window
- **Drag and drop** — drop files from Finder into Kladovka to copy them in
- **Remappable shortcuts** — every action can be rebound, with conflict detection

## Keyboard shortcuts

Everything below is remappable in Settings (`⌘,` → Keys).

### Tabs and windows
| Action | Keys |
|---|---|
| New tab | `⌘T` |
| Close tab | `⌘W` |
| Next / previous tab | `⌘⌥→` / `⌘⌥←` |
| New window | `⌘N` |
| Dual pane | `⌘⇧D` |
| Focus other pane | `F6` |

### Navigation
| Action | Keys |
|---|---|
| Go up | `⌫` |
| Back / forward | `⌘←` / `⌘→` |
| Open | `Enter` |
| Refresh | `⌘R` |
| Search | `⌘F` |
| Advanced search | `⌘⇧F` |

### Files
| Action | Keys |
|---|---|
| Copy | `⌘C` |
| Cut | `⌘X` |
| Paste | `⌘V` |
| Rename | `F2` |
| Move to Trash | `⌘⌫` |
| Select all | `⌘A` |
| New folder | `⌘⇧N` |

### View
| Action | Keys |
|---|---|
| Show hidden files | `⌘⇧H` |
| Preview pane | `⌘I` |
| Extra tools | `⌘E` |
| Shortcut help | `?` |

## Tech

| Layer | Choice |
|---|---|
| Shell | Tauri 2 (Rust) |
| UI | React 19 + TypeScript + Vite |
| FS operations | `spawn_blocking` + progress events — the UI never blocks |
| State | atomic swaps, no UI-blocking locks |
| Trash | the `trash` crate (native macOS API; admin fallback for system-owned bundles) |
| Archives | the `zip` crate, Deflated, preserving permissions |
| Theme and language | system settings with manual override |

**Tests:** 260 Rust + 103 frontend. They cover the cases that used to cause data loss: symlinks, cycles, copying into itself, overwrite-on-create, and concurrent operations, plus `.icns` parsing, the Applications scanner, grouped app removal, privileged-output parsing, protected-container classification, leftover verdicts, footprint math, folder breakdown categories, treemap geometry, and ru/en i18n parity.

**Rust commands:** `list_dir`, `copy_paths`, `move_paths`, `pause_op`, `resume_op`, `cancel_op`, `remove_op`, `trash_paths`, `rename_path`, `create_dir`, `create_file`, `search_tree`, `advanced_search`, `largest_files`, `oldest_files`, `find_duplicates`, `create_archive`, `extract_archive`, `sniff_archive`, `plan_rename`, `apply_rename`, `compare_dirs`, `folder_size`, `folder_breakdown`, `space_report`, `preview_info`, `read_text_preview`, `disk_info`, `list_apps_command`, `app_footprint`, `uninstall_app`, `uninstall_app_group`, `find_app_leftovers`, `trash_leftovers`, `remove_app_group`, `reveal_path`, `open_path`, `new_window`, `latest_release`.

## Install

### Option 1: Homebrew (easiest, no Gatekeeper warning)

```bash
brew tap alexorlovss47-jpg/kladovka
brew install --cask kladovka
```

Homebrew clears the quarantine flag automatically — the app opens immediately with no warnings.

### Option 2: Download DMG manually

1. Grab the latest **DMG** from [Releases](https://github.com/alexorlovss47-jpg/kladovka/releases/latest)
2. Open the DMG and drag **Kladovka** into your **Applications** folder
3. Launch it for the first time:
   - **Right-click** Kladovka in Applications → **Open** → confirm by clicking **Open** again
   - macOS will show a warning about an unidentified developer — this is expected for unsigned apps

If you see **"Kladovka is damaged and can't be opened"** after dragging it to Applications, that's Gatekeeper blocking the unsigned build, not a broken download. Either:
- Right-click → Open (as above), or
- Run in Terminal: `xattr -dr com.apple.quarantine /Applications/Kladovka.app`

**Why this happens:** The app is ad-hoc signed but not notarized by Apple (notarization requires a paid Developer ID account). Once you approve it once, it launches normally every time.

Requires macOS 11 Big Sur or later. Universal build: runs natively on both Apple Silicon (arm64) and Intel (x86_64).

## Build from source

Requirements: macOS, [Rust](https://rustup.rs), [pnpm](https://pnpm.io).

```bash
pnpm install
pnpm tauri build        # → src-tauri/target/release/bundle/dmg/
```

For development:

```bash
pnpm tauri dev
```

Full check before committing (Rust + frontend + types):

```bash
./scripts/check.sh
```

### Releasing a new version

```bash
# 1. bump "version" in package.json, src-tauri/Cargo.toml, src-tauri/tauri.conf.json
# 2. commit and push
git tag vX.Y.Z && git push origin vX.Y.Z
```

Pushing a `v*` tag triggers [`.github/workflows/release.yml`](.github/workflows/release.yml), which builds a universal binary (arm64 + x86_64) on an Apple Silicon runner, re-signs the bundle, and publishes the DMG to GitHub Releases. It can also be run manually from the Actions tab.

## Project layout

```
src/                    React UI
  App.tsx               app assembly
  i18n.ts               Russian and English dictionaries
  components/           panes, toolbar, dialogs, Icon.tsx
  hooks/                panel state, operations, search
src-tauri/src/
  lib.rs                file commands, copy routines
  apps.rs               installed-app scan, Info.plist and .icns parsing
  ops.rs                operation queue, pause and cancel
  search.rs             search, duplicates, largest files
  extras.rs             archives, rename, comparison
  preview.rs            image, PDF, and text preview
```

## License

MIT — see [LICENSE](LICENSE).
