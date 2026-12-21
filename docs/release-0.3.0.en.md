# Kladovka 0.3.0 — explains before it deletes

This is the milestone release that ties three features together: Kladovka now
explains what it is about to remove, what an app leaves behind, and what takes
the space on your disk. Separately each was an improvement; together they are
the product's difference from Finder.

## What's in it

**0.2.4 — every leftover explains itself.** Uninstall leftovers carry a
verdict (Safe / Caution / Keep) with a plain-language reason, the kind of data
and when it was last touched, before you agree to anything.

**0.2.5 — app footprint.** The `⋯` button next to an app opens a card:
bundle size, leftovers in `~/Library`, and the total, measured on demand.

**0.2.6 — "What is in here".** Right-click any folder: categories (Docs,
Media, Code, Archives, Apps, Other) with shares, the top-5 largest files, and
dead files untouched for 90+ days. Honest numbers: unreadable parts are shown
as "partial", never as zero.

**0.2.7/0.2.8 — the space map, and fixed disk math.** A live map of any
folder. The 0.2.8 fix corrected APFS disk totals that were inflated 256×
(`f_frsize` vs `f_bsize`): what the app shows now matches `df`.

**0.2.9 — the "Space" screen.** The map gets a full screen: an interactive
treemap, drill-down with breadcrumbs, open / reveal / trash on a tile, the top
20 largest files, and old-and-large files (10 MB+, untouched for a year).

Also in this release: the README was brought up to date with all of the above,
and the Space map got its own screen instead of a modal.

## Install / upgrade

1. Download `Kladovka_0.3.0_universal.dmg`, drag **Kladovka** into Applications
   (replace the old one).
2. First launch: right-click the app → **Open** (ad-hoc signature, no Developer
   ID), or clear quarantine: `xattr -dr com.apple.quarantine /Applications/Kladovka.app`

Or with Homebrew: `brew tap alexorlovss47-jpg/kladovka && brew install --cask kladovka`

## Quality gate

Full check suite on this build: rust=239, frontend=89, tsc clean, a11y clean.
