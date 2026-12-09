# Native Linux accessibility baseline (AT-SPI / X11)

This is an **actual platform accessibility smoke test**, not the Rune
deterministic tree exporter. The verifier launches the native application in
its own Xvfb display, with a private D-Bus session and AT-SPI bus/registry,
private XDG runtime/cache/config/data directories, a window manager and a
software or hardware graphics driver. It enables accessibility only on the
private bus. It identifies the application's AT-SPI root by its exact process
ID rather than querying a user's desktop. All campaign records are synthetic.

Verified against native commit `223d007` (Linux debug executable SHA-256
`1242b6f40586ff5e25f581d473a363d05b003335f137a8d0f4d50ecbee63e9ea`) and
the real Rust host at `23c7e26` (SHA-256
`60b1556d0ddc605c1c8a72acab81bcc884f090765868226e72d7d17602178880`).

## Reproduce

The verifier needs system Python 3 with GI Gio/GLib bindings, D-Bus, the
AT-SPI bus launcher and registry, Xvfb, xfwm4, xdotool, xprop, and
ImageMagick `import`, plus an available graphics adapter. It does not
require Orca or pyatspi. These are test-environment tools, not distributed
application dependencies.

```sh
cargo build -p campaign-cli --locked
cargo build --manifest-path apps/campaign-native/Cargo.toml --locked
CAMPAIGN_HOST="$PWD/target/debug/campaign" \
  apps/campaign-native/scripts/verify-accessibility-x11.py /tmp/native-linux-a11y
```

For externally staged executables, set `CAMPAIGN_NATIVE_BIN`,
`CAMPAIGN_XVFB`, `CAMPAIGN_XDOTOOL`, and/or `CAMPAIGN_X11_WM`. The
tested cloud environment used a software Vulkan ICD. The script writes
raw observed AT-SPI per-window trees, synthetic screenshots, and the host
method/acknowledgement log to the chosen output directory. It never opens a
user's campaign or changes the user's accessibility preference.

## Actual AT-SPI acceptance results

- GM `New campaign name`: named entry, editable, enabled and focusable.
  `Package folder path`: named entry; the real AT-SPI
  `Component.GrabFocus` action is accepted, and a fresh AT-SPI StateSet
  reports Focused. Native keyboard typing fills the synthetic package path.
- GM `Close campaign` without a campaign, and `Apply private links` with a
  clean relationship draft: named buttons without Enabled/Sensitive state
  or an Action interface. The loaded relationship label is a named editable
  entry whose Text interface returns the exact synthetic private label.
- AT-SPI `Action.DoAction` actually opens the package, selects the NPC,
  opens the GM relationship panel, stages the saved NPC, plays the separate
  player window, and stops the presentation. Host acknowledgements and
  observed UI transitions verify these actions; they are not just metadata
  assertions.
- The real GM tree contains the synthetic campaign name, private note,
  relationship label and linked NPC identity in their appropriate views.
  The separate **Player preview** frame's complete descendant tree (ten
  nodes in this journey) contains public NPC name/description, public
  structural containers and labels only, without Editable state,
  EditableText or Action interfaces. It contains no GM private canaries,
  synthetic package path, or linked record IDs.
- Stop from the GM's AT-SPI action closes the actual X11 player window and
  removes its AT-SPI frame; the GM remains open with the saved stopped
  checkpoint. Exactly one Stop is acknowledged. No NPC update or campaign
  Save is issued by the journey. A fresh independent CLI process reopens the
  package, confirms unchanged private/public NPC fields and stopped/null Live.

Evidence:

- [Actual GM screenshot](../apps/campaign-native/evidence/native-a11y-gm.png)
- [Actual independent player screenshot](../apps/campaign-native/evidence/native-a11y-player.png)
- [Observed AT-SPI summary (synthetic, contains selected GM nodes and the complete player subtree)](../apps/campaign-native/evidence/native-a11y-summary.json)

## Remaining accessibility and platform work

The baseline is intentionally limited. The application's AT-SPI root has
both frames as siblings; local OS accessibility clients can inspect both,
as they can inspect the GM's desktop. This is per-window player-tree
separation, **not an OS security boundary**.

In this tested build the Presenter Play, Pause, Resume and Stop buttons are
named/actionable in the accessibility tree even before a campaign is open;
actual Presenter operations have their existing handler-side guards, but
their disabled-state semantics need improvement. The empty package-path
entry is Editable and focusable, yet its initial node omits the AT-SPI Text
and EditableText interfaces. Once focused, native keyboard typing works.
The relationship label's non-empty entry does expose both interfaces.
These observations are retained in the summary; they are not claimed fixed.

Later exact X11 recovery journeys reproduced the blank-field limitation for
multiple short and multiline inputs. They verify exact focused entry and
full text after input, but that does not repair the initially missing
interfaces. Read-only source audit of pinned Rune revision
`7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a` traced the behavior to
`crates/rune/src/a11y/text.rs`: a blank textbox emits no `Role::TextRun`
children when its visual line list is empty. The pinned AccessKit consumer
0.39.3 `src/text.rs` `supports_text_ranges` requires a TextRun; Linux AT-SPI
therefore omits Text/EditableText on that blank textbox. Rune's existing
Linux field-selection guard also avoids invalid empty TextRun endpoints.
An upstream or explicitly reviewed pinned Rune change is needed to expose
a valid zero-length range/geometry without fake content or invalid selection.
Application labels and placeholders alone cannot supply those interfaces.
No dependency override or synthetic placeholder text was introduced. This
remains an accessibility integration gate, alongside real assistive-tech
and physical IME testing.

This does not verify all controls' naming/disabled states, screen-reader
speech and announcements, keyboard-only navigation of all workspace/map
gestures, contrast, scaling, font enlargement, switch access, IME behavior
through assistive technology, Wayland, physical multi-monitor hardware,
or Windows/macOS accessibility adapters. Retain E5 as partial until those
appropriate release criteria are verified.
