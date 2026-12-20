# Kladovka 0.2.8 — Space map: fixed disk sizes (bug fix)

0.2.7 shipped the Space map. A user ran it and saw *"Free on disk: 9.0 TB"* on a
256 GB Mac — a disk that does not exist. This release fixes exactly that.

## Fixed

**Disk totals in "Space map" were inflated 256× on APFS.** The size of the
volume was computed as `f_bsize × f_blocks` from `statvfs`. On APFS the kernel
reports `f_bsize` as a nominal 1 MiB, while blocks are actually counted in
4 KiB units (the real unit is `f_frsize`). Multiplying by the wrong field made
every volume look 256 times bigger: a 245 GB disk with 27 GB free showed up as
"62 TB total, 9 TB free". No external drive was involved — the numbers were
pure fiction.

Now the calculation uses `f_frsize` (with a fallback to `f_bsize` for rare
filesystems where `f_frsize` is zero). The sidebar disk list — which always
computed this correctly — and the Space map finally agree, and both match
`df`.

Note: the "Of disk" **percent** was never affected (the block size cancels out
in the ratio), which is why only the absolute sizes looked wrong.

## Under the hood

- `extras::statvfs_totals` — one-line fix, now `pub`, documented with the
  256× trap so it never comes back.
- New regression test `space_report_disk_totals_use_frsize`: compares the
  report's disk totals byte-for-byte against an independently computed
  `f_frsize`-based `statvfs`, and asserts the old `f_bsize` formula is *not*
  reproduced when the two fields differ.
- Users with a stale `space-report.json` cache (TTL ~10 minutes) get correct
  numbers automatically on the next refresh; **Recalculate** forces it.

## Install / upgrade

1. Download `Kladovka_0.2.8_universal.dmg`, drag **Kladovka** into Applications
   (replace the old one).
2. First launch: right-click the app → **Open** (ad-hoc signature, no Developer
   ID), or clear quarantine: `xattr -dr com.apple.quarantine /Applications/Kladovka.app`

## Quality gate

Full check suite on this build: rust=236, frontend=82, tsc clean, a11y clean.
Live verification on the reporting machine: Space map now shows
"228 GB total, 23 GB free" — exactly `df`.
