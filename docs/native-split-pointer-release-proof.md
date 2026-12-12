# Release-only native split resize

The exact optimized 10787c1 product's development-fixture workspace
regression revealed a real product defect. A deliberate single held
divider drag caused workspace.apply Resize 36 from revision 4 to 5
at the first 12-pixel movement (ratio .512987...), then Resize 37 at
ratio .5 and revision 6, still before the real mouse-up. The previous
150ms debounce treated pointer movement like keyboard adjustment and
could commit an intermediate preview, triggering an inert/remount and
rollback. This is distinct from a verifier timing failure.

The native workspace now retains an exact UI-only pointer claim
bound to the campaign, revision, layout, split identity, path,
accepted ratio, mode/host generation and measured extent. The
existing Rune separator geometry, stable keys, accessibility range
and keyboard/assistive step behavior remain. Explicit pointer Down,
Move and Up separate this preview from the existing keyboard
debounce. No Model pending resize is created while the pointer
is held; background serial work waits. A genuine qualified release
submits exactly one scoped Resize; Escape, blur, stale scope,
superseding work, Stop and no-op do not commit. The pointer preview
does not enter authoring or presentation snapshots.

The focused real Rune runtime regression uses an exact synthetic
host and distinguishes a legitimate nonfocused private comparison
read from an accepted workspace resize. The original test harness
misclassified the passive read, did not invalidate the render after
direct adoption, and briefly exceeded the default test stack after
moving a large receipt into a generic update closure. Each was
corrected without changing production logic, enlarging the stack,
or removing assertions; the final non-inlined receipt helper checks
exact ticket, classification, authoritative workspace diff, then
uses Rune's documented external invalidate mechanism. Independent
source review approved the production pointer scope and final
harness. The focused test passed, as did 652 native tests (zero
failures, two ignored), formatting, strict Clippy and both locked
default-off / development-fixture builds.

## Actual deliberately slow held gesture

The separately pinned feature fixture binary is
`0771f244d3efb15b14b61f317534554278842981d2ee8dc150c7d30f359d08d5`,
host
`a5e6dc61e44f3137d15c2e8b2532f61586dbbeba3e8d245ce3033dacd6375ea4`.
The early production build and later final test-harness build have
identical fixture binary hashes. The slow verifier performs actual
physical +12px and +60px divider movements, checks rendered geometry
while held, and deliberately waits at least 500ms after each movement.
It requires no workspace changes before a single qualified physical
release and retains the complete independent horizontal reopen,
workspace/draft/layout lifecycle, ordinary fresh reopen and physical
reorder journeys.

Independent audit of the early identical product pass verified both
distinct fixtures: actual divider x743, first held x755, final held x803;
hold durations approximately .521/.521 and .521/.537 seconds. The
entire closed wire prefix was identical (35 pairs) during each drag;
exactly one Resize 36 after release advanced revision 4→5, ratio
.5649350881576538, independently persisted in fresh raw workspace.
All 228 native request/ACK pairs were checked (43/141/16/28; only
two intentional dirty-layout rejections). The main private workspace
journey preserves dirty Cancel/Discard, Back/Forward, tab Close/Reopen,
vertical split, named Save/Save As, Keep Editing/Save layout decision,
sidebar state and reselect. Physical reorder persists [4,5,3],
active 3, complete raw campaign unchanged, stopped endpoint null.
Held Player screenshots remain identical and actual public trees lack
private data.

Evidence `/tmp/native-parity-split-resize-gesture-check/early-slow-held`;
report `961b85975a779f07c21a325d8c3ff1a9e1d16c4dfba36c2df29ae2ca98c18a12`;
horizontal held gesture `472afa030189156b9d411cec8c0257ef2d9d8f53f11d0d9431fa7c3d0b3a967e`;
main held gesture `62dc920b9575520617cacafcc62c452b940daf5152021017867e2189c648ea7e`;
horizontal wire `6bc6ecc1724d0a5d78031125d6909d8f5272ffd85a6277a6d00343e609faf4ee`;
main wire `3d8b5a971deda79a0d1fe3ad6eea8f4089a9d2dbcb9312160c6c32dcf38d605e`;
slow verifier `a35142a14c929ff39a87d6e6fd62acacac341b9506abb37f076efa17c0034090`.
The former failed product result remains retained. This is synthetic
Linux private X11 input/render evidence, not physical display qualification.

The final identical fixture rerun also passed and was independently
audited: both held previews moved exactly +12/+60px and held for
.522/.502 and .525/.521 seconds, with no request during either
quiet hold. Sole release Resize 37 (horizontal) and 36 (main)
each advanced revision 4→5 to the exact same persisted ratio.
The full 231 paired native receipts (44/143/16/28) included only
two intended dirty-layout rejections. Fresh raw workspace/campaign,
held Player output and exact physical reorder again passed.
Evidence `/tmp/native-parity-split-resize-gesture-check/slow-held`;
horizontal held `542a8b1bb02b3ada7ef70636a58c0507320145f7af15fa0f13c57c77e5b81055`;
main held `11d376289f81892470f61e212556c660306563fcf4827c9aa7bd527408079750`;
horizontal wire `65336ada816b67127efb69d869ad84c8ee607597b3bc83c5a4b0c0dbfe0c60ac`;
main wire `9f73b8b29760fa4a45bb98493c11bef4aa75c92c3272ced25f1982da13e01b1f`.
The headless locked workspace passed 332 tests, including 70 actual
CLI journeys, plus formatting and strict all-feature Clippy.

The separate exact default-off debug native
`82d92f0ec78f645646c698c14f244b29d261c6cac36634d538c467ce8298270b`
passed the existing actual keyboard split resize, min/max clamp, saved
workspace ratio after package reopen, and stopped Player journey.
Evidence `/tmp/native-parity-split-resize-gesture-check/keyboard`;
focus trace `3464a169e04881ae36b1238bbdf06b1f42de195c7cd3d85657469a6cad3e27fe`;
fresh readback `dccbfea420fd4d4d795f2231265bd2f5f64d2e717e71c1de1ab91941be3516b9`;
wire `e06e108d9b3e7a21195e822781082a94eecc4c519f3995690a1d82866e6581a4`.
The separate old v2 workspace verifier repeat passed its resize,
but later timed out waiting for a Reopen workspace request; it is
retained as a nonpassing historical result. The new actual slow
verifier independently passed all those full journey steps twice.

Independent keyboard audit verified the same accessible separator
reference remained enabled/focusable/focused through Right +.02,
Shift+Right +.10, Home minimum and End maximum, with no additional
writes at either boundary. Nine resize acknowledgements change only
the exact ratio and workspace revision; independent fresh workspace
matches apart from session-local revision reset. The older proxy
logs method/phase and workspace ACK, not request parameters/IDs.
This specific proof has stopped/blank output and no active Player
pixel or direct AT-SPI SetValue gesture; the active held-output
proofs above are separate.

## Settled Reopen admission in the full workspace journey

The old v2 repeat's Close was acknowledged (workspace revision 9→10,
exact Mira tab 3 and recently closed Ivo tab 4); the AT-SPI click on
enabled Reopen returned successfully, but no Reopen request reached
the host, and subsequent traffic was only heartbeat. It did not
establish an application reopen failure. The two full slow-held
runs above had already reopened the identical tab successfully.

The next verifier version preserves every slow-held and lifecycle
assertion and admits Reopen after observing a genuine new heartbeat
ACK plus the exact adopted checkpoint elapsed label, clean current
pane/tab and recently-closed identity, two stable enabled control
observations, focused GM window and closed unchanged wire. Within
the bounded cadence window it performs exactly one physical click,
never semantic replay.

The exact same fixture pair passed the full v4 journey independently
audited with 227 native pairs (43/140/16/28, two intentional
dirty-layout rejections). Natural heartbeat 80 was acknowledged at
68911ms (actual elapsed label 68 s); one physical Reopen admitted at
about .744 seconds, followed immediately by exact Reopen 81,
revision 10→11, tab 4 active and recent list empty. Both actual
slow-held drags remained mutation-free until sole release Resize
36, ratio .5649350881576538. All other workspace, raw campaign and
held Player privacy assertions again passed.

Evidence `/tmp/native-parity-split-workspace-v4-actual/evidence`;
report `2688546b35bcdd1d3e444b49dfecbe6f6af6716f50e59edd823411cb8339e425`;
Reopen admission `3ab75f648d404d69a17e642c3149d7e346c390f37b0ca634a8613d7082d9ee69`;
main wire `4cb3ba05b7fff8b17d03bd8dcb2f932680f519a073fdc9a8b4f2c288a3472849`;
verifier `b3746b906c065af5315a013bcddb42df2b1c4bccaa68d1358e08c4026841c32f`.
This is another distinct synthetic actual-input pass; the former
old-verifier failure remains retained.
