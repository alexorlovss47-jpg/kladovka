# Kladovka 0.3.1 — honest errors, instant lists

A small release about the two things you never notice when they work: what an
error says, and how fast a screen comes back.

## What's in it

**Errors now speak your language.** The backend used to return ready-made
Russian sentences for known failures (a path that failed the safety check, a
GitHub request that went wrong, an app that can't be removed from inside
itself). Those are now machine codes (`path-unsafe`, `network`, `self-delete`,
…), and the interface translates them into whatever language you're using.
Unknown errors still show their raw text rather than a vague "something went
wrong".

**The Space screen remembers.** The "largest files" and "oldest files" lists
are cached on disk for ten minutes. Reopening the screen on the same folder is
instant instead of re-walking the tree — measured 17.7 ms cold vs 35 µs from
cache on a mid-sized folder, with the gap growing on big ones. Cached data is
never shown as fresh forever: after the TTL it is recomputed.

## Install / upgrade

1. Download `Kladovka_0.3.1_universal.dmg`, drag **Kladovka** into Applications
   (replace the old one).
2. First launch: right-click the app → **Open** (ad-hoc signature, no Developer
   ID), or clear quarantine:
   `xattr -dr com.apple.quarantine /Applications/Kladovka.app`

Requires macOS 12+ · Apple Silicon and Intel.
