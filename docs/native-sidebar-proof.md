# Native independent sidebar preferences and shared shell (Linux)

This milestone joins the v27 headless workspace contract to the native Rune
GM app. It does not change player output APIs, campaign records, named-layout
navigation semantics, or the player-window renderer.

- One mode-aware Hide/Show control at the left of the common top bar,
  with the current mode's Back/Forward beside it and the GM named-layout
  switcher. Global Search remains in the center and Presenter mode/status,
  elapsed time and playback controls are in the right group. At narrow sizes
  these groups can wrap; detailed legacy directory/layout controls remain
  available below (retirement of those redundant controls and full compact
  styling/directory placement are not claimed here).
- Each mode restores its exact independent sidebar width (200–400 logical
  points) and open/closed state; the GM preference belongs to its active named
  arrangement and affects that layout's working/saved disposition. Presenter
  saved cues never use the GM arrangement's sidebar preference. Width can be
  adjusted with accessible Narrower/Wider controls or by dragging the divider.
  Pointer motion is local only: a valid release submits one typed action;
  Escape, focus/capture cancellation, stale scope and Stop do not submit.
- Native accepts old absent Presenter preference as default open/256. On the
  first deliberate Presenter preference action, it validates the exact
  guarded action schema with `system.describe` and caches the result only in
  the owned host generation. An incompatible older host keeps the default,
  disables its preference controls after detection and receives no unknown
  mutation. GM actions remain available.
- Mutations are scoped to exact host/mode generation, campaign ID/revision,
  package path, workspace revision and active layout. Before each deliberate
  action, the worker checks raw `workspace.status`; the entire expected raw
  transition must equal both the acknowledgement and an independent fresh
  status before the UI adopts it. No implicit position flush, campaign
  authoring or Presenter mutation. Uncertain or inconsistent acknowledged
  results require reconciliation without retry. Dirty local drafts and
  incompatible modal/gesture state prevent dispatch.

## Reproduce

Linux system Python with Gio/GLib, Xvfb, xfwm4, xdotool and ImageMagick;
private synthetic campaign, private X display + D-Bus/AT-SPI, no system
profile changes. Build the matching core and native default binaries, then:

```sh
CAMPAIGN_HOST=/path/to/v27/campaign \
CAMPAIGN_NATIVE_BIN=/path/to/campaign-native \
/usr/bin/python3 apps/campaign-native/scripts/verify-sidebar-x11.py /tmp/sidebar-proof

CAMPAIGN_EXPECT_SIDEBAR=0 CAMPAIGN_HOST=/path/to/v26/campaign \
CAMPAIGN_NATIVE_BIN=/path/to/the/same/campaign-native \
/usr/bin/python3 apps/campaign-native/scripts/verify-sidebar-x11.py /tmp/sidebar-old-proof
```

The verifier checks actual UI actions through AT-SPI, actual X11 pointer
motion, screenshot pixels, method allowlist, response acknowledgement and
fresh real CLI readback. `CAMPAIGN_XVFB` and `CAMPAIGN_XDOTOOL` can point at
local tools if not on PATH. The exact recorded pair is native SHA-256
`32d2b7f004391353497c038d13af3f63488e1760494cf9ffaf46f8fd326351c9`,
core v27 `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`;
older real v26 core `bc504398a4a64ac68e2d3dfbe7c71c7f9806327472e00b448982ccb19cbd5713`.
Both runs exit zero on the same native binary. `/tmp/native-sidebar-final`
report SHA-256 `b201eb5fdcadb8080c157b8337e463bad721fb5a728c3911c3a2c6d68bae8f6a`;
`/tmp/native-sidebar-v26-final` report
`1e32c78795fb7243b46940ae2d83cc3bc63dc564a40182c20d478504af52a994`.

The actual 1600×1500 GM window measured Search center X=814.5 vs native window
center X=820 (within 5.5 points). A focused draft disables the sidebar and
mode control without writing; Discard restores admission. During held Pause,
GM Wider and real pointer preview move the divider, then release gives
exact widths 280/320; actual Escape cancels a −60 preview and restores 320.
GM hides then Presenter independently opens default; actual accessible
width change and pointer preview result in 232/300; Presenter hides;
GM restores hidden/320 and explicitly shows. Measured divider X coordinates
295→335, 335→275 (canceled), 247→315. Seven exact `workspace.apply` actions,
each bracketed with matching complete raw workspace status, no additional
write from the canceled gesture, no record/Presenter mutation beyond deliberate
Play/Pause/Stop and allowed independent elapsed heartbeat. Stop while a real
sidebar drag is active closes the actual player window; late release does not
write and the previous width returns. Actual nonblank player pixels held before
and after compare exactly (`AE=0`); public tree excludes synthetic private
campaign, notes, reference, IDs and package path. Explicit Close/Open restores
GM open/320 and Presenter closed/300 without player window; fresh CLI reads
same committed campaign/working+saved workspace histories and stopped/null
public endpoint with same paused public frames. The older actual v26 host
receives one capability query, no Presenter preference mutation, and one GM
sidebar action; fresh readback remains DB26.

## Actual screenshots

[GM width 320 and common shell](../apps/campaign-native/evidence/sidebar-gm-wide.png)

[Presenter width 300 independent of GM](../apps/campaign-native/evidence/sidebar-presenter-wide.png)

[Presenter hidden with held output](../apps/campaign-native/evidence/sidebar-presenter-hidden.png)

[GM restored after explicit Close/Open](../apps/campaign-native/evidence/sidebar-gm-reopened.png)

[Presenter closed sidebar restored without player output](../apps/campaign-native/evidence/sidebar-presenter-reopened.png)

[Separate held player window, public only](../apps/campaign-native/evidence/sidebar-held-after.png)

[Actual old v26 host default retained, controls disabled](../apps/campaign-native/evidence/sidebar-v26-default.png)

This proves the specified synthetic Linux X11 workflow and bounded AT-SPI
controls, not full screen-reader parity, physical projector/monitor routing,
Wayland, Windows/macOS, final packaging, or the whole regression matrix.
