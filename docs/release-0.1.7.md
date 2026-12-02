## Accessibility pass, part two

Finishes what 0.1.6 started: the two real problems left, plus the icons that were
lost along the way.

### The file list is now a real list

Rows were plain `<div>`s with a click handler. Keyboard users could move the
selection with the arrow keys (that is handled globally), but a screen reader
saw nothing at all — no list, no items, no selection. The container is now a
`role="list"` with a label and a single tab stop, each row is a `role="listitem"`
carrying `aria-selected`, and a focused row answers Enter (open) and Space
(select). The visual selection needed an explicit `[aria-selected="true"]` rule
because browsers paint `::selection` over a selected list item.

### The error bar can be closed by keyboard

`Panel` error banners only reacted to a mouse click, and Escape did not clear
them. It is a real `<button>` now — reachable with Tab, announced by a screen
reader, closable with Enter or Space.

### Back to the per-type icons in the Create menu

The New-file menu had been flattened into one generic line icon for every
template. The per-type emoji are back (📄 📝 🧩 📊 📘 📗 🐍 🦀 ⌨ 🌐), so Python
reads as a snake and Rust as a crab again. Two tests pin this down: every
template has its own icon and no two templates share one.

### Disk bar is no longer the AI gradient

Free-space bar went from blue→purple (`#3ea6ff` → `#7a3cf5`) to blue→dark blue.
The purple ramp is the default generated-UI palette.

### The audit gate is now part of `check.sh`

`./scripts/check.sh` runs the unslop detector with `--fail-on noticeable`, so a
regression of this class fails the build instead of needing a manual scan. The
detector went from 48 findings to 10, and those ten are `minor` by design:
uppercase tracked section labels, and a key-capture pulse that already honours
`prefers-reduced-motion`. False positives on modal backdrops are silenced at the
line with an `unslop-anything-ignore` comment, so the remaining output stays
honest rather than being switched off wholesale.

**Verified:** 140 Rust tests, 44 frontend tests, `tsc` clean, detector at
`--fail-on noticeable` exiting 0, and the interface checked on screen.

---

**Signature:** ad-hoc, not notarised. On first launch macOS will say the app is from an unidentified developer:

```
xattr -dr com.apple.quarantine /Applications/Kladovka.app
```

or right-click the app → Open.

**Requires:** macOS 11+ on Apple Silicon.
