## Update notice

Kladovka now tells you when a newer release exists, instead of leaving you on an
old build until you happen to remember to look.

### What it does

On launch the app asks GitHub for the latest release. If that release is newer
than the running build, a bar appears above the file list: **"Version 0.1.8 is
available"**, with a **Download** button that opens the release page and a close
button. Dismiss it and it stays gone for the session. The Settings panel shows
the version you are running and carries a **Check for updates** button.

It is a notice, not an auto-updater. Nothing is downloaded or replaced behind
your back — you get the DMG and install it the way you always have.

### Why not full auto-update

Tauri's `tauri-plugin-updater` is the alternative: a signing keypair, a
`latest.json` in CI, and the app replacing its own bundle on quit. It works here
(the CI step already re-signs the bundle, which macOS requires even for ad-hoc
signing) but it is a much larger surface for a tool distributed as a GitHub DMG
to a handful of people. The notice gives most of the benefit with none of it.

### Details

- `latest_release` is a Rust command using `ureq`, so no extra HTTP stack lands
  in the bundle. No token is needed: 60 requests/hour per IP, and the check runs
  once per launch.
- Every network failure is silent — offline, GitHub down, rate-limited. A check
  that cannot run is not an error the user needs to see.
- Versions compare by numeric component, not as strings: `0.1.10` is newer than
  `0.1.9`, which string comparison gets backwards. Three Rust tests and three
  frontend tests pin this down.
- The version the notice compares against comes from `CARGO_PKG_VERSION`, so it
  cannot drift from the build that is actually running.
- The bar uses `role="status"`, so a screen reader announces it without stealing
  focus.

**Verified:** 143 Rust tests, 47 frontend tests, `tsc` clean, the a11y gate
passing, and the notice exercised end to end — built as 0.1.6, it correctly
offered 0.1.7.

---

**Signature:** ad-hoc, not notarised. On first launch macOS will say the app is from an unidentified developer:

```
xattr -dr com.apple.quarantine /Applications/Kladovka.app
```

or right-click the app → Open.

**Requires:** macOS 11+ on Apple Silicon.
