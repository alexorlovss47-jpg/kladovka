# Kladovka 0.2.6 — Explain what is in here

Until now Kladovka could explain an *app* — what it is, what it leaves behind,
whether it is safe to remove. But a folder was still a mystery: a name, a
modification date, and no idea what actually eats the space inside.

0.2.6 extends the same "explain before you act" idea to **any folder**.

## What's new

**"What is in here" (right-click any folder).** A new item in the context menu
opens a breakdown of the folder's contents:

- **Categories** — Documents, Media, Code & configs, Archives, Apps, Other.
  Each row shows the share of total space (percent + bar), the size and the
  file count, sorted largest first.
- **Largest files** — the top 5 files taking the most space, with their size
  and, for stale ones, when they were last touched. Click a file to jump to
  the folder where it lives.
- **Dead files** — files untouched for 90+ days (measured by modification
  time): how many and how much. If there are none, the card says so —
  "everything is alive".

**Honest numbers.** If part of the folder could not be read (macOS
permissions), the dialog says *"numbers are partial"* instead of pretending
the unreadable part is empty. An empty folder is reported as empty, not as
zero bytes of mystery.

**Cache with a button.** The breakdown is cached per folder
(`~/Library/Caches/com.kladovka.desktop/space.json`, written atomically).
Reopening the dialog shows cached numbers instantly; **Recalculate** forces a
live walk. The top-5 list is never cached — it goes stale along with the folder.

**Read-only by design.** Like the footprint card, this dialog explains; it
never deletes. Nothing here can hurt your files.

## Details worth knowing

- **Stale = 90+ days** by `mtime` (modification time). It is a proxy, not a
  perfect signal: a file you copied yesterday with an old mtime counts as
  stale. The dialog says what it measured.
- **Symlinks are not followed** — no infinite loops, no double counting.
  Directory links are counted as links, not walked into.
- **Limits:** 100k files / 20k directories / depth 64. Beyond the limits the
  dialog says "partial", never a truncated-looking total.
- **Performance:** measured on real folders — ~/Documents (2289 files) in
  97 ms, ~/Downloads (966 files, 2.4 GB) in 41 ms (release build).

## Under the hood

- `extras::kind_breakdown(root, stale_days)` — the walk and aggregation;
  `category_of(ext)` is a pure function (extension → category).
- `BreakdownEntry` — the cache record (`space.json`); new fields carry
  `#[serde(default)]` so an older cache file still reads.
- `folder_breakdown(path, stale_days?, force?)` — the Tauri command
  (spawn_blocking; the UI never blocks).
- Frontend: `FolderExplainModal.tsx`; `src/kindcats.ts` holds the pure logic
  (labels, icons, percentages, sorting) with i18n ru/en parity tests.
- Tests: 9 new Rust tests (categories, top-5, stale files, symlink cycles,
  unreadable dirs → incomplete, cache roundtrip + force, broken cache,
  file-not-folder, serde defaults) + 5 frontend tests; i18n parity covered.
