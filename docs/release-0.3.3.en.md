# Kladovka 0.3.3 — honest leftovers, honest changelog

Two changes, one of them small and one of them overdue.

## What's in it

**Leftovers now say what happens to them — in three states, not two.**
Until now a leftover had a single yes/no flag: "will it come back on the next
launch?". That flag lied in two cases, and both cases mattered. A protected
macOS container was marked "won't come back" — but the truth is stronger:
it can't be removed at all, not even with an administrator password. And a
cache directory sitting under system protection was marked "comes back",
which is a statement about the app's behaviour, not about whether the
deletion can happen.

So the flag became three states:

- **Comes back** — the app restores it on the next launch (caches, logs,
  preferences, cookies).
- **Won't come back** — you removed it, it's gone for good (application
  support, scripts, your own data).
- *(no separate label for protected items)* — for containers macOS protects,
  the removability label already says "protected by the system", and adding
  "can't be removed" next to it would just repeat itself in the same line.

Protected items are exactly where the old flag was wrong, so this is the
case that got fixed.

**The project now has a CHANGELOG.**
Every release from 0.1.0 to 0.3.2, written from the actual release notes and
commit history rather than from memory. Twenty-four releases, all of them
there — including the ones whose GitHub notes had been left empty.

The README also caught up: it still described the leftovers panel with a
single verdict and had stale test counts. It now spells out the three
independent axes — what is inside, whose it is, whether it can actually go —
and the counters match reality.

## Install / upgrade

1. Download `Kladovka_0.3.3_universal.dmg`, drag **Kladovka** into
   Applications (replace the old one).
2. First launch: right-click the app → **Open** (ad-hoc signature, no
   Developer ID), or clear quarantine:

   ```bash
   xattr -dr com.apple.quarantine /Applications/Kladovka.app
   ```

Or install with Homebrew — it clears the quarantine flag for you:

```bash
brew tap alexorlovss47-jpg/kladovka
brew install --cask kladovka
```

## Requirements

- macOS 11 Big Sur or later
- Universal build — runs natively on Apple Silicon and Intel
- MIT licensed, no telemetry. The only network call is an update check.

## Thanks

To everyone who reported a bug, and to the accessibility audit that turned
up real problems rather than cosmetic ones.
