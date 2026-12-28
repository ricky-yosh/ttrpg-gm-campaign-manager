# What happens when the GM interrupts a Reveal?

[Progress](README.md) · [Q60](../docs/architecture/matrix.md#q60) · [J3-V.4–5](../docs/architecture/live-checks.md#ordering-and-loss)

**Pause restored the last publication. Blank hid it and kept the
session open.** Neither action released the held stroke.

## Repeat before release

Run the [mounted GM](../tests/native/README.md#live-trials). Use the
[four holds](reveal25.md#repeat-the-gesture) through frame 5 on the
synthetic bridge. Queue another point. Activate the mounted safety
button with Rune's accessibility action while the canvas still owns
pointer capture. Send the late Up before servicing the queue.

- `live-reveal-pause` must clear the queued point and return the hash
  and ACK of the original 4 × 4 frame 1. The hold allows Continue.
- `live-reveal-blank` must produce the black effect and ACK with frame
  0 and empty digest in the same generation. No Live image, Next,
  approval or Continue remains.

Check the fence through 5, the GM status and disabled Pause, usable
Blank and Stop, revision 2, no receipt and identical release reopen.
Compare [Escape](reveal25.md) and [restricted release](scope25.md).

## Evidence

Debian 13 x86-64, Blood 0.0.25, [paired binaries](joined25.md) with
offscreen Rune at 1180 × 760, 1×. Tree `70523189` passed 4/4 in
`gm-qual25/build/evidence/native/run-oHGJqjYV`. See
`dev-evidence/dec28/studio/held-safety25-{window1,confirm1}.log` for
266 source inputs, binary hashes, 779 events, 38 GM images and
exact receiver traffic including the final blank on Stop.

Keep [release ordering](../tests/native/fences.blood), [fresh
publication](../docs/architecture/presenter.md#serialized-transitions),
Mac input, VoiceOver and actual audience output separate. Activation
in the mounted Linux scene gives no physical input or display result.
