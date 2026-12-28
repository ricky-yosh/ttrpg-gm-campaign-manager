# Can the detached Mara draft survive a lost Save reply?

[Progress](README.md) · [J2-U.8](../docs/architecture/workspace-checks.md#editors) · [Single editor](save25.md)

**The owner committed once at 21. The other draft survived rewatch,
receipt lookup and an exact retry.** The GM explicitly rebased the
detached draft before a separate Save at 22.

## Repeat on Linux

Run `scripts/test.sh --trial gm-offscreen --case watch-sibling --case watch-save`
with matched dev and release from `849ba037` (release build 63790566).
The [driver](../tests/native/watch.blood) creates disposable synthetic
campaigns. The [hidden Rune probe](../tests/gm/sibling.blood) opens two
Mara editors, with Live paused and a different frame reviewed as Next.

1. Select the last character of `Side雪X` in the detached editor.
   Save `Main` in the primary. [Drop the real reply](../tests/gm/lost_ack.blood)
   and interrupt the subscription. Start composing `はる` before recovery.
2. Check the conflict, frozen draft, base, selection, focus and composition,
   then repeat the first request. Compare all 34 cached rows to owner
   snapshots at generation 2. Commit the composition as `春`. Refuse a
   premature Save. Compare, keep on version 21 and save `Side雪春`.
   Check two journal groups after reopening in release.
3. Return focus to the primary and begin a separate unsaved note.
   Check [Blank, fresh review and publication](../tests/gm/held.blood).
   Stop with the dirty-close prompt open, then cancel the close.

## Evidence and limits

On Debian 13 x86-64, Blood 0.0.25, `21822d6c` reached 22 then timed
out awaiting Review (`review-synced-blank-staged`). The fixture
left the side host focused on return.
See `gm-qual25/build/evidence/native/run-hRnPuDSW` and
`dec28/studio/sibling25-trace2.trace`. Keep the original deadline.

With paired host focus events and the separate note, `2801f012`
passed both cases in `run-aDd7KzxW`. Verified 1,533 input hashes, six
PNGs and 294 events. The driver passed 10 tests. Each receiver
reported only the two approved swaps. See `dec28/studio/sibling25-{run3,proof3,driver3}.log`.

**Linux text rendering failed.** At 640 × 680, Rune drew boxes for
`雪はる春` despite correct bytes and selection. The SDK’s
`pkg/ui/linux/text_linux.c:207` and `wgpu_linux.c:2362` choose one
fallback. Neither this host’s default nor DejaVu Sans or Noto Sans
covers those characters. Noto Sans CJK JP does, but Rune did not
select it. See `sibling25-fonts3.log` for font, SDK and frame hashes.

Repeat the same inputs and check each glyph and caret on Mac. Keep
[Activity replay](../docs/architecture/journeys.md#j2-live-comparisons)
from both contexts, Mac focus and physical output open.
