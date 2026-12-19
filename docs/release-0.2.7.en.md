# Kladovka 0.2.7 — Space map (backend)

0.2.6 taught you *what is in a folder*. 0.2.7 shows *what takes the space* —
a live map of any folder, so you can see where the gigabytes actually are
before deciding what to delete.

## What's new

**"Space map" (right-click any folder).** A new item in the context menu opens
a live breakdown of the folder:

- **Takes up** — the total size of the folder.
- **Of disk** — what percent of the whole disk this folder occupies.
- **Free on disk** — how much space is left on the volume.
- **Largest** — the top 8 nodes (folders and files) by size, with their share.
- **The tree** — every node down to two levels, each with a proportion bar.
  Click a folder to jump into it.

**Live, cancellable walk.** The map is computed on demand with a progress
counter ("Counting… · 1234") and a **Cancel** button — a long walk over a huge
folder never traps you. Progress events flow over the same channel as file
operations.

**Honest limits.** The walk is capped at 3000 nodes / depth 3. When the cap is
hit the dialog says *"the map is trimmed by the limit"* — never a silently
truncated total. Folders macOS refuses to read (permissions) are flagged
*"numbers are partial"*, not shown as zero.

**Cache with a button.** Results are cached per folder for ~10 minutes
(`space-report.json`, written atomically). Reopening shows cached numbers
instantly; **Recalculate** forces a live walk.

## Details worth knowing

- **One pass, no double counting.** Unlike the old per-child size helper (which
  re-walked every child), the space map walks the tree once and aggregates as
  it goes — each file is added to its ancestors exactly once.
- **Symlinks are not followed** — no loops, no double counting.
- **Depth limits both the walk and the tree:** at depth 1 the contents deeper
  than that are not read at all (and not counted) — the dialog reports what it
  measured.
- **Performance:** measured on real folders — the home directory walk completes
  in 146 ms (release build), ~/Documents in 97 ms. Well under the 60 s budget.
- **The cache is a separate file** from the 0.2.6 breakdown cache (`space.json`):
  the two record types are incompatible, and sharing one file would break the
  older cache on upgrade.

## Under the hood

- `extras::space_report(root, depth, hook)` — the single-pass walk and
  aggregation; `SpaceNode`/`SpaceReport` are what the UI receives.
- `space_cancel(op_id)` + a `CANCELS` registry — cooperative cancellation,
  checked in the progress hook.
- `space-report.json` — the cache (`SpaceReportEntry`, `#[serde(default)]` on
  new fields so an older cache still reads).
- Frontend: `SpaceMapModal.tsx`; `src/space.ts` holds the pure logic (flatten,
  top nodes, disk percent) with i18n ru/en parity tests.
- Tests: 9 new Rust tests (sums, depth, node limit, symlink cycles, cancel,
  cache TTL + force, broken cache, file-not-folder, disk totals) + 6 frontend
  tests.
