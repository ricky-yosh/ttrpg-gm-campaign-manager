# How do we catch a leaked control or private report?

[Architecture](README.md) · **Acceptance procedures.** [The log](../../PROGRESS/log.md#beta-integration) separates targeted runs from outstanding cases. Use disposable fixtures on Linux and macOS. Record exact artifact hashes, setup manifest, commands, replies, expected and observed state. Keep test transcripts separate from support reports. Use isolated account state, record the [capture setting](diagnostics.md#bound-the-local-log) and enable capture for log checks.

## Disposable setup

- **J1-S.8** Check test-only help for seed and arm, then run [Debug seed](debug.md#disposable-setup) twice with seed 17. Extend the [clue fixture](presenter-checks.md#reproducible-trial) with 5,000 NPCs, 50 factions, 1,000 pins on another map and private notes. Compare the reopened graph, derived rosters and media to the manifest after mapping generated IDs. Try a supplied path, escaping link and another trial’s binding. Require rejection, an untouched outside sentinel and cleanup even after cancellation. If prebuilt copies are supported, reject a mismatched fixture hash before open.

## Release boundary

- **J2-S.6** On the test channel prove the request below spares an unrelated edit and the matching valid edit hits the fault once. Retry the same valid edit and require exactly one commit without a second hit. Disconnect the harness after arming, then repeat with an owner restart instead. After restart reject the stale binding before accepting a fresh harness connection. In each trial require the edit to succeed without a hit or inherited arm. On fresh copies, complete a valid handshake on the ordinary dev socket and the actual distribution owner. Send the same bytes directly. Require [method not found](https://github.com/microsoft/vscode-languageserver-node/blob/8d9149c9da02f719ed73de23a718e9e95cd9e4f5/jsonrpc/src/common/messages.ts#L41-L45) (`-32601`). Try the test launcher’s options, if any, on the ordinary CLI and distribution owner. Neither startup options nor a claimed role may enable Debug. Inspect the actual distribution package, linked components and build manifest against [every test-only exclusion](debug.md#one-named-fault), including the fault hook, model, `pkg/verify`, driver and any Tear host. Require no test controls in ordinary CLI help, schemas or discovery on either build.

  Compare rows, versions, head, journal, receipts, media and subscriber events before and after denial. With output disarmed, verify it remains disarmed. Use the [Mac check](display.md) for active Next and player deliveries. Require no change. Then the matching normal edit must succeed exactly once, exposing any silently armed fault.

```json
{"jsonrpc":"2.0","id":"d1","method":"debug.arm","params":{"fault":"save.before_commit","key":"k9"}}
```

## Save and restart

- **J1-S.9** On a fresh large copy, publish A, Pause and privately stage B via the [test GM](presenter-checks.md#test-channels). Arm the [one-shot failure](debug.md#one-named-fault). Submit a valid note edit with key k9 through the regular CLI. Require one hit, a typed rollback, unchanged committed snapshot and no receipt or change event. Drain every player delivery through failure and CLI export. Require held A, intact private Next and no extra frame or diagnostic bytes. Check [safety signals](presenter.md#independent-blanking) separately.

  After a complete log record, kill the owner. Require independent safety blanking, no automatic re-arm and no B. Export with the owner down, restart, export again and compare with the original failure. Fail on note, staged clue or map markers in any report or retained record. Reopen and verify the old state. Confirm k9 absent, retry once and require one commit without a second hit. Require blank output after restart and retry. Run the [generated small-fixture fault trial](presenter-checks.md#using-debug-for-setup) separately after E. Keep [ambiguous commit trials](journeys.md#j1-save-and-reopen) separate.

## Offline report

In `scripts/test.sh --smoke`, the [emitter check](../../tests/native/distribution.blood) opens a disposable future-format package with development and release owners. The release CLI must export both incidents with their original build numbers, including when a different number is present in the runtime environment.

With both builds, run the [cleanup control](../../tests/native/collection.blood) via `scripts/test.sh --trial collection`. Fail a directory sync after unlinking unused artwork and compare with an armed precommit rollback. Keep referenced assets and the paused frame intact. Require distinct outcomes, no revision or receipt, and identical plain text and decoded JSON offline and after restart. This uses a test-only lab owner and does not qualify the distribution fault below.

- **J2-S.7** Use the distribution build as an unprivileged user. Plant distinct markers in notes, unpublished material, filenames, map bytes and synthetic credentials. Identify the [package’s media destination](migration.md#format-and-compatibility) for that build and deny creation there on the disposable copy. Use the regular CLI for a [media-only replacement](rpc.md#proposed-map-tools) with a new digest on an unlinked private flat map. Keep dimensions and calibration fixed. Confirm authorization succeeded and the attempted install reached that denial. Require the same stable error kind in the RPC error, CLI result and local record, a confirmed media write failure, unchanged map, no receipt and a complete matching diagnostic record before stopping the owner. An empty log fails. Repeat on a fresh copy with a new RPC ID and locale and require the same error kind.

  With the owner down and no campaign selected, find diagnostics via help, list the incident and [export that incident](diagnostics.md#offline-export). Repeat with an upgraded CLI supporting that record version against the unchanged log. Require the original emitting build, platform, operation, phase, error kind and outcome in both reports. Compare each text preview with its decoded JSON. Inspect log files, listings, errors and reports against the allowed fields. Fail on any private marker, raw error, network attempt, implicit clipboard write or package access during export. Reject local times and incident references in issue text.

- **J2-S.8** Race two owners on separate packages past the [trial limits](diagnostics.md#bound-the-local-log). Check account-only access, the shared cap and oldest-first eviction. Restart with a torn record, unknown fields, an unrecognized error kind or invented outcome containing a private marker, an unsupported version and an expired entry. Require each damaged, unsupported or expired entry absent from listings and unavailable for export. Try a nonexistent reference too. Require valid retained reports, safe nonzero errors for unavailable selections and no substitution or arbitrary text in listing, output or errors. Repeat the failed replacement with an unwritable then full log volume. Require the same save error without raw fallback output. Restore media access. A valid save must still succeed and reopen with its receipt. With capture disabled on a fresh trial, the same failure must produce no stored incident.
  Export a valid synthetic record representing an unknown commit outcome under the [record schema](diagnostics.md#record-only-what-support-needs). Neither preview nor JSON may claim success or rollback. Reconcile actual writes by [receipt](save.md#failure-semantics) independently.

## Copy in the GM window

- **J2-S.9** For [deferred Mac qualification](matrix.md#q49), use a distribution build to preview the same failure as J2-S.7. Compare with the CLI text for that version and locale. Seed the clipboard before preview and require no write on preview or cancel. In a second run rotate out the record after preview. Explicit Copy must write exactly the frozen preview. Keep the GM draft and focus on return, require no upload and repeat the [physical privacy check](display.md) while running and paused. With a safe route require unchanged Next, Live and projector pixels. Separately disrupt routing with a preview or error visible. Require it hidden and [safety blanking](presenter.md#idle-and-reconnect), even during Pause.

Next → [Physical checks](display.md) · [Matrix](matrix.md#debug-and-diagnostics)
