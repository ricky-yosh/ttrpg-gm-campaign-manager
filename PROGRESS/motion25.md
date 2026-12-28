# Which Live inputs reached the receiver?

[Progress](README.md) · [Q60](../docs/architecture/matrix.md#q60) · [Motion checks](../docs/architecture/live-checks.md#approved-motion)

**The Linux receiver applied both held positions before release.**
The [mounted GM](../tests/gm/gesture.blood) reviewed the starting plane
and the permitted exposure, then explicitly published Move for one
token. No reveal was allowed. The [driver](../tests/native/gesture_window.blood)
waited for each observation before sending more input.

## Compare the paths

- Start with the public token at (0, 0) on a 4 × 4 synthetic bridge.
  Two separate holds at x = 1 and 2 produced distinct token and ruler
  pixels. Each complete plane and ACK matched. Both holds left the
  revision at 2 and the saved rows, Activity and Undo stack untouched.
- Release at x = 3 with a duplicate pointer Up before the first reply.
  Expect one settled frame 4 without the ruler, one token move at 3,
  one Activity group, one journal entry and one Undo unit. The original
  [GM data link](../tests/gm/gesture_receipt.blood) confirmed the matching
  receipt. The ordinary caller was denied.
- Escape instead. The cancellation fence covered both samples. The
  receiver restored the original RGB hash. No commit or receipt.
- Both paths ended with Stop, blank output and a private Map that gained
  the session strip's height. A fresh release owner reopened the same
  content and Activity with empty reversal stacks.

## Inspect the evidence

Run [gm-offscreen](../tests/native/README.md#private-editing-on-linux)
on Debian 13 x86-64 with Blood 0.0.25 and [paired profiles](joined25.md).
Tree `aa3ebf9d` passed 6/6 in `gm-upgrade/build/evidence/native/run-FqN3kddH`.
See `dev-evidence/dec28/studio/live25-{mounted3,confirm1}.log` for 243
source hashes, six binaries and driver, 710 events and 24 observations
per Live case. Earlier Stop checks wrongly expected a switch to Presenter
and then an unchanged viewport height.

Compare [UX-73/74](../docs/design/ux-live.md#ux73) with
`visual/sheets/live25-first-held.jpg` under the same evidence root.
That first capture showed distance only on the strip.

## Held ruler

The [combined run](reconnect25.md#combined-run) at `98971a05` added the
nearby readout. See `visual/sheets/holds25-ruler{,-delta}.jpg` for UX-73
and the earlier strip-only view at `a9ee388e`.
At 1180 × 760 the [private ruler](../pkg/gmmap/ruler.blood)
and label track the ghost. Changes on the 610 × 610 canvas were confined
to the line and tag during holds, with no difference at publication
or settlement. The four Move and three Escape planes on the player wire
matched byte for byte (`studio/holds25-pixels1.log`). The small raster
tests player geometry without a public numeric label. Independent
review confirmed the nearby readout and the visible original token.
The synthetic bridge cannot establish the hierarchy over full artwork.

Keep [lost-reply reconciliation](release25.md), protocol duplicates, progressive fog,
mid-gesture fences, larger artwork, Mac input, VoiceOver and actual
[projector observations](../docs/architecture/display.md#live-map-checks)
separate from this result.
