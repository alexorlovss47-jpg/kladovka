# Kladovka 0.2.9 — the "Space" screen: an interactive map of your disk

The space map (0.2.7) lived inside a small modal. This release gives it a
home: a full **Space** screen with a real treemap, drill-down and actions.

## New

**"Space" screen.** A plaque under the disk list in the sidebar opens a
full-size view of what takes room in your home folder:

- **Treemap** — pure squarified algorithm (Bruls/Huizing/van Wijk), no new
  dependencies. Every tile is exactly proportional to the bytes it holds;
  folders and files are colored differently, and the leftover of many tiny
  files is collected into one grey "small stuff" tile instead of thousands of
  unreadable slivers.
- **Click to go deeper** — clicking a folder tile with children drills the map
  into it; breadcrumbs and an Up button bring you back.
- **Actions on a tile** — open the item, reveal it in Finder, or move it to the
  Trash, without leaving the map.
- **Biggest files** — the top 20 largest files under the current folder.
- **Old and large** — files bigger than 10 MB untouched for a year, oldest
  first: the classic "I remember this download from 2021" list.

Header chips show the folder size, file count, percent of the disk and free
space — computed by the fixed (0.2.8) disk math, matching `df`.

## Under the hood

- `src/treemap.ts` — the layout algorithm as a pure module: 7 new frontend
  tests assert area proportions, full coverage of the region, no overlaps and
  input immutability.
- New backend command `oldest_files` (with `oldest_large_files` in `search.rs`):
  one walk, age-first sort, 10 MB size floor so the list shows fat old files,
  not thousand-byte skeletons. 3 new Rust tests.
- The home-folder walk is expensive on machines with mounted cloud storage
  (18 s on the test Mac), so the file lists start with a debounce and cancel
  when you drill deeper; the treemap itself appears instantly from cache.

## Install / upgrade

1. Download `Kladovka_0.2.9_universal.dmg`, drag **Kladovka** into Applications
   (replace the old one).
2. First launch: right-click the app → **Open** (ad-hoc signature, no Developer
   ID), or clear quarantine: `xattr -dr com.apple.quarantine /Applications/Kladovka.app`

## Quality gate

Full check suite on this build: rust=239, frontend=89, tsc clean, a11y clean.
