# Can a finished raster outlive its grant?

[Progress](README.md) · [J2-S.11](../docs/architecture/map-access.md#scoped-map-checks) · [Paint oracle](../docs/architecture/map-art-checks.md#stroke-oracle)

**The owner rejects a revoked result even for another caller with the same
grants.** The [owner loop](../pkg/runtime/owner.blood) serializes complete
requests. A page, part or inverse can run before or after revocation.
A terrain raster can still be computing while a revoke is handled. The
loop drops results for a dead connection. The [engine](../pkg/engine/terrain.blood)
also checks the principal when consuming the result.

## Check both orders

On Debian 13 x86-64 with Blood 0.0.25, run
`scripts/test.sh pkg/engine pkg/runtime`. In `ddaa28e8` all 72 standard
tests passed, with three existing lint advisories. The [two new tests](../pkg/engine/paint_revocation_tests.blood)
use disposable synthetic packages and real journals. See
`dec28/studio/paint-cut25-{wrap6,names6b}.log`. The two extended
workloads run separately under [integration](../tests/native/README.md).

- Capture a two-tile job and withdraw its connection and author. Complete
  the raster. Neither the old nor a new grantee may install the result.
  Compare rows, head, journal, receipts, both stacks and output.
- Let the new painter compute and commit it. Retry and read the receipt.
  Withdraw access before or after Undo. Require explicit denials for
  each retry and no extra write.
- Withdraw one of two uploaders before or after its final part. Remove its
  partial bytes and admission proof. The second caller must finish its
  own upload before importing the same digest once.

This deliberately offers a late result to the engine. It does not schedule
a real worker inside the IPC loop. Compare the separate ordinary CLI
checks for [pins and Undo](pin-revoke25.md), [pages and chunks](read-cut25.md)
and [placements](placement-cut25.md). Keep the full per-operation comparison,
Mac and projector checks open.

## Two uploaders

In [source-cut](../tests/native/source_cut.blood) A and B start the same
270,015-byte P6. Revoke A just before the final request delimiter or
after a completed transfer. Neither B’s incomplete transfer nor a new
socket with B’s own credentials may attach the bytes. Compare the head,
rows, stacks, receipt absence and Activity. Let B finish its own stream
and use the ordinary CLI to import from disk. Check identical retries,
changed input, one Activity entry per import and only lease traffic on
the paused display. Review Next again without publishing.

Run `scripts/test.sh --trial service --case source-cut` on the Linux
profiles above with `849ba037` dev and release (63790566). In `eb7fac43`
the driver matched two digests, revisions 2 and 3, and the saved rows
after cold reopen. Session Undo correctly ended. A full GM probe
distinguished an unused key from the two existing but inaccessible
[caller-bound receipts](../pkg/engine/scoped_reads.blood). The revoked
CLI could read neither. The original caller had checked both results
before revocation. No post-restart right to read them was granted.

`run-flrPgZg2` passed. Rechecked 183 inputs, six binaries, the driver,
391 events, 16 CLI calls and six paused leases. See
`dec28/studio/source-cut25-{case3,proof3,driver3}.log`. Keep
[transparent reimport](../docs/architecture/source-art.md#transparent-import-checks)
and [in-flight terrain](#revoke-a-moving-job) separate.

## Revoke a moving job

A [lab-only barrier](../tests/gm/raster_witness.blood) holds the
paint worker immediately after pickup. It emits a second marker after
the owner processes the result. The [staging script](../scripts/trial-probe.sh)
inserts those two points in a disposable copy. The ordinary CLI and
the normal owner dispatch and renderer are unchanged.

In [raster-cut](../tests/native/raster_cut.blood), revoke the first
caller after pickup. Its connection closes. The CLI reports
`write.uncertain` because it lost the response. The owner drops the
result. Confirm no receipt, new assets, rows, history or Activity
change. A different caller issues a fresh command. Check one revision,
one Undo entry, an identical retry and both tiles against the stroke
oracle. Revoke again and reopen with the uninstrumented lab owner.
No revoked caller may read the receipt. A stays paused and reviewed
B stays unchanged until Stop.

On Debian 13 x86-64, Blood 0.0.25 with build `63790566`,
`scripts/test.sh --trial service --case raster-cut` passed at
`40f441e0` in `WXeHXIUq`. After dropping an unused driver capability,
all 19 service cases passed at `bf358fef` in `J6bHIgpO`. Ten driver
checks passed. The second check bound 1,518 source files, seven
binaries, driver and 15,526 events. Recomputed both 131,082-byte
tiles independently at revision 8 and after restart. See
`dec28/studio/raster-cut25-{case1,check1,all2,check2,driver2}.log`.

Still open under [J1-M.13](../docs/architecture/map-art-checks.md#stroke-oracle)
are the full fault and limit comparisons. Repeat [J2-S.11](../docs/architecture/map-access.md#scoped-map-checks)
per operation with a visible Mac and player observer.

## Joined with media and private input

On the same Debian profiles, `d868d9b8` passed the eight
[media cases](overlap25.md#refuse-a-copy-and-retry) in `2AWylhes`.
`QLinO640` passed `gm-offscreen` cases [maximize](maximize25.md#marked-input),
[portrait-private](identity25.md#mounted-note-selection) and
[record-review](read-card25.md#lose-the-subscription). Checked
1,540 GM and 98 media source inputs. Both runs used the same driver
and matched its manifest against the snapshot. All ten driver tests passed.

The identical tree `e183a165` passed `service` cases `source-cut`
and `raster-cut` in `Ej5IltcK`. Matched 1,520 inputs, seven
binaries and driver. Rechecked all 898 events for order, both
cold revisions, exact new tile digests and held Presenter state.
See `dec28/studio/join-raster-input25-` logs `check1`, `bound1`,
`media-proof1` and `driver1`. Keep the [Linux glyph failure](maximize25.md#marked-input),
Mac and projector qualifications open.
