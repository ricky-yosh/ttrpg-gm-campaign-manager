# Restore one exact private historical Session Places visit note

This bounded GM-only crash-recovery route restores one existing visit's
unapplied literal note into the ordinary Session Places edit form. An automatic
snapshot is not Save, and explicit Restore is not Apply. The recorded historical
place, visit identity, accepted Session record, related records, and all opaque
note siblings remain untouched until the ordinary guarded authoring workflow
is deliberately confirmed.

The typed envelope captures the exact source campaign ID, Session and visit
IDs, captured revision, SHA-256 of the complete accepted raw Session, accepted
literal baseline and exact replacement. It is admitted only for one dirty
existing-visit note with unchanged historical place/source, no pending or other
form/record draft, no nonempty search or note/search IME preedit, and a bounded
literal. Other/mixed/new forms continue to use generic recovery review rather
than silently lose state. The ordinary one-unsaved-draft guard is retained.

The first isolated synthetic actual attempt established the exact source
checkpoint and its successful ACK, but a verifier filename typo (singular
`place` vs plural `places`) prevented the read-only checkpoint assertion from
observing that wire. Further source review found a separate real product
provenance bug: the original source campaign ID in the retained envelope was
compared to the *fresh detached campaign ID* allocated by Recovery Restore.
Those identities must differ. The correction carries the **verified original
source ID from the inspected RecoverySummary** through worker/adoption as
separate internal provenance, alongside the captured revision and exact
retained fields. It does not rewrite or trust arbitrary envelope IDs. The
current detached editor/workspace scope remains checked independently against
the fresh accepted campaign; consume/discard/rollback preserve or clear all
review provenance together. Unit tests explicitly exercise distinct source A
and detached B, wrong-source rejection, exact accepted record and subsequent
local capture branded B. Test-only fixture initialization corrections are
preserved in the isolated build history; no production guard was weakened.

## Exact combined verification

The final combined product source is based on `8fbb96f` (including the map
pager/AT-SPI and immutable typed media URL changes) with the five tested native
source files. All seven focused tests passed (Composer 2, state/envelope 5),
including actual Rune IME exclusion and local restore/cancel/recapture, exact
stale owner/visit/raw-digest/source-provenance refusal. The complete nested
native all-feature workspace passed 629 tests with two intentional opt-in
ignores, locked default-off build, format and strict all-target/all-feature
Clippy. The headless workspace passed 332 all-feature tests (including 70
public CLI journeys) and format/strict Clippy.

The final fresh actual private-X11 journey used exact sibling binaries:

- native `8f61d56ae78c125b00f2773b80f575f41ebea0ab239419d213d6e3e6b3dd7109`
- host `115cff5a0e224da6478324e3e3388ebd7b49f676d21a5cd4d4e4554dc733d770`
- verifier `c44ff41c55af27c7f75934312d328f874cdf1ae03fb91201f071f7c002ecb473`

1. The verifier seeds a disposable source campaign A containing an accepted
   historical visit with a literal note, a distinct opaque future note sibling,
   and a saved focused Session workspace. Actual native input edits the visit
   note without submission; one exact two-field auto-checkpoint is acknowledged
   before abrupt termination. The source package is never overwritten.
2. A fresh actual UI discovers and explicitly confirms detached Restore. The
   fresh identity B differs from A even when both connection-local revisions
   happen to equal 1. The exact retained review is eligible only at the
   intended accepted Session/visit and correct verified source provenance.
3. Explicit local Restore enters the existing note editor. The original accepted
   visit note remains displayed alongside the restored private draft and the
   **Cancel draft** control; the GM footer says nothing was submitted. The
   subsequent exact two-field auto-checkpoint is branded with detached B and
   the current revision (request 19), not source A. No Session authoring is sent.
4. One explicit local Cancel restores the accepted baseline and produces only
   the exact empty-fields checkpoint (request 20); the verifier separately
   enters a fresh detached package path and explicitly Saves (request 21).
   Fresh host reopen proves the exact original accepted Session, visit, opaque
   siblings, related data and independent new campaign identity; stopped
   Presenter and null Live, with no mounted Player window throughout.

Independent source and actual evidence review approved. The closed source
wire has 13 unique matching successful request/ACK pairs, with only
`campaign.open` and `recovery.autoCheckpoint` mutations. Detached wire has 29
unique matching successful pairs, with only `recovery.restore`, three exact
`recovery.autoCheckpoint` requests (retained review, local B capture, empty
Cancel), and the separate `campaign.save`. No authoring/stage/publish mutation.
The source raw inspection files before, after crash and final are byte-identical;
the source snapshot remains immutable. The exact verifier independently checks
Cancel's local field disappearance/accepted baseline and wire delta; the
method wire alone does not encode a UI action named Cancel.

Evidence `/tmp/native-parity-session-places-note-v3/gui-evidence/`:

- report SHA-256 `b264b678aecb3a4e787b094fbacb1bc9feab2a6779bd06e07e9299818f53d0b7`
- source snapshot `ab343050be633bd97351f4f1ef187dc751796787fbb2694e6d71b5768be1f4d9`
- source raw equality `3cc81dbe4ff4072ff96401279095d34dc785fe63a935534514e81e2cff970b9e`
- source wire `931510b4d3ac26ab84c2e3d3d7d69aa036c70ebe087b5431fd648cfede19b770`
- detached wire `1c27e03e9acd2b04b3ca6d285d3cd5a740ffbfef3e5775196bb6a722c11a952d`
- exact local restore window `9a2258fab445f6eea26f690db0f8680475bd825d9b0af35909ce2ac255ce65c0`
- exact Cancel window `52b1512cb4d633a9b41b9884779d3c0def68ca3816f0f750469096be47439e21`
- detached readback `305d075d958148722e59b1aa65a16f1848b125f0550d5cbdb77e3efe79ad1d70`

Run with an exact executable sibling pair and a fresh synthetic evidence directory:

The aggregate runner invocation below is historical, matching this proof's
frozen registry. For current checkouts use the explicit profile and build hash
pins in [selected native regression batches](development.md#selected-native-regression-batches-linux).

```sh
python3 scripts/verify-native-regressions.py --host /path/to/campaign \
  --native /path/to/campaign-native --case session-places-note-recovery \
  --evidence /new/disposable/evidence
```

This is one bounded existing private note recovery route, not complete
specialized draft recovery, power-loss qualification, physical projector
acceptance or original campaign migration. Keep the reference app and original
data until the independent release gates pass.

### Registered repeat corrections

The first clean registered repeat on `0e98710` failed ordinary Session Places
because the verifier used a stale choice reference and entered Review before
the selected draft was observable. The note recovery repeat also rejected a
legitimate intermediate automatic checkpoint containing a typed prefix.
Neither original aggregate failure is reclassified as a pass.

The corrected ordinary verifier reacquires the current form and choice,
checks the selected draft and enabled Review, then dispatches each action once.
The corrected recovery verifier permits only strictly increasing nonempty
literal prefixes during source typing, validates each matching checkpoint
envelope, and requires the final complete checkpoint before killing the
process. Both passed fresh exact-pair X11 runs (native `8f61d56a`, host
`115cff5a`), independently reviewed. Reports:

- ordinary: `04ddc20a4fb81880ad641fc2aa6cf516f6bdbb146c47950998af0f8b68375f9c`
- recovery: `8d0fc035643cafdd1430e6e1e2cb12c30c3a70e1549b94109bcb9d9e512d6563`

The successful recovery repeat has 13 source and 29 detached uniquely paired
successful requests; original raw source inspection remains byte-identical.
These are focused verifier corrections, not a new product binary or a
complete registered-suite pass.
