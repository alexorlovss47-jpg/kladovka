# Kladovka 0.3.2 — knows whose leftovers these are

The screen that shows what an app left behind on your disk used to answer one
question: "is it safe to delete?". It now answers two more, and the answers
change what the app actually lets you do.

## What's in it

**Whose leftovers are these?** Every leftover now says whether it belongs to
the app you're removing, to one of its own helper processes, to *another
installed app*, or to nobody we could prove. That last case matters: if the
owner can't be established, Kladovka says so instead of guessing.

**Can this actually be removed?** A leftover that macOS protects (the
containermanagerd containers — Chrome, AI Chatbot, Disk Speed Test and
friends) can't be deleted even with an administrator password. Kladovka now
marks those as protected, and the checkbox is disabled for them, so the app
no longer promises a deletion that can't happen. "Check all" skips them too,
instead of failing on each one.

The list of installed apps is now cross-checked against LaunchServices, the
system's own registry, instead of only looking inside `/Applications`. That's
how a separate build living outside the Applications folder — a test build of
your browser, say — stops being mistaken for the browser's leftovers and
deleted along with it.

**Honest totals.** The "footprint" card now marks its total with "+ ?" when
some leftovers couldn't be measured, because macOS doesn't let you read inside
those containers. Previously the sum quietly counted them as zero and looked
exact.

**How long it's been sitting there.** The "last touched" line is now computed
by the backend, so the interface doesn't deal in raw timestamps.

## Install / upgrade

1. Download `Kladovka_0.3.2_universal.dmg`, drag **Kladovka** into Applications
   (replace the old one).
2. First launch: right-click the app → **Open** (ad-hoc signature, no Developer
   ID), or clear quarantine:
   `xattr -dr com.apple.quarantine /Applications/Kladovka.app`

Requires macOS 12+ · Apple Silicon and Intel.
