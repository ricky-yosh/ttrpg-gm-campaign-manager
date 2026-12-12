# Native focused directory tab view positions (Linux)

This is the bounded E1/E2 directory slice of the native Rust migration. The
ordinary focused Characters, Sessions, Story threads, Locations, Factions
and Maps directory views have tab-scoped two-axis scroll handling; the item
catalog's own table and map camera remain independent. Record editors,
nonfocused directory positions, Search/Archive pagination, the creature
sub-editor, and other nested editor scroll surfaces are not qualified by
this slice.

The viewport is keyed by host generation, campaign identity, package path,
campaign revision, layout, pane, tab, directory, GM mode generation and mount
incarnation. Only actual direct/momentum scroll events are captured; initial
mount, programmatic focus/reveal/restore, layout and elastic return do not
author a new position. Offsets are bounded to finite logical points in the
actual scroll range. The viewport restores the accepted offsets on mount,
rather than sharing a pane-level offset across semantic tabs.

A 220ms quiet interval sends one exact workspace-only checkpoint through
the owned serial worker. Local input/scroll remains available during this
narrow write; only authoritative commands await the receipt. A subsequent
ordinary host operation preflushes the pending scoped view position before
changing navigation or focus. Stop clears player output immediately and does
not preflush a private directory position. The GM/Presenter mode change waits
for a pending directory checkpoint, and stale mount/mode/host/campaign/revision
callbacks cannot replace the current pending offset.

The checkpoint first obtains the complete authoritative workspace status,
clones the tab position changing only scrollX/Y, submits typed
`workspace.apply` / `setPosition`, and compares the complete raw expected
result and independent fresh readback. The core refreshes matching existing
semantic visits (including closed history) to the latest position without
adding a visit, changing the history index, mutating saved arrangements,
authoring campaign records or publishing Presenter content. Layout dirty
state is derived from the current working versus saved arrangement;
explicit Save Layout remains a separate confirmed action. Inconsistent or
uncertain acknowledged changes require explicit reconciliation, never
automatic retry. A state regression covers nonzero horizontal and vertical
metadata, preservation of unrelated filter/selection, stale revision/mount/mode
and callback rejection before worker dispatch, and a real core-derived
successful acknowledgement followed by rejected independent status query.

## Actual private Linux Rune/X11 acceptance

A fresh synthetic campaign has 36 private session listings and 36 private
character listings plus a public guide. An actual 1450×1150 GM window and
separate nonoverlapping player preview are hosted in private Xvfb, xfwm4,
D-Bus/AT-SPI and isolated temporary directories. The verifier uses real
wheel and pointer input, AT-SPI for initial actions, actual X11 screenshots,
exact method/action/acknowledgement audit, and fresh CLI readback. It checks:

- Separate saved working offsets: Sessions y=240, Characters y=480.
  The restored directory content crops compare exactly after tab switches,
  Back, Forward, GM/Presenter mode roundtrip, close/reopen and split/move.
- The directory viewport moves with the semantic tab, not with the pane.
  Closing/reopening preserves the latest position. Named layout Save requires
  explicit confirmation. Fresh independent CLI opens the package and checks
  both offsets and the exact matching saved/working arrangement.
- Exactly two `setPosition` actions among twelve deliberate workspace
  actions, each bracketed by matching raw status reads. No campaign Save or
  record edit. The public guide's held player image compares exactly
  (`AE=0`) before and after, then Stop closes the player window. Fresh CLI
  confirms the original committed campaign, stopped presentation and null Live.
- Horizontal position metadata is covered by the focused regression, but
  actual horizontal overflow is not claimed: these synthetic directory
  controls fit the viewport width. Elastic edge-return motion and changing
  viewport size are not claimed visually exact; this proof uses interior
  vertical offsets.

The verifier can be reproduced against the matching built native and v27
host with Linux system Python + Gio/GLib, Xvfb, xfwm4, xdotool and ImageMagick:

The aggregate runner invocation below is historical, matching this proof's
frozen registry. For current checkouts use the explicit profile and build hash
pins in [selected native regression batches](development.md#selected-native-regression-batches-linux).

```sh
CAMPAIGN_HOST=/path/to/campaign CAMPAIGN_NATIVE_BIN=/path/to/campaign-native \
  /usr/bin/python3 apps/campaign-native/scripts/verify-tab-view-positions-x11.py /tmp/tab-positions-proof
# Or use the synthetic regression runner:
python3 scripts/verify-native-regressions.py --case tab-view-positions \
  --host /path/to/campaign --native /path/to/campaign-native --evidence /tmp/tab-position-regression
```

This is an actual bounded synthetic Linux acceptance case, not full
screen-reader parity, physical monitor/Wayland/Windows/macOS acceptance,
or qualification of every GM record editor/window scroll surface.

## Recorded exact pair and screenshots

The selected regression runner passed in 21.99 seconds on native SHA-256
`cfa0ef967cb614487ca902c8427416d8eacf5ae742c95057986b1935f43d464d`
and host v27
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
Report: `/tmp/native-regression-tab-view-positions-final/report.json`, SHA-256
`93e3f970674530fc56fa745ab00f36bfdc7a995bb35913903d5f75da3af8cc9f`.
Measurement JSON SHA-256
`61b8fa78fc21d922673c8ae6fecffba1e4f3ec37e65dbdc882e6fb6479a5d081`.
Default/all-features native suites each passed 363 tests (+ one pre-existing
opt-in ignored), both strict Clippy, fmt and locked default build; root
all-features passed 299 (64 actual CLI journeys), strict Clippy and fmt.
Independent source review and screenshot-crop cross-check approved.

- [Scrolled Sessions directory](../apps/campaign-native/evidence/tab-position-sessions-scrolled.png)
- [Restored Characters after Back](../apps/campaign-native/evidence/tab-position-characters-back.png)
- [Sessions after GM/Presenter mode roundtrip](../apps/campaign-native/evidence/tab-position-after-mode-switch.png)
- [Scrolled Sessions moved to a split pane](../apps/campaign-native/evidence/tab-position-sessions-split.png)
- [Scrolled Sessions moved back](../apps/campaign-native/evidence/tab-position-sessions-moved.png)
- [Explicit Save Layout confirmation](../apps/campaign-native/evidence/tab-position-save-confirmation.png)
- [Unchanged separate held player window](../apps/campaign-native/evidence/tab-position-held-after.png)
