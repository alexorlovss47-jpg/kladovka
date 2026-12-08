# Kladovka 0.2.4 — Explaining cleanup

Before this release, uninstalling an app showed a bare list of paths: a checkbox, a path, a size. It was impossible to tell *what* was in there, when it was last touched, or whether it would come back on the next launch.

Now every leftover explains itself — before you agree to delete anything.

## What's new

**A verdict on every leftover** — three levels, each with a plain-language explanation:

| Badge | What it means |
|---|---|
| **Safe to remove** | Cache, logs, saved window state. It regenerates itself, nothing of value is lost. |
| **Remove with care** | Preferences, login items, cookies, HTTP sessions, WebKit data, app containers. A setting resets or you have to sign in again. |
| **Better leave it alone** | Vendor shared containers (other apps need them) and large Application Support folders — your documents may live in there. |

**Type of data** — "Cache", "Preferences", "App container", "Shared container", "HTTP sessions", "Login item" and more, each with its own icon.

**When it was touched** — "touched 25 days ago", "touched 1 year ago". For folders, the date comes from the newest item *inside* it, not from the folder's own timestamp.

**Will it come back?** — stated outright: "Will come back on next launch".

**Sorted by risk** — the dangerous stuff floats to the top: better-leave-it-alone first, then remove-with-care, then safe. Nothing to hunt for by eye.

## How to remove an app and its leftovers

1. Open the **Programs** section in the sidebar (type in the filter box to narrow the list).
2. Click the **⋯** button next to the app → **Move to Trash…**
3. The dialog shows every leftover with its verdict, type, size and date. Nothing is ticked at first — tick what you want gone and read the badges: the risky items are sorted to the top, so they are the ones to look at.
4. Press **Remove selected (N)**. Everything goes to the **Trash**, not straight to the void.
5. Press **Check all** / **Uncheck all** to flip the whole list at once. The trash button stays disabled while nothing is ticked.

Nothing is deleted without your confirmation, and the app itself is only removed if you confirm the dialog.

## Fixes

The uninstall flow was rewritten after real-world testing:

- **Uninstall no longer gets stuck when the app bundle is already gone.** Cleaning up leftovers used to abort with "not an app" and leave everything behind. Now a missing bundle is treated as "already removed" and the cleanup proceeds.
- **No more admin password prompts for leftovers.** Files that macOS lets you delete are deleted directly. A password is only requested for apps in `/Applications`, and never for app containers.
- **App containers are handled honestly.** macOS protects `~/Library/Containers/<bundle>` from *everyone* — Finder, `rm -rf`, even root. Kladovka says "protected by the system" and offers "Show in Finder" instead of pretending it can delete them.
- **Trash name collisions are fixed.** Moving an app to the Trash failed with "Directory not empty" when an older copy with the same name was already there. A unique name is now picked automatically.
- **Leftovers of other installed apps are left alone.** A leftover is matched against the apps actually installed on your machine, so uninstalling Chrome no longer takes Chrome Canary, Chrome for Testing or Safari web apps with it. If the list of installed apps can't be read, nothing is touched.
- **The disk is the source of truth.** After the privileged move, the actual filesystem state is verified — a leftover reported as deleted but still on disk is no longer shown as a success.
- **Big files get the same verdict as big folders.** A 500 MB database file in Application Support is now correctly flagged as "better leave it alone" instead of "safe".
- **Honest sizes.** Unreadable folders used to be reported as "0 B"; they now show "size unknown".
- **Two crash/layout fixes in the dialog.** A React hooks-order bug could kill the window to a blank black screen, and the action buttons could cover the last row of the list.

## Installation

Download the `.dmg`, drag Kladovka into Applications. The build is ad-hoc signed, so on first launch use right-click → **Open** (or run `xattr -dr com.apple.quarantine` on the app).

macOS 10.13 or later, Apple Silicon and Intel.
