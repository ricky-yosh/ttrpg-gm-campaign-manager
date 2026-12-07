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
