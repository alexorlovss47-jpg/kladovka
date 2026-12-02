## Accessibility pass

This release fixes real keyboard and screen-reader problems found by an audit, not cosmetic ones.

### Keyboard and focus

- **Visible focus ring.** Eight inputs had `outline: none` with nothing in its place, so keyboard users could not see where they were. A single `:focus-visible` rule now draws a 2px accent ring — for keyboard navigation only, so the mouse does not show it, the way macOS behaves.
- **Sortable column headers are buttons.** Name / Size / Modified were `<span onClick>`, unreachable by Tab. They are proper `<button>` elements with `aria-sort`, styled to look exactly as before.
- **Tabs are keyboard-operable.** Each tab now carries `role="tab"`, `tabIndex`, `aria-selected`, and answers Enter and Space.

### Screen readers

- **Seven labels were never connected to their inputs.** `ExtrasDialog` had `<label>` elements with no `htmlFor`, so a screen reader announced the fields as unlabelled. Each label now has a matching `id` on its input.
- **Search fields have accessible names.** The sidebar filter and the toolbar search carried only a `placeholder`, which disappears once you type. Both now have `aria-label`.

### Motion

- **System "Reduce Motion" is respected.** The key-capture pulse was the only animation in the interface and ignored the OS setting. A `prefers-reduced-motion` block now disables it and shortens every transition.

### Architecture diagram

`docs/screenshots/architecture.png` — the five layers (window, React UI, Rust core, op scheduler, disk layer) as a single diagram, replacing the need to read them out of prose.

---

**Signature:** ad-hoc, not notarised. On first launch macOS will say the app is from an unidentified developer:

```
xattr -dr com.apple.quarantine /Applications/Kladovka.app
```

or right-click the app → Open.

**Requires:** macOS 11+ on Apple Silicon.
