# Native map and Scene image preparation jobs

Map draft and Scene artwork preparation now use the general host's existing
pure image job API. Other artwork and private note image preparation keep
their existing synchronous/local path. This is the native consumer of the
headless job contract, not new campaign persistence or a second host.

The existing explicit Prepare action reads the selected literal file path on
the owned serial worker (bounded to 10 MiB); only the image bytes and
`prepareImage` kind are sent. A single controller is tied to the validated
owned host generation and state journal epoch, and manages one remote slot.
Every response is bound to the exact request and host/operation UUID; the
editor's campaign, revision, package, owner/mount generation, draft epoch and
literal path must still match before adoption. Actual raster validation
happens on the worker; Scene additionally requires clean still WebP and
computes its verified hash there. No model snapshot is adopted by these
compact requests and no authoring, history, workspace or Presenter state
changes from preparation itself. An accepted local candidate still requires
separate explicit Create/Apply and Save.

The GM sees preparation status and an explicit Cancel preparation control.
Cancel immediately invalidates local consumption, including while Start or
Take acknowledgement is pending. If the host has accepted Start but not yet
returned identity, the late valid receipt is used for one logical Cancel.
An already consumed Take is discarded locally; it is not retrieved again.
The remote slot remains occupied until a validated terminal or consumed
receipt. Changing owner/path/accepted revision invalidates the local scope.
No automatic Start, Cancel, Take or persisted write retry; ordinary status
polls are individually bounded and at most every 200 ms. Unknown/malformed
acknowledgements poison the image slot without guessed identity; actual
transport uncertainty uses the existing owned-host fail-closed restart path.
A healthy but unidentifiable pure slot requires deliberate application close
and reopen; it is not reset by opening another package.

Logical cancellation **does not interrupt the codec**. The host conversion
worker may still run and contend on the shared conversion lock while it
finishes; other heavy projection/save/validation operations may wait. In
between compact serial polls the native UI can accept ordinary local input
and explicit operations; the actually outstanding request still uses the
same worker. Sticky Stop clears the local projector first and takes priority
over the next image poll once that worker is idle. No instantaneous
authoritative Stop acknowledgement or universal responsiveness claim.

## Reproduce

Build the locked compatible general host and native executable, then use
fresh synthetic packages with these verifiers:

```sh
export CAMPAIGN_HOST=/absolute/path/to/campaign
export CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native
python apps/campaign-native/scripts/verify-image-jobs.py /tmp/new-image-jobs
python apps/campaign-native/scripts/verify-map-authoring.py /tmp/new-image-map
python apps/campaign-native/scripts/verify-scene-editor.py /tmp/new-image-scene
```

The image-job verifier's synthetic proxy forwards each request once to the
real owned host; it delays actual Start or Take responses, modifies an actual
Start receipt's epoch, or drops an actual Start receipt. It verifies exact
request counts, no premature campaign or scene/map mutation or Save,
retained literal map path on cancel, and independent fresh CLI readback. The
Stop case plays a real saved NPC, enters GM mode, begins a map draft and
clears output while Start is delayed; the next authoritative operation is
Stop (only its existing read-only status preflight may intervene), before
polling the unrelated job. Fresh Live is null. Map/Scene authoring verifiers
retain their earlier exact geometry, saved record, public output, privacy,
and archive assertions, with successful operation Start/status/Take
replacing the prior synchronous preparation RPC. They exercise the real
Rune scripted input/render path and synthetic dialog answers, not physical
monitor or native OS file chooser qualification.

## Verified native milestone

Final locked native binary SHA-256
`ad85094a5fc27c4e24898d5ebec8facbe5bd74687f5a88a914e7b3d6eee67176`;
compatible general host SHA-256
`bc504398a4a64ac68e2d3dfbe7c71c7f9806327472e00b448982ccb19cbd5713`.
Seven individually executed actual synthetic cases on this pair pass:

- map delayed Start cancel and delayed Take discard (`/tmp/native-image-job-exact`);
- Scene delayed Start cancel (`/tmp/native-image-job-scene-cancel`);
- map path edited during delayed Start, malformed epoch, dropped Start acknowledgement,
  and active Presenter sticky Stop during delayed Start
  (`/tmp/native-image-job-exact-rest`).

The verifier binds the exact Start acknowledgement identity to every ensuing
status/cancel/take request and receipt, not just counts. The stale-path case
retains the newly typed literal path and rejects the old candidate. During
pending Scene preparation and map metadata preparation the protected input
fields are noneditable; a map path edit is deliberately allowed and invalidates
the old operation scope. Two actual Rune IME tests reject Prepare during
uncommitted map name or Scene path composition. The earlier stale-path script
attempt failed before the UI ran because of an unsupported scripted End key;
the corrected select-all/type event ran the actual case successfully.
The earlier Stop script initially assumed literally the next method was
Stop; the real trace contains existing Presenter status preflight reads,
and the corrected exact assertion allows only those before Stop, not an
image poll or any other action.

Native default and all-feature locked suites each pass 343 tests (one
explicit stable-host integration test is separately invoked and passes);
strict Clippy for both configurations, native formatting and locked build,
and legacy nested lint pass. The unchanged compact root workspace repeat
passes formatting, 295 all-feature tests (including 63 actual CLI journeys),
and strict all-target all-feature Clippy. Independent source review approved the exact
worker/controller guard, input composition and cancellation refinements.

Actual synthetic GM screenshots:

- [Map canceled](../apps/campaign-native/evidence/image-job-map-canceled.png)
- [Scene canceled](../apps/campaign-native/evidence/image-job-scene-canceled.png)
- [Stale path retained](../apps/campaign-native/evidence/image-job-stale-path.png)
- [Stopped Presenter and unrelated local map candidate](../apps/campaign-native/evidence/image-job-stop-and-local-candidate.png)

The full prior actual map authoring/geometry/placement/history/fresh
readback verifier (`/tmp/native-image-job-map-exact`) and Scene
prepared-only/create/save/saved-stage/fresh-public-checkpoint verifier
(`/tmp/native-image-job-scene-exact`) also pass on the final exact pair.
Their wire assertions now require exactly one Start and Take and at least
one status poll, with zero synchronous Prepare RPCs on the native path.

No active physical player-monitor qualification, cancellation of persisted
writes, automatic retry, native consumption for other art/note categories,
or release qualification is claimed.

## Sticky Stop and the exact unrelated map-image owner

The newer frozen 119-case run's timed Stop/Start setup did not reach
New map. A dynamic actual-X11 continuation made the genuine successful
image Start reply wait on an explicit release file. It exposed a
distinct real product regression: Stop immediately cleared Player and
the authoritative Stop was correctly next (after its read-only
status preflight), but the unrelated map image preparation then
canceled despite the exact literal path, map draft, campaign revision
and focused GM Maps owner remaining unchanged.

Independent source review found the focus-only invalidation:
Sticky Stop makes the GM workspace inert. Rune's focus synchronization
invokes the mutable input lens even without a text change. That lens
increments the broad editor-generation guard; the MapDraft image scope
previously used that broad generation, so the legitimate focus loss
invalidated the unrelated pending image request. Earlier exact
historical Stop/Start traces correctly completed Status and TakeResult
with no Cancel.

The fix retains the existing broad editor-generation guards for other
authoring operations and Scene preparation. A map image job instead
binds the exact logical owner (GM mode generation and focused
layout/pane/tab), exact current Prepare ticket, literal path and a
dedicated map-path content generation, plus the existing host epoch,
host generation, campaign identity/revision/package and composition
checks. Actual path changes (including IME commit, accessibility
replacement, and an admitted programmatic file selection) invalidate
the original preparation, even if the literal is restored. Focus/caret
synchronization and a position-only workspace checkpoint do not.
No automatic job or persisted mutation replay is introduced.

Two new focused tests passed using real Rune input: actual inert-focus
synchronization advances the broad generation but preserves exact
pending map image scope; actual text replacement/change-and-restore
invalidates it. The separate test verifies stale epoch callbacks,
layout/pane/tab/mode/campaign/revision/prepare request/composition/
package/host guards. The complete native all-feature suite passed
641 tests (zero failures, two ignored), native format, strict Clippy
and locked default-off build passed.

The exact new product debug pair passed the **same** dynamic v6
held-Start/Stop verifier that exposed the old product cancellation.
Native SHA-256
`123e11353192ff0fe536f6b52f95ec26b1e2d6d9265c7e8f2020779fa1241e9e`;
host `da2b656c4e6c87d5f8d78c5e3534daa406bd9d1dfe395f12d6c326b202c2e44e`.
Independent actual review confirms the genuine Start request ID24
unacknowledged while the single Stop immediately clears Player, zero
Stop/Cancel before release; after release, same-ID Start ACK followed
only by the read-only status preflight and Stop ID27 (presentation
revision 3→4, stopped). The same exact operation identity then
completes Status ID30 and TakeResult ID31, no Cancel. The exact local
name/path and 53×37 prepared candidate remain; one explicit local
Discard leaves no asset/map/Save mutation. All 32 native request/ACK
pairs are closed, unique and successful. Independent fresh package
open sees no maps/scenes, the original one NPC and null Live; no
whole-campaign byte-equality artifact is claimed by this verifier.

Evidence `/tmp/native-parity-map-image-stop-scope-v1/gui-evidence`;
final wire `e5732b5119a3ea23c97a3d03e63c439b61a8856440bd5f85782df601d3d19041`;
held wire `02000ab94ce8095e154901aa69a2d1d550fb979b152523ddedf09f0cdaaa2256`;
held tree `f720efd518a04dfa5b12d671ccdd5da58c49ab37831e5ce0b5e26bbf71640d00`;
diagnostic `4d242a9f3fa091d353ec71400802c6f0a812ed47968e8d5ecf91e16fb9bf604a`;
final tree `074a0ba1bfc0fcdca37a662982b074727c564a79cefd1d8594aaa788f9e40ccd`.
Parent verifier
`951b8ed6fd150e47703c53d5588f3fa3c94ed3587c7ffe1777046fe31471b282`,
actual Stop helper
`d57800dfd03470bf1279f03726bdd3a99b992f22f35b4e2d28d36e7473aa3eaf`.
This is synthetic actual Linux X11 proof, not physical projector
or final release qualification.

All seven original image-job modes then passed together in a fresh
exact-pair run, including the actual Scene helper, stale changed path,
delayed Take discard, deliberately malformed/dropped Start, and a
second actual held-Start/Stop journey. Independent audit confirms one
Start and no unintended asset/map/scene/Save write in every mode; the
six original modes retain method/phase/exact operation-identity
correlation (not JSON-RPC ID logs; dropped Start is deliberately
incomplete). The dynamic Stop case has 32 closed unique-ID pairs.
Evidence `/tmp/native-parity-map-image-stop-scope-v1/gui-all-modes/evidence`;
repeat Stop final wire
`b06652cc7b1b04ceb4de070f13ceb5d25e4ab706062558af2e13122538f3cf1c`,
held wire
`e78684ec27392218d6d14b02a4493315b7bacc5092820c1251e86c25aef7aaf5`.
The root locked all-feature workspace (332 tests including 70 actual
CLI journeys), format and strict all-target/all-feature Clippy also
passed. Both generated Cargo targets were cleaned after verification.

## Actual optimized image-job subset

On the exact [10787c1 optimized stage](native-10787c1-optimized-stage-proof.md),
the two actual X11 modes of the hybrid image-jobs verifier
(`scene-cancel-start` and `stop-start`) separately passed, exit zero.
Independent audit verified the pinned five verifier files against that
product revision, both staged binaries, 31 unique matching successful
Stop-mode RPC pairs, and 14 ordered successful Scene-mode request/ACK
pairs (the older Scene wire shape lacks IDs).

The Stop mode held Start 23 unacknowledged, cleared the actual Player
window immediately, and sent no Stop or Cancel before release. After
the same Start ACK, one Stop 26 accepted, then the same image job
reached status/takeResult with no operation Cancel; the exact retained
name/path and prepared 53×37 image remained until explicit local
Discard. The Scene mode accepted one explicit Cancel for the held
Start identity, no result take or unrelated authoring. Fresh hosts
opened both packages and asserted one NPC, empty maps/scenes and null
Live with no asset files. The full raw fresh response bodies are
source assertions, not retained raw snapshots; the immediate Stop
window closure is not a separate full Player pixel/tree comparison.

Evidence `/tmp/native-parity-10787c1-optimized-image-actual-modes/evidence`;
Stop final wire `fe7079ca98124f0e3b0889c29ac56733266de20627ef147cb1cabc236feedeaf`;
Stop held wire `33d30008fffcb7de763f98b119455b4828a3c4c87cfac5f8106df027b9697fcb`;
Scene wire `ddbc0cc14c389bb56b1a27467efdf5b779178b3aa8997f024a7863ed86c20d81`.
The whole seven-mode registered case includes development replay
arguments, which the optimized public executable correctly refuses.
Its initial optimized invocation remains nonpassing; the five replay
modes belong to the separate debug-regression profile. No shipping
tooling flag was enabled.
