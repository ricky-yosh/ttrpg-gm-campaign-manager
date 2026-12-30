# How do I style a private GM control?

[Design references](README.md) · [Q58](../architecture/matrix.md#q58) · [Sea Glass hierarchy](../architecture/visuals.md)

**Start with the native behavior and give it a role in [gmstyle](../../pkg/gmstyle/theme.blood).** A GM should recognize the same action in a split, a detached window and a full document.

## Choose the control

Check the [locked SDK](../../package.lock) first. At Blood 0.0.28, [kit buttons](https://github.com/anomalyco/blood/blob/c3b7430d145ebedb7248e0b92a86780d14c8c211/pkg/ui/kit/button.blood), [tabs](https://github.com/anomalyco/blood/blob/c3b7430d145ebedb7248e0b92a86780d14c8c211/pkg/ui/kit/tabs.blood), cards, menus and dialogs take the stock Light or Dark theme. The host uses Light for native chrome. For custom ink, wrapping, draft identity and accessible names, the [thin wrappers](../../pkg/gmstyle/controls.blood) style the same [Rune primitives](https://github.com/anomalyco/blood/blob/c3b7430d145ebedb7248e0b92a86780d14c8c211/pkg/ui/view.blood).

| Purpose | Reuse |
| --- | --- |
| Choose or act | `action` for labeled commands. `target` for a single named hit area behind a decorative row. `Selected` and a text or edge cue mark the current choice. Reserve solid `Confirm` for the primary action. |
| Type or adjust | Preserve the native `TextField`, selection and composition. [Terrain](../../pkg/gmstyle/slider.blood) uses kit range math, native range semantics, pointer and keyboard input. |
| Navigate and inspect | One tab or icon target owns focus, activation and speech. Use [illustrated choices](../../pkg/gmstyle/illustrated.blood) for combined icon and text. Use the [kit tooltip timer](../../pkg/gmstyle/hint.blood) for named icon help. It cannot take input. |
| Separate surfaces | [Geometry](../../pkg/gmstyle/geometry.blood) owns dividers, cards, inspectors, menus, dialogs and tooltips. Flat groups need no shadow. A blocking layer owns input until dismissed. |

## Set the rhythm

- Choose `Tight`, `Related`, `Group`, `Inset`, `Section`, `Margin` or `Spread` for 4, 8, 12, 16, 24, 32 or 48 points. Hairlines, selection marks, optical icon insets and compact tab chrome can use smaller measures. Size the symbol from its hit area using the kit medium-button proportion.
- Use serif document titles (28–44 pt) and section headings (20–30), then sans reading text (16–20), fields (14) and compact commands (13). These are base sizes. Scale text and reflow by available pane width. Keep the same field IDs when columns fold.
- Use the shared radius or scope an exception to one full Rune ID. Preserve focus and hover, a distinct pressed state, a named reason for unavailable actions, explicit error text and pending feedback. High contrast removes floating shadows. Reduced motion snaps changes.

Run [native layout and contrast checks](../../pkg/gmstyle/inspect_tests.blood), then [compare the actual workflows](../architecture/verification.md#ui-completion). Styling must leave drafts, access, camera and approved player pixels alone.
