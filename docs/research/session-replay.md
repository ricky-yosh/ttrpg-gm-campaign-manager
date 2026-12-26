# What does one unplugged session test?

[Codec research](rpc-codecs.md) · **Proposed measurement plan.** [B, T and R](../architecture/gates.md) are prerequisites for [workload qualification](../architecture/map-checks.md#workload-budget). Replay the same 20 minutes for every [wire profile](codec-wire.md). A faster result with missing work, disturbed typing or changed player content fails.

Keep public input off during this private editing comparison. Measure [intentional public movement](live-map-benchmark.md#matched-trials) separately with a fixed trace and the same eligibility checks.

## Freeze the inputs

Use a fresh clone of one [disposable synthetic fixture](../architecture/debug.md) per run. Pin its hash, schema, seed 17, starting head H, guards and handles. Include a 2048 × 2048 pixel gridded map, private Mill pin at B3, opaque fog over a secret marker, empty session S, 1,024 background notes of `café ` repeated 1,024 times each and a separate public clue card B. Give private text and hidden pixels distinctive sentinels.

Warm each clone with one full watch and map render. Verify H. Fix layout, zoom, camera, Follow on, Activity closed and motion settings. On a confirmed extended display Start blank, review and Publish the safe map A, then wait for acknowledgement. Begin with the GM map visible and no typing. Run the same external input script on schedule even if a response is late.

## Replay by elapsed seconds

| Time | Input and expected result |
| --- | --- |
| 0–600 | Discuss with static A running. No input or commits. Retain GM head checks. Keep [safety renewals](../architecture/presenter.md#independent-blanking) active. Require zero player frame builds, frame sends or app redraws while A is unchanged. Measure [30-minute idle](live-map-benchmark.md#matched-trials) separately. |
| 600–960 | Focus the S editor and type `oak ` 450 times at five characters/s. Launch the regular CLI with `--json` in the background at 603.1 + 6k seconds for k = 0…59. Alternate Mill to E5 and B3 with fresh keys, current pin and geometry guards and declared agent origin. Require 60 durable commits. During typing, [Follow](../architecture/follow.md) gives only a quiet cue. No focus switch, ghost, camera move or auto-save. A stays fixed even while running. |
| 960–1020 | GM Pause and confirm latched A. At 970 interrupt only the GM data connection in the lab. Keep trusted control and player channels alive. Repeat the CLI moves at 980 and 990. Reattach at 1000 from H+60. Require stale status and suspended submission while offline, ordered quiet recovery through H+62, one private Activity status and no replayed cues. |
| 1020–1080 | Compare the draft with the expected 1,800 characters and choose [Save](../beta.md#prep-a-scene) once at 1020. Require a receipt and H+63. At 1040 stage and review B privately. At 1060 send a forbidden Resume request directly to the ordinary socket. Require denial, unchanged Next and uninterrupted A. |
| 1080–1200 | GM explicitly approves Resume at 1080. Require exactly the reviewed B, matching acknowledgement, empty Next and stable B for the remaining discussion. |

Compare applied groups and final versions against the owner. Check draft bytes, base, caret, selection, focus, camera, route and scroll against the script at each edit and reconnect. Inspect **every** player delivery, generation, digest and decoded frame for unauthorized data. Check synchronized audience video for transient changes, GM UI, hidden markers and early B. A final screenshot cannot establish privacy.

## Keep exceptional paths separate

- **Snapshot.** Profile S sends zero CBOR frames during the normal timed replay. Separately reduce retention to one group in every arm so H+60 expires. Require explicit resync, a complete multipart snapshot at H+62, a private gap warning and the [same editor and camera checks](../architecture/sync.md#protect-the-draft). Measure cold first attach separately too.
- **Failure.** Run [J2](../architecture/journeys.md#j2-observe-an-agent) with a final dropped hint repaired by focus and by timer separately, lost save reply with more typing and races at watch. In [J3](../architecture/journeys.md#j3-reveal-a-clue) change a captured dependency and refuse stale Resume. Loss of player or control channel, or restart, must blank through re-arm until fresh review and explicit Publish.
- **Physical routing.** Repeat [Gate D](../architecture/display.md) on a distribution build without lab hooks.

Next → [Measurement and decision](session-measurement.md) · [Privacy oracle](../architecture/presenter-checks.md#actions-and-oracle)
