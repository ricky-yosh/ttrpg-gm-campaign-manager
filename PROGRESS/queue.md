# Campaign GM dependency queue

[Progress and evidence rules](README.md#updating-a-result) · [Matrix rows](#requirements) · [Acceptance cases](#save-and-reopen) · [Verification](#blood-verification) · [Open choices](#open-choices)

Start with [Blood 0.0.26](blood26.md). Earlier runs include the [0.0.25 checkpoint](inspect29.md), [two Linux targets](joined25.md) and [visual comparisons](sea-glass25.md).
[The prior Linux run](dev-linux.md#combined-run) and the
[original dev checkpoint](log.md#resuming-the-dev-checkpoint) record earlier gaps. Integration alone closes no gate.

Read each row from left to right. `Needs` lists direct prerequisites by ID.
Follow these to assess full verification. Beta implementation can proceed independently. A dash means no listed dependency or
no evidence yet. The linked specifications contain every required trial,
including negative paths. Headless acceptance uses Linux and macOS, GUI
checks use macOS, and audience checks require the physical setup.
Record evidence for each target separately. Use synthetic disposable fixtures.
See [Linux 0.0.23](linux-native.md), [earlier process results](native-tests.md)
and [Mac comparisons](native-tests.md#apple-silicon-comparisons).
An implemented row identifies code for the workflow or an executable acceptance
case. It carries no claim that all its checks passed. Manual rows remain open.
See the [integration log](log.md) for runs and limits by target.

The [UI source review](../docs/audit/README.md) covers code at the
[post-merge baseline](log.md#audit-baseline-after-pr-28). It gives no
runtime credit. Keep the [private gesture checks](../docs/architecture/map-checks.md#gm-gestures)
when adding [public motion](../docs/architecture/live-checks.md).

## Prerequisites

[Delivery order](../docs/architecture/milestones.md) · [Owner](../docs/architecture/owner.md) · [Test channels](../docs/architecture/presenter-checks.md#test-channels)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| owner | Exercise both launch orders, lock replacement and shutdown with test peers | accepted | B | implemented | [Owner and CLI](log.md#cli-and-owner-integration) |
| store | Open, commit and recover disposable bsqlite packages | accepted | owner T | implemented | [Storage and lifecycle](log.md#native-package-and-owner) |
| gm | Prove trusted inherited control and deny ordinary clients | accepted | owner | implemented | [Owner and CLI](log.md#cli-and-owner-integration) |
| cli | Run the regular CLI against the real owner via JSON-RPC | accepted | store | implemented | [Owner and CLI](log.md#cli-and-owner-integration) |
| caller | Demonstrate caller continuity, revocation and scoped history access | proposed | cli | implemented | [Owner and CLI](log.md#cli-and-owner-integration) |
| debug | Isolate the dev-only Debug CLI and test owner | accepted | cli | implemented | [Debug and denials on Linux x86-64](linux-native.md#checks-per-target) · [Owner and CLI](log.md#cli-and-owner-integration) |
| dist | Build and inspect the distribution owner and ordinary CLI | accepted | cli | implemented | [Extracted package on Linux x86-64](linux-native.md#checks-per-target) · [Mac bundle, direct denial and fault](log.md#paired-mac-builds) · [Linux ARM64 denial](log.md#linux-arm64-beta). Full isolation gate open |
| sink | Capture ordered deliveries, acknowledgements, blanks and silence with real validation | accepted | gm cli | implemented | [Driver and sink on Linux x86-64](linux-native.md#journey-limits) · [Owner and CLI](log.md#cli-and-owner-integration) |
| return-policy | Hold the last publication on Pause and require fresh review and Publish after Blank | accepted | sink | implemented | [Linux runs](dev-linux.md#reproductions-and-fixes) · [Pause and Blank](../tests/native/reveal.blood) |
| name-default | Start each NPC reveal image-only and bind opt-in to the reviewed caption | accepted | gm | implemented | [Linux runs](dev-linux.md#reproductions-and-fixes) · [Portrait choices](../tests/native/portrait.blood) |
| gui | Integrate the Mac GM editor and separate player process | accepted | R cli debug J3 | implemented | [GM shell and worker](log.md#beta-integration) |
| hosts | [Bind private native hosts to one trusted GM lifetime](../docs/architecture/windows.md#window-lifetime-and-restart) | accepted | gui R | pending | [Multiple private hosts](../pkg/desktop/hosts.blood) · Visible placement and recovery open |
| gui-pause | [Repeat Pause, CLI and Blood GUI edits and Resume against the ordered sink](../docs/architecture/journeys.md#gm-publication) | accepted | gui sink J3-V.5 | manual | [Hidden GM](log.md#beta-integration), [draft check](log.md#paired-mac-builds) and [puzzle sequence](native-puzzles.md#integrated-mac-checks). Combined edit and recovery trial with the [ordered receiver](../tests/native/capture.blood) open |
| lab | Pair the instrumented Mac build with a distribution build on a projector | accepted | gui J2-S.6 | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| privacy | Assess the complete player privacy claim | accepted | J3 J3-T.2 gui-pause D J3-T.4 J3-D.8 J3-T.5 J3-V.5 J3-V.6 | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| reader | Qualify each selected legacy reader against a synthetic inventory | proposed | store formats | blocked | No admitted legacy dialect |
| permission | Confirm a supported format, agree on the representative inventory and verify a backup | deferred | - | blocked | Separate GM authorization required before any representative campaign access |
| authoring | Implement disposable Mill Lane fixtures and trusted Apply | proposed | cli gm | implemented | [Proposal workflow](../pkg/gmauthor/panel.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| helper | Demonstrate a bounded offline Mac helper and compatible Blood bridge | proposed | B | implemented | [Native helper checks](native-puzzles.md) · [Confinement probe](../tests/native/sandbox.blood). Full H open |

## Stack gates

[Qualification criteria](../docs/architecture/gates.md) apply to each target.
Probe R and H after B independently of GUI delivery. Record flush faults and
power interruption independently of process termination.

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| B-linux | Race starters, authenticate, exchange frames, cancel and recover on Linux | accepted | - | implemented | [Launch and IPC on Linux x86-64](linux-native.md#checks-per-target) · [ARM64 launch and IPC](log.md#linux-arm64-beta) · [Mac owner](log.md#cli-and-owner-integration). Full gate open |
| B-mac | Repeat the complete ownership and IPC probe on macOS | accepted | - | implemented | [Owner and CLI](log.md#cli-and-owner-integration) |
| B | Blood launch, IPC and cancellation | accepted | B-linux B-mac | implemented | [ARM64 launch and IPC](log.md#linux-arm64-beta) · [Mac owner](log.md#cli-and-owner-integration). Full gate open |
| T-linux | Bind, roll back, kill and reopen exact tuples and sidecars on Linux | accepted | B | implemented | [Recovery and storage on Linux x86-64](linux-native.md#checks-per-target) · [ARM64 crash and reopen](log.md#cli-and-owner-integration). Additional fault and durability checks open |
| T-mac | Repeat parameter binding, commit and crash cases on macOS | accepted | B | implemented | [Storage and lifecycle](log.md#native-package-and-owner) |
| T-flush | Inject flush faults on both targets | accepted | B | manual | Cross-target fault sweeps remain open · [Deferred checks](log.md#deferred-and-manual-checks) |
| T-power | Observe interruption of power on both targets | accepted | B | manual | Controlled interruption on dedicated storage · [Deferred checks](log.md#deferred-and-manual-checks) |
| T | Pure Blood `pkg/bsqlite` and durable acknowledgement | accepted | B T-linux T-mac T-flush T-power | manual | Process recovery observed. Physical durability open · [Deferred checks](log.md#deferred-and-manual-checks) |
| R | Exercise input, updates, approved pixels and two-host callback teardown on Mac | accepted | B | pending | [Hidden UI](log.md#separate-evidence-streams) · [Desktop integration](log.md#native-desktop-and-authoring) · [Additional hosts untested](../docs/audit/native.md) |
| E | Reproduce the planted leak and pass a clean control on both targets | accepted | B T J3-T.1 | manual | [Linux process witness](dev-linux.md#generated-checks) · Both matched targets and distribution checks open |
| D | Observe multi-display privacy, gestures, portrait return, Follow, loss and timing | accepted | B T R J3-D.1 J3-D.2 J3-D.3 J3-D.4 J3-D.5 J3-D.6 J2-L.7 timing J3-D.9 J3-D.10 J3-D.11 | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| H | Qualify the Mac puzzle helper independently of player output | accepted | B J3-P.1 | manual | [Mac helper evidence and limits](native-puzzles.md). Repeat confinement and cleanup qualification per target |

## Open choices

[Open decisions](../docs/architecture/matrix.md#open-choices) remain separate
from acceptance. Defaults are JSON-RPC and changed row spans. Record a
decision before adopting an alternative.

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| map-scope | Decide the first authoring workflow, delegation, art and interchange format | proposed | - | pending | [GM direction](../docs/architecture/map-decision.md#decisions-for-the-gm) |
| editing-scope | Review optional artwork offers and multi-record proposals | proposed | - | pending | [Separate from authorized direct edits](../docs/architecture/matrix.md#open-choices) |
| follow-default | Choose initial Follow activation | proposed | - | pending | [Controls](../docs/architecture/follow.md#follow-controls) |
| capture-default | Choose initial failure recording behavior | proposed | - | pending | [Log settings](../docs/architecture/diagnostics.md#bound-the-local-log) |
| formats | Select legacy formats to evaluate | proposed | - | pending | [No import promise](../docs/architecture/migration.md#format-and-compatibility) |
| fog-mask | Compare dense masks with the row-span default | candidate | - | pending | [Adoption test](../docs/research/fog-payloads.md#adoption-test) |
| codecs | Compare other wire formats | candidate | - | pending | [Wire study](../docs/research/codec-wire.md) |
| helpers | Compare system and bundled puzzle renderers | candidate | - | pending | [Helper options](../docs/architecture/puzzles.md#candidate-runtime) |
| layouts | Consider named presets, Activity recall and layout history | candidate | - | pending | [Workspace study](../docs/research/workspace.md) |
| framing | Qualify frame and assembled limits | candidate | J2-S.2 J2-S.3 | pending | [Trial values in the beta](log.md#cli-and-owner-integration). Final limits open |
| lease | Evaluate lease, renewal, acknowledgement and blanking budgets | candidate | timing | pending | [Trial values in the beta](log.md#cli-and-owner-integration). Final limits open |
| snapping | Evaluate brush, edge and snap rules | candidate | J2-M.3 | pending | [Trial values in the beta](log.md#cli-and-owner-integration). Final limits open |
| limits | Qualify retention limits | candidate | J1-H.4 J1-H.5 | pending | [Trial values in the beta](log.md#cli-and-owner-integration). Final limits open |
| performance | Assess live session budgets | candidate | J3-M.1 | manual | Extended measurements · [Deferred checks](log.md#deferred-and-manual-checks) |
| energy | Measure energy independently of redraw and byte counts | candidate | - | manual | Extended measurements · [Deferred checks](log.md#deferred-and-manual-checks) |

## Requirements

Select a title to open its [matrix](../docs/architecture/matrix.md) row, or run
`python3 scripts/check-coverage.py --focus Q18` with your Q ID. Follow its contract,
design links, code and case IDs. `State` tracks the row as a whole. Check each
dependency for outstanding work on the target you need.

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| Q01 | <a name="q01"></a>[Blood launch, IPC and cancellation](../docs/architecture/matrix.md#q01) | accepted | B | implemented | [Runtime and IPC on Linux x86-64](linux-native.md#checks-per-target) · [IPC on Linux ARM64](log.md#linux-arm64-beta) · [Mac owner and CLI](log.md#cli-and-owner-integration) |
| Q02 | <a name="q02"></a>[Native bsqlite storage and durability](../docs/architecture/matrix.md#q02) | accepted | T | implemented | [Recovery and storage on Linux x86-64](linux-native.md#checks-per-target) · [Storage and lifecycle](log.md#native-package-and-owner) · [Matched run and reruns](dev-linux.md#combined-run) |
| Q03 | <a name="q03"></a>[Native Blood UI windows and callback lifetime](../docs/architecture/matrix.md#q03) | accepted | R J2-U.4 J2-U.5 J2-U.6 | pending | [Restart checks](restore-layout25.md) · [Close decision](choices25.md#docked-close) · [Linux GM and CLI](observation25.md#note-beside-a-map) · [Tabs and close](windows25.md#tabs-and-close) · [Hidden UI](log.md#separate-evidence-streams) · [Desktop integration](log.md#native-desktop-and-authoring) · [Linux offscreen](rune-linux.md) · [Multi-editor checks open](../docs/architecture/workspace-checks.md) |
| Q04 | <a name="q04"></a>[One writer, stable lock and endpoint identity, shutdown and standalone CLI reopen](../docs/architecture/matrix.md#q04) | accepted | J1-S.1 J1-S.2 | implemented | [Owner and CLI](log.md#cli-and-owner-integration) |
| Q05 | <a name="q05"></a>[Linked prep, membership-only roster, map and atomic encounter edits](../docs/architecture/matrix.md#q05) | accepted | J1.1 J1-S.3 J1-S.4 J1-G.2 J1-G.3 J1-G.4 J2-U.7 J2-U.8 | pending | [Incoming link edits](revise-link25.md) · [Keyboard landing](link-landing25.md) · [Open and Back](read-card25.md#open-the-parked-draft) · [Typing beside Map](maximize25.md#resize-while-typing) · [Two-editor replay](sibling-replay25.md) · [Mounted encounter](initiative25.md) · [Split typography](prose25.md) · [Linked group](linked-save25.md) · [Read and Edit](edit-page25.md) · [NPC identity](identity25.md) · [Page typography](session-page25.md#page-typography) · [Session reading](reading25.md) · [Short panes](choices25.md#short-split-panes) · [Session reflow](choices25.md#session-beside-map) · [Forms and maps](log.md#native-desktop-and-authoring) · [GM editing, sync and comparisons](log.md#beta-integration) · [Native regression](log.md#paired-mac-builds) · [Multi-editor checks open](../docs/architecture/workspace-checks.md) |
| Q06 | <a name="q06"></a>[Durable reopen with Activity and empty stacks, media faults](../docs/architecture/matrix.md#q06) | accepted | J1.2 J1.3 J1-G.1 | implemented | [Storage and lifecycle](log.md#native-package-and-owner) |
| Q07 | <a name="q07"></a>[Copy upgrade and rollback by admitted format](../docs/architecture/matrix.md#q07) | proposed | J1.4 | blocked | [No admitted legacy reader](../docs/architecture/migration.md#format-and-compatibility) |
| Q08 | <a name="q08"></a>[Representative campaign review](../docs/architecture/matrix.md#q08) | deferred | J1.5 | blocked | [Representative data requires separate approval](../docs/architecture/migration.md#representative-campaign-review) |
| Q09 | <a name="q09"></a>[Exclusive creation, admission, quarantine, restore and transparent source lifetime](../docs/architecture/matrix.md#q09) | accepted | J1-S.5 J1-S.6 J1-S.7 J1-S.10 J1-G.1 J1-G.3 J1-G.6 J1-M.14 | pending | [Export grants](read-cut25.md#export-one-attachment) · [Failed copy and retry](overlap25.md#refuse-a-copy-and-retry) · [Settings cleanup](cleanup25.md) · [Alpha restore](overlap25.md) · [Linux build 81286858](joined25.md#evidence-by-requirement) · [Launcher](sea-glass25.md#launcher) · [Linux restore](qualification25.md#owner-and-ordinary-cli) · [PNG, JPEG and P6](qualification25.md#transparent-sources) · [Prior GM collection](log.md#integration-review). Check retention and migration on both targets. |
| Q10 | <a name="q10"></a>[Session-only guarded Undo and Redo](../docs/architecture/matrix.md#q10) | accepted | J1-H.1 J1-G.5 | implemented | [Plans inspector](plan-inspector25.md) · [Plans races](plan-reversal25.md) · [Header races](reversal-window25.md) · [Eligible reversals](beta-audit.md) · [Plans comparison and stale guards](dev-interactions.md#private-editors) · [Terrain inverses](dev-interactions.md#owner-and-ordinary-cli). Visible Mac races open |
| Q11 | <a name="q11"></a>[Settings only → Clear Activity and Clear Undo/Redo](../docs/architecture/matrix.md#q11) | accepted | J1-H.2 J1-H.3 J2-S.1 | implemented | [GM shell and worker](log.md#beta-integration) |
| Q12 | <a name="q12"></a>[Activity, reversal and journal limits, asset release and receipt retries](../docs/architecture/matrix.md#q12) | accepted | J1-H.4 J1-H.5 | implemented | [Storage and lifecycle](log.md#native-package-and-owner) · [Matched run and reruns](dev-linux.md#combined-run) |
| Q13 | <a name="q13"></a>[JSON-RPC by default, guarded retries and bounded transfer and continuation failure](../docs/architecture/matrix.md#q13) | accepted | J2-S.1 J2-S.2 J2-S.3 J2-S.10 | implemented | [Owner and CLI](log.md#cli-and-owner-integration) · [Paging](beta-audit.md) |
| Q14 | <a name="q14"></a>[Verified caller scope, map permissions and actor declarations](../docs/architecture/matrix.md#q14) | accepted | J2-S.4 J2-S.11 | pending | [Nested Watermill](nested-market25.md) · [Export grants](read-cut25.md#export-one-attachment) · [Worker revocation](paint-cut25.md#revoke-a-moving-job) · [Two uploaders](paint-cut25.md#two-uploaders) · [Pending paint and uploads](paint-cut25.md) · [Restored proof isolation](pin-revoke25.md#copy-only-restore) · [Placement retry](placement-cut25.md) · [Independent readers](read-cut25.md) · [Pin revocation](pin-revoke25.md) · [Linux build 81286858](joined25.md#evidence-by-requirement) · [Grouped source and target grants](dev-linux.md#combined-run) · [Linux runs](dev-linux.md#reproductions-and-fixes) · [Scope checks](../docs/architecture/map-access.md#scoped-map-checks) |
| Q15 | <a name="q15"></a>[Missed clears leave catch-up intact](../docs/architecture/matrix.md#q15) | accepted | J2-S.5 | implemented | [Owner and CLI](log.md#cli-and-owner-integration) |
| Q16 | <a name="q16"></a>[Trusted attach, control loss, reattach and draft close](../docs/architecture/matrix.md#q16) | accepted | J2.5 J2-U.4 J2-U.6 | pending | [Guarded dialog](choices25.md#docked-close) · [Edit during Pause](observation25.md#pin-edit-during-pause) · [Linux GM and CLI](observation25.md#note-beside-a-map) · [Docked close](windows25.md#tabs-and-close) · [GM shell and worker](log.md#beta-integration) · [Fog creation](beta-audit.md) · [Multi-editor checks open](../docs/architecture/workspace-checks.md) |
| Q17 | <a name="q17"></a>[CLI commit updates the private GM view without stealing focus](../docs/architecture/matrix.md#q17) | accepted | J2.1 J2-U.3 | implemented | [Maximize and restore](maximize25.md) · [Mounted reconnect](reconnect25.md) · [Paired styles](style25.md) · [Edit during Pause](observation25.md#pin-edit-during-pause) · [Linux GM and CLI](observation25.md#note-beside-a-map) · [GM editing, sync and comparisons](log.md#beta-integration) · [Native regression](log.md#paired-mac-builds) · [Mac multi-editor checks open](../docs/architecture/workspace-checks.md) |
| Q18 | <a name="q18"></a>[Private reconnect, ambiguous replies and draft conflicts](../docs/architecture/matrix.md#q18) | accepted | J2.2 J2.3 J2.4 J2-L.6 J2-U.8 | implemented | [Two-editor replay](sibling-replay25.md) · [Detached Save](detached-save25.md) · [Field comparison](conflict-fields25.md) · [Activity and conflict](private-edit25.md) · [Save retry](save25.md) · [Lost snapshot and actions](reconnect25.md#combined-run) · [GM editing and sync](log.md#beta-integration) · [Hidden pin move](log.md#paired-mac-builds). [Visible conflict and player observations](../docs/architecture/verification.md#q18-draft-conflict) remain open · [Native multi-editor checks open](../docs/architecture/workspace-checks.md) |
| Q19 | <a name="q19"></a>[Visible emphasis and quiet offscreen command-bar cue](../docs/architecture/matrix.md#q19) | accepted | J2-L.1 J2-L.2 J2-U.3 | implemented | [Maximize and restore](maximize25.md) · [Mounted reconnect](reconnect25.md) · [GM shell and worker](log.md#beta-integration) · [Mac multi-editor checks open](../docs/architecture/workspace-checks.md) |
| Q20 | <a name="q20"></a>[Timing, cue controls, bursts, reduced motion and pending edits](../docs/architecture/matrix.md#q20) | accepted | J2-L.3 J2-L.4 J2-L.5 | implemented | [GM shell and worker](log.md#beta-integration) |
| Q21 | <a name="q21"></a>[Top command search, keyboard access and pinned live rows](../docs/architecture/matrix.md#q21) | accepted | J2-L.9 | implemented | [Two-editor replay](sibling-replay25.md) · [Activity and conflict](private-edit25.md) · [Header and safety](windows25.md#session-strip) · [Mounted focus and pinned list](dev-interactions.md#private-editors) · [Retake](sea-glass-trials.md#activity-and-replay) · Native keyboard, VoiceOver and live typing on Mac open · [Mounted keyboard](sea-glass25.md#activity) |
| Q22 | <a name="q22"></a>[Canonical Map replay and geometry fallback](../docs/architecture/matrix.md#q22) | accepted | J2-L.8 J2-U.8 | implemented | [Replay contrast](replay-contrast25.md) · [Two-editor replay](sibling-replay25.md) · [Activity and conflict](private-edit25.md) · [Mounted replay and Back](dev-interactions.md#private-editors) · [Map retake](sea-glass-trials.md#private-map) · Check clipped footprints, detached windows and camera return on Mac · [Access loss](sea-glass25.md#map) |
| Q23 | <a name="q23"></a>[Private comparisons and optional pop-out routing](../docs/architecture/matrix.md#q23) | accepted | J2-L.7 J2-L.10 | implemented | [Inline run and limits](log.md#beta-integration) · [Inline inspector](../pkg/gmactivity/view.blood). Optional detached window unsupported |
| Q24 | <a name="q24"></a>[Authorized transaction expansion and hidden metadata](../docs/architecture/matrix.md#q24) | accepted | J2-A.1 J2-A.2 | implemented | [Scoped history](../tests/native/authority.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| Q25 | <a name="q25"></a>[Historical access after reopen, bounded pages and token failures](../docs/architecture/matrix.md#q25) | accepted | J2-A.3 J2-A.4 J2-A.5 | implemented | [Independent readers](read-cut25.md) · [Scoped history](../tests/native/authority.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| Q26 | <a name="q26"></a>[GM-only publication. Pause holds the last publication. Blank keeps the session open for fresh review and Publish. Re-arm after loss](../docs/architecture/matrix.md#q26) | accepted | J3 gui-pause J3-V.4 J3-V.5 | pending | [Replacement ACK](replacement25.md) · [Stop with draft](observation25.md#stop-during-a-dirty-close) · [Edit during Pause](observation25.md#pin-edit-during-pause) · [Menu and Stop](observation25.md#stop-with-a-pane-menu-open) · [Linux build 81286858](joined25.md#evidence-by-requirement) · [Paused and pending](windows25.md#session-strip) · [Headless checks](qualification25.md#publication-and-replay) · [Earlier Mac limits](log.md#paired-mac-builds). Repeat [Blank and pending fences](../docs/architecture/live-checks.md) with visible GM and physical observer. |
| Q27 | <a name="q27"></a>[Blood process driver qualification and leak replay (E)](../docs/architecture/matrix.md#q27) | accepted | J3-T.1 E | manual | [Linux build 81286858](joined25.md#evidence-by-requirement) · [Generated process evidence](dev-linux.md#generated-checks) · Repeat on Mac and after relevant changes. Gate E open · [Linux process results](qualification25.md#publication-and-replay) |
| Q28 | <a name="q28"></a>[Generated Presenter privacy runs](../docs/architecture/matrix.md#q28) | accepted | J3-T.2 J3-T.4 J3-T.5 | manual | [Linux build 81286858](joined25.md#evidence-by-requirement) · [Clue](dev-linux.md#generated-checks) · [Ferry and Watermill](dev-interactions.md#generated-process-checks) · [Live and faults](dev-interactions.md#live-replay) · Repeat on Mac and after relevant changes. Gate E open · [Linux process results](qualification25.md#publication-and-replay) |
| Q29 | <a name="q29"></a>[Two private GM displays and separate fullscreen projector with safe routing](../docs/architecture/matrix.md#q29) | accepted | J3-D.1 J3-D.2 J3-D.3 D J3-D.8 J3-D.9 | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| Q30 | <a name="q30"></a>[Puzzle confinement and cleanup (H)](../docs/architecture/matrix.md#q30) | accepted | J3-P.1 H | implemented | [Integration record](log.md#native-blood-puzzles) · [Native helper checks](native-puzzles.md) · [Confinement probe](../tests/native/sandbox.blood). Full H open |
| Q31 | <a name="q31"></a>[GM-operated Blood puzzles, reusable private setups, still lifetime and separate result edit](../docs/architecture/matrix.md#q31) | accepted | J3-P.2 | implemented | [Integration record](log.md#native-blood-puzzles) · [Interrupted return](puzzle-return25.md) · [GM and Presenter checks](native-puzzles.md) · [Release reuse](../tests/native/puzzles.blood). Full H and physical D open |

### Live maps

[Matrix section](../docs/architecture/matrix.md#live-maps)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| Q32 | <a name="q32"></a>[One guarded token move or fog row batch with complete Undo and retry-safe Redo](../docs/architecture/matrix.md#q32) | accepted | J1-M.1 J1-M.2 J1-M.3 J1-M.4 | implemented | [Map actions](../pkg/maps/package.blood) · [Desktop integration](log.md#native-desktop-and-authoring) · [Large fog Undo](beta-audit.md) |
| Q33 | <a name="q33"></a>[Private preview, cancel and one undoable release](../docs/architecture/matrix.md#q33) | accepted | J2-M.1 | implemented | [GM shell and worker](log.md#beta-integration) |
| Q34 | <a name="q34"></a>[Atomic CLI fog update, missing parts and wrong base](../docs/architecture/matrix.md#q34) | accepted | J2-M.2 | implemented | [Map actions](../pkg/maps/package.blood) · [Desktop integration](log.md#native-desktop-and-authoring) · [Paged resync](beta-audit.md) |
| Q35 | <a name="q35"></a>[Brush footprints, token snapping and approved path clipping](../docs/architecture/matrix.md#q35) | accepted | J2-M.3 J3-V.1 J3-V.2 | implemented | [Mounted Live](edge-mounted25.md) · [Live edge](edge-live25.md) · [Edge walk](edge25.md) · [GM brush](brush25.md) · [Reviewed cells](motion25.md#reviewed-cells) · [Held Move and ruler](motion25.md#held-ruler) · [Linux build 81286858](joined25.md#evidence-by-requirement) · [GM shell and worker](log.md#beta-integration) · [Restricted edge](scope25.md) · Mac input open |
| Q36 | <a name="q36"></a>[CLI pin move during typing, live and after data reconnect](../docs/architecture/matrix.md#q36) | accepted | J2-L.2 J2.2 J2-U.3 | implemented | [Maximize and restore](maximize25.md) · [Mounted reconnect](reconnect25.md) · [Edit during Pause](observation25.md#pin-edit-during-pause) · [Linux GM and CLI](observation25.md#note-beside-a-map) · [GM editing, sync and comparisons](log.md#beta-integration) · [Native regression](log.md#paired-mac-builds) · [Mac multi-editor checks open](../docs/architecture/workspace-checks.md) |
| Q37 | <a name="q37"></a>[Approved updates, blank reconnect and unchanged idle display without app redraws](../docs/architecture/matrix.md#q37) | accepted | J3-D.4 J3-D.5 J3-D.6 J3-D.10 J3-D.11 | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| Q38 | <a name="q38"></a>[Live session traffic, responsiveness and zero static player redraws](../docs/architecture/matrix.md#q38) | accepted | J3-M.1 | manual | [Linux build 81286858](joined25.md#evidence-by-requirement) · [Large fog timing and load sensitivity](dev-linux.md#large-fog) · Mac session measurements outstanding · [Linux process results](qualification25.md#publication-and-replay) |

### Map authoring

[Matrix section](../docs/architecture/matrix.md#map-authoring)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| Q39 | <a name="q39"></a>[Reusable buildings, linked doors and flat-map cleanup](../docs/architecture/matrix.md#q39) | proposed | J1-M.5 J1-M.6 | implemented | [Proposal workflow](../pkg/gmauthor/panel.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| Q40 | <a name="q40"></a>[Sampled roads, protected details, keep-clear and passage](../docs/architecture/matrix.md#q40) | proposed | J1-M.7 | implemented | [Proposal workflow](../pkg/gmauthor/panel.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| Q41 | <a name="q41"></a>[Recheck users at Apply and reverse one complete group](../docs/architecture/matrix.md#q41) | proposed | J1-M.8 J1-M.9 | implemented | [Structural changes and reversal](../pkg/engine/commit.blood) · [Rollback and retry](log.md#paired-mac-builds). Full Mill Lane trial open |
| Q42 | <a name="q42"></a>[Scoped site, local search, adaptation and GM handoff](../docs/architecture/matrix.md#q42) | proposed | J2-M.4 J2-M.6 | implemented | [Proposal workflow](../pkg/gmauthor/panel.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| Q43 | <a name="q43"></a>[In-place review and private catch-up while typing](../docs/architecture/matrix.md#q43) | proposed | J2-M.5 | implemented | [GM shell and worker](log.md#beta-integration) |
| Q44 | <a name="q44"></a>[Hidden routes cannot shape public artwork or previews](../docs/architecture/matrix.md#q44) | proposed | J3-M.2 J3-T.3 J3-D.7 | implemented | [Two hidden paths at the ordered sink](log.md#paired-mac-builds). Generated and physical checks open |

### Debug and diagnostics

[Matrix section](../docs/architecture/matrix.md#debug-and-diagnostics)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| Q45 | <a name="q45"></a>[Dev-only Debug CLI before GUI, isolated setup through normal APIs](../docs/architecture/matrix.md#q45) | accepted | J1-S.8 | implemented | [Linux build 81286858](joined25.md#evidence-by-requirement) · [Owner and CLI](log.md#cli-and-owner-integration) |
| Q46 | <a name="q46"></a>[Distribution excludes Debug, verification tools and test fixtures and rejects direct requests. Test arms expire on restart](../docs/architecture/matrix.md#q46) | accepted | J2-S.6 | implemented | [Linux build 81286858](joined25.md#evidence-by-requirement) · [Mac bundle, direct denial and fault](log.md#paired-mac-builds) · [Linux ARM64 denial](log.md#linux-arm64-beta). Full isolation gate open |
| Q47 | <a name="q47"></a>[Confirmed save failure, private output and restart evidence](../docs/architecture/matrix.md#q47) | accepted | J1-S.9 fault-replay | implemented | [Linux build 81286858](joined25.md#evidence-by-requirement) · [Debug boundary](../tests/native/debug.blood) · [Rollback](../tests/native/graph.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| Q48 | <a name="q48"></a>[Regular CLI preview before GUI, bounded private logs and safe errors](../docs/architecture/matrix.md#q48) | accepted | J2-S.7 J2-S.8 | implemented | [Linux build 81286858](joined25.md#evidence-by-requirement) · [Mac release CLI and owner-down export](log.md#paired-mac-builds) · [Limits](log.md#integration-review) · [Failure identity](beta-audit.md) |
| Q49 | <a name="q49"></a>[Later Copy Diagnostics preview, explicit copy, cancellation and display privacy](../docs/architecture/matrix.md#q49) | deferred | J2-S.9 | implemented | [Manual gaps](log.md#deferred-and-manual-checks) · [Private reports](../pkg/gmactivity/reports.blood) · [Explicit Copy](../pkg/desktop/window.blood). Clipboard and display QA open |

### Verification progress

[Matrix section](../docs/architecture/matrix.md#verification-progress)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| Q50 | <a name="q50"></a>[Released runner and library](../docs/architecture/matrix.md#q50) | accepted | runner-mac runner-linux | manual | [Released Linux runner](blood26.md#released-runner). Mac and CI open for 0.0.26. |
| Q51 | <a name="q51"></a>[Input properties and differential checks](../docs/architecture/matrix.md#q51) | proposed | wire-properties fog-properties | manual | [Sampled properties](log.md#native-package-and-owner) · [Fog grid](../pkg/maps/oracle_tests.blood). Extended differential checks deferred |
| Q52 | <a name="q52"></a>[Presenter state space and implementation conformance](../docs/architecture/matrix.md#q52) | proposed | model conform walks | manual | [Still fixture on Linux x86-64](linux-native.md#checks-per-target) · Extended model and history analysis · [Deferred checks](log.md#deferred-and-manual-checks) |
| Q53 | <a name="q53"></a>[Schedule exploration and recorded histories](../docs/architecture/matrix.md#q53) | proposed | schedules histories | manual | [Replacement ACK](replacement25.md) · [Two-order controls](log.md#linux-toolchain-and-race-controls) · [History analysis deferred](log.md#deferred-and-manual-checks) |

### Native editing

[Matrix section](../docs/architecture/matrix.md#native-editing) · [How to record the first run](README.md#updating-a-result)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| Q54 | <a name="q54"></a>[Map layers, independent artwork and authorized editing targets](../docs/architecture/matrix.md#q54) | accepted | J1-M.10 J1-M.11 J2-M.7 J3-M.3 J1-M.14 J2-S.11 | pending | [Nested Watermill](nested-market25.md) · [Export grants](read-cut25.md#export-one-attachment) · [Two uploaders](paint-cut25.md#two-uploaders) · [Pending paint and uploads](paint-cut25.md) · [Placement retry](placement-cut25.md) · [Independent readers](read-cut25.md) · [Watermill delivery](layers25.md) · [Overlapping PNGs](overlap25.md) · [Watermill readback](observation25.md#watermill) · [Linux build 81286858](joined25.md#evidence-by-requirement) · [Artwork permissions](../pkg/engine/art_access.blood) · [Linux runs](dev-linux.md#reproductions-and-fixes) · Repeat Watermill, scoped CLI and Mac interactions · [Matched run and reruns](dev-linux.md#combined-run) · [Matched CLI](qualification25.md#owner-and-ordinary-cli) |
| Q55 | <a name="q55"></a>[Authorized, reversible terrain painting with map-aligned textures](../docs/architecture/matrix.md#q55) | accepted | J1-M.12 J1-M.13 J2-M.8 J2-M.9 J3-M.4 J1-M.14 J2-S.11 | pending | [Worker revocation](paint-cut25.md#revoke-a-moving-job) · [Pending paint and uploads](paint-cut25.md) · [Independent readers](read-cut25.md) · [Saved stroke bytes](stroke25.md) · [Copy isolation](brush-copy25.md) · [Tile delivery](seam25.md) · [Linux build 81286858](joined25.md#evidence-by-requirement) · [Stroke path](../pkg/engine/terrain.blood) · [Editor](../pkg/gmmap/stroke.blood) · [Reversal](dev-interactions.md#owner-and-ordinary-cli) · [Paired pixels](dev-interactions.md#generated-process-checks). Editor timing open · [Matched CLI](qualification25.md#owner-and-ordinary-cli) |
| Q56 | <a name="q56"></a>[Private linked-record hover cards and accessible previews](../docs/architecture/matrix.md#q56) | accepted | J2-C.1 J2-C.2 J2-C.3 | pending | [Incoming link edits](revise-link25.md) · [Keyboard landing](link-landing25.md) · [Open and Back](read-card25.md#open-the-parked-draft) · [Held preview reply](read-card25.md#lose-the-subscription) · [Preview permissions](read-card25.md) · [Read and Edit](edit-page25.md) · [Combined window](window-check25.md) · [Session reading](session-page25.md) · [Ferry and split placement](ferry25.md) · [Link focus](link25.md#keyboard-contrast) · [Placement](link25.md) · [Pointer and keyboard](review25.md) · [NPC in a split](choices25.md#short-split-panes) · [Link retakes](windows25.md#records) · [Scoped reads](../pkg/engine/preview.blood) · [Saved links](dev-interactions.md#private-editors) · [Mounted preview](../pkg/desktop/preview_tests.blood) · Keyboard, VoiceOver and dismissal on Mac open |
| Q57 | <a name="q57"></a>[Private ordinary record proposals and guarded GM acceptance](../docs/architecture/matrix.md#q57) | accepted | J1-R.1 J1-R.2 J1-R.3 J2-R.1 J2-R.2 J3-R.1 | pending | [Delegated offers](offer-rights25.md) · [Guarded decision](review25.md) · [Design 16](decision25.md) · [Public label](proposal-loss25.md#identical-public-pixels) · [Control loss](proposal-loss25.md) · [Linux runs](dev-linux.md#reproductions-and-fixes) · [Restart and receipt checks](../tests/native/proposals.blood) · [Linked review](dev-interactions.md#owner-and-ordinary-cli) · Mac comparison open |
| Q58 | <a name="q58"></a>[Semantic design tokens and customizable reusable UI primitives](../docs/architecture/matrix.md#q58) | accepted | J2-U.1 J2-U.7 | pending | [0.0.26 walk](windows26.md) · [Typing beside Map](maximize25.md#resize-while-typing) · [Single-action override](style25.md#one-action) · [Plans inspector](plan-inspector25.md) · [Split typography](prose25.md) · [Combined window](window-check25.md) · [Link focus](link25.md#keyboard-contrast) · [Page typography](session-page25.md#page-typography) · [Paired styles](style25.md) · [Short panes](choices25.md#short-split-panes) · [Session comparison](choices25.md#session-beside-map) · [Token checks](dev-linux.md#mounted-editors) · [Shared controls](sea-glass.md#shared-controls) · [Retakes](sea-glass-trials.md) · [Action contrast](dev-interactions.md#visible-action-labels) · [Visual gaps](sea-glass.md#initial-comparison) · Mac open · [Blood 0.0.25 retakes](sea-glass25.md) |
| Q59 | <a name="q59"></a>[Private workspaces, nested panes, tabs, Maximize and restore](../docs/architecture/matrix.md#q59) | accepted | J2-U.2 J2-U.3 J2-U.4 J2-U.5 J2-U.6 J2-U.7 J2-U.8 | pending | [0.0.26 walk](windows26.md) · [Private navigation](workspace-path25.md) · [Restart checks](restore-layout25.md) · [Typing beside Map](maximize25.md#resize-while-typing) · [Two-editor replay](sibling-replay25.md) · [Detached Save](detached-save25.md) · [Map Focus](map-focus25.md) · [Maximize and restore](maximize25.md) · [Plans inspector](plan-inspector25.md) · [Split typography](prose25.md) · [Puzzle return](puzzle-return25.md) · [Detached reading](reading25.md#preserve-the-reading-position) · [Close decision](choices25.md#docked-close) · [Tab search](choices25.md#find-an-existing-tab) · [Menu and Stop](observation25.md#stop-with-a-pane-menu-open) · [Placement and focus](choices25.md#placement-and-focus) · [Host registry](../pkg/desktop/hosts.blood) · [Private interactions](dev-interactions.md#private-editors) · [Visual gaps](sea-glass.md#initial-comparison) · Multi-window recovery and routing on Mac open |
| Q60 | <a name="q60"></a>[Intentional Live motion, measurement and progressive eligible reveal](../docs/architecture/matrix.md#q60) | accepted | J3-V.1 J3-V.2 J3-V.3 J3-V.4 J3-V.5 J3-D.10 | pending | [Pause and Blank](interrupt25.md) · [Restricted edge](scope25.md) · [Mounted Reveal](reveal25.md) · [Lost reply](release25.md) · [Held Move and ruler](motion25.md#held-ruler) · [Linux build 81286858](joined25.md#evidence-by-requirement) · [Linux runs](dev-linux.md#reproductions-and-fixes) · [Ordered motion](../tests/native/motion.blood) · Visible and physical tests open |
| Q61 | <a name="q61"></a>[Image-only NPC portrait, opt-in approved public name or alias and deliberate return](../docs/architecture/matrix.md#q61) | accepted | J3-V.6 J3-D.11 | pending | [Combined window](window-check25.md) · [Inspect in place](slot25.md) · [NPC identity](identity25.md) · [Caption focus](caption25.md) · [Live and return](introduction25.md) · [Mounted preview](portrait25.md) · [Linux build 81286858](joined25.md#evidence-by-requirement) · [Linux runs](dev-linux.md#reproductions-and-fixes) · [Portrait variants and return](../tests/native/portrait.blood) · Mac and projector open |

## Save and reopen

[Storage](../docs/architecture/storage-checks.md) · [History](../docs/architecture/journeys.md#j1-history-controls)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| J1.1 | [Commit linked prep, membership, map and encounter together](../docs/architecture/journeys.md#j1-save-and-reopen) | accepted | store | implemented | [Campaign journeys](../tests/native/campaign.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J1.2 | [Move and reopen offline with Activity and empty stacks](../docs/architecture/journeys.md#j1-save-and-reopen) | accepted | store | implemented | [Campaign journeys](../tests/native/campaign.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J1.3 | [Fail media and commit phases and reconcile uncertain outcomes](../docs/architecture/journeys.md#j1-save-and-reopen) | accepted | store | implemented | [Recovery checks](../tests/native/recovery.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J1.4 | [Validate copy upgrade and rollback per admitted dialect](../docs/architecture/journeys.md#j1-save-and-reopen) | proposed | reader | blocked | [No admitted legacy reader](../docs/architecture/migration.md#format-and-compatibility) |
| J1.5 | [Review representative workflows and unchanged source on a copy](../docs/architecture/migration.md#representative-campaign-review) | deferred | permission gui | blocked | [Representative data requires separate approval](../docs/architecture/migration.md#representative-campaign-review) |
| J1-S.1 | [Race owners, replace locks and reject substituted endpoints](../docs/architecture/storage-checks.md#one-owner) | accepted | cli gm | implemented | [Owner trials](../tests/native/runtime.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J1-S.2 | [Drain shutdown, recover from crash and retry a standalone edit](../docs/architecture/storage-checks.md#one-owner) | accepted | cli | implemented | [Owner trials](../tests/native/runtime.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J1-S.3 | [Derive rosters, preserve links and reject unsafe deletion](../docs/architecture/storage-checks.md#guarded-records) | accepted | store | implemented | [Campaign journeys](../tests/native/campaign.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J1-S.4 | [Guard encounter groups through reversal and reopen](../docs/architecture/storage-checks.md#guarded-records) | accepted | store | implemented | [Mounted encounter](initiative25.md) · [Campaign journeys](../tests/native/campaign.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J1-S.5 | [Refuse unsafe packages and race exclusive creation](../docs/architecture/storage-checks.md#recovery-and-media) | accepted | store | implemented | [Recovery checks](../tests/native/recovery.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J1-S.6 | [Quarantine damage and restore into a fresh epoch](../docs/architecture/storage-checks.md#recovery-and-media) | accepted | store | implemented | [J1 recovery on Linux x86-64](linux-native.md#journey-limits) · [Recovery checks](../tests/native/recovery.blood) · [Owner and CLI](log.md#cli-and-owner-integration) · [Matched run and reruns](dev-linux.md#combined-run) · [Matched CLI](qualification25.md#owner-and-ordinary-cli) |
| media-holds | Test reader and backup references before a Presenter is available | accepted | store | implemented | [Media trials](../tests/native/media.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J1-S.7 | [Release assets only after all holds, including staged frames](../docs/architecture/storage-checks.md#recovery-and-media) | accepted | media-holds sink | implemented | [Settings cleanup](cleanup25.md) · [Package lifecycle](log.md#native-package-and-owner) · [GM collection and retention](log.md#integration-review) |
| J1-S.10 | [Import, attach, export and restore private artwork by CLI](../docs/architecture/storage-checks.md#cli-artwork-and-backup) | accepted | cli J1-S.5 J1-S.6 | implemented | [Export grants](read-cut25.md#export-one-attachment) · [Failed copy and retry](overlap25.md#refuse-a-copy-and-retry) · [CLI round trip and refusal](qualification25.md#transparent-sources) · [First Mac checks](log.md#first-local-increments). Repeat on Mac. Check target-specific export grants separately. |
| J1-H.1 | [Reverse across unrelated commits and refuse conflicts](../docs/architecture/journeys.md#j1-history-controls) | accepted | store | implemented | [History trials](../tests/history/README.md) · [Owner and CLI](log.md#cli-and-owner-integration) |
| clear-activity | Exercise cutoff, reconnect and reopen through the trusted test channel | accepted | store gm | implemented | [History trials](../tests/history/README.md) · [Owner and CLI](log.md#cli-and-owner-integration) |
| clear-stacks | Exercise stack clear, retained Activity and receipt retry headlessly | accepted | store gm | implemented | [History trials](../tests/history/README.md) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J1-H.2 | [Repeat Clear Activity in Settings and reject stale comparisons](../docs/architecture/journeys.md#j1-history-controls) | accepted | clear-activity gui | implemented | [GM shell and worker](log.md#beta-integration) |
| J1-H.3 | [Repeat Clear Undo and Redo in Settings and preserve replay](../docs/architecture/journeys.md#j1-history-controls) | accepted | clear-stacks gui | implemented | [Plans races](plan-reversal25.md) · [GM shell and worker](log.md#beta-integration) |
| J1-H.4 | [Check whole-group budget expiry, catch-up and asset release](../docs/architecture/journeys.md#j1-history-controls) | accepted | store | implemented | [History trials](../tests/history/README.md) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J1-H.5 | [Exceed each byte budget separately and retry receipts](../docs/architecture/journeys.md#j1-history-controls) | accepted | store | implemented | [History trials](../tests/history/README.md) · [Owner and CLI](log.md#cli-and-owner-integration) |

## Mac editing

[Visible app checks](../docs/architecture/journeys.md#j1-mac-editing) bring the documented beta workflows through the real UI. Prior headless, component and hidden-window observations below leave these comparisons open.

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| J1-G.1 | [Create, refuse replacement and reopen from the launcher and Finder](../docs/architecture/journeys.md#j1-mac-editing) | accepted | gui J1-S.5 J1.2 | pending | [Synthetic Finder and chooser](log.md#native-desktop-and-authoring) |
| J1-G.2 | [Save linked Records and notes as a group and check the roster](../docs/architecture/journeys.md#j1-mac-editing) | accepted | gui J1.1 J1-S.3 | implemented | [Keyboard landing](link-landing25.md) · [Open and Back](read-card25.md#open-the-parked-draft) · [Split typography](prose25.md) · [Linked group](linked-save25.md) · [Read and Edit](edit-page25.md) · [Form checks](log.md#native-desktop-and-authoring) |
| J1-G.3 | [Import a map, place markers and edit notes beside Map](../docs/architecture/journeys.md#j1-mac-editing) | accepted | gui J1.1 | pending | [Canvas tests](log.md#native-desktop-and-authoring) · [Hidden notes check](log.md#paired-mac-builds) |
| J1-G.4 | [Advance a turn and save conditions together in the encounter editor](../docs/architecture/journeys.md#j1-mac-editing) | accepted | gui J1-S.4 | implemented | [Mounted encounter](initiative25.md) · [Read and Edit](edit-page25.md) · [Encounter comparison regression](log.md#paired-mac-builds) |
| J1-G.5 | [Confirm, cancel and race a reversal in the GM window](../docs/architecture/journeys.md#j1-mac-editing) | accepted | gui J1-H.1 | implemented | [Plans races](plan-reversal25.md) · [Header races](reversal-window25.md) · [Plans confirmation](dev-interactions.md#private-editors) · Mac comparison open |
| J1-G.6 | [Cancel and confirm artwork cleanup and check the partial failure warning](../docs/architecture/journeys.md#j1-mac-editing) | accepted | gui J1-S.7 | implemented | [Settings cleanup](cleanup25.md) · [Cleanup regression](beta-audit.md) |
| J2-U.1 | [Compare shared UI behavior and local customization across Records and Map](../docs/architecture/journeys.md#j2-native-ui) | accepted | gui | implemented | [0.0.26 walk](windows26.md) · [Single-action override](style25.md#one-action) · [Paired styles](style25.md) · [Offscreen checks](dev-linux.md#mounted-editors) · [Dirty editors](../pkg/desktop/appearance_tests.blood) · Mac comparison open |
| J2-U.2 | [Arrange nested panes, tabs and workspaces without campaign edits](../docs/architecture/workspace-checks.md#workspace-changes) | accepted | gui J2-U.1 | pending | [0.0.26 walk](windows26.md) · [Private navigation](workspace-path25.md) · [Source gaps](../docs/audit/native.md) · [First Mac checks](log.md#first-local-increments). Mounted edges checked. Nested moves and cancellation open. |
| J2-U.3 | [Maximize and restore during a CLI edit without losing a draft](../docs/architecture/workspace-checks.md#workspace-changes) | accepted | J2-U.2 J2-L.2 | implemented | [0.0.26 walk](windows26.md) · [Map Focus](map-focus25.md) · [Maximize and restore](maximize25.md) · [Source gaps](../docs/audit/native.md) · No multi-editor Mac run |
| J2-U.4 | [Detach and return the same editor or explicitly dock elsewhere](../docs/architecture/workspace-checks.md#native-hosts) | accepted | J2-U.2 J2-U.6 | pending | [Dirty close](choices25.md#docked-close) · [Source gaps](../docs/audit/native.md) · No multi-editor Mac run |
| J2-U.5 | [Restore private hosts after restart or a monitor change](../docs/architecture/workspace-checks.md#native-hosts) | accepted | J2-U.4 lab | pending | [Restart checks](restore-layout25.md) · [Source gaps](../docs/audit/native.md) · No multi-editor Mac run |
| J2-U.6 | [Retire one native host during input and reject its late callbacks](../docs/architecture/workspace-checks.md#native-hosts) | accepted | gui J2.5 hosts | pending | [Headless return during Quit](puzzle-return25.md) · [Source gaps](../docs/audit/native.md) · No multi-editor Mac run |
| J2-U.7 | [Adapt Records, Map and portrait controls across widths](../docs/architecture/workspace-checks.md#editors) | accepted | J2-U.2 J1-G.2 | pending | [Typing beside Map](maximize25.md#resize-while-typing) · [Plans inspector](plan-inspector25.md) · [Split typography](prose25.md) · [Read and Edit](edit-page25.md) · [NPC identity](identity25.md) · [Page typography](session-page25.md#page-typography) · [Session reading](reading25.md) · [Short panes](choices25.md#short-split-panes) · [Multi-pane Map](sea-glass-trials.md#private-map) · No multi-editor Mac run |
| J2-U.8 | [Guard independent drafts for one record across hosts](../docs/architecture/workspace-checks.md#editors) | accepted | J2-U.4 J2.2 J2.4 J1-G.2 | implemented | [Two-editor replay](sibling-replay25.md) · [Detached Save](detached-save25.md) · [Per-editor state](../pkg/desktop/hosts.blood) · Mac replay, focus and recovery open |

## Service and history privacy

[Real CLI and second subscriber](../docs/architecture/service-checks.md) · [Scoped comparisons](../docs/architecture/journeys.md#j2-history-privacy)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| J2-S.1 | [Compare discovery, replies, compatibility and Settings denial](../docs/architecture/service-checks.md#contract-and-delivery) | accepted | cli gm | implemented | [Service trials](../tests/native/service.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J2-S.2 | [Reject malformed input and prove retry identity](../docs/architecture/service-checks.md#contract-and-delivery) | accepted | cli | implemented | [Service trials](../tests/native/service.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J2-S.3 | [Interrupt bounded transfers and recover a consistent snapshot](../docs/architecture/service-checks.md#contract-and-delivery) | accepted | cli | implemented | [Service reconnect on Linux x86-64](linux-native.md#journey-limits) · [Service trials](../tests/native/service.blood) · [Owner and CLI](log.md#cli-and-owner-integration) · [Two-page watch](beta-audit.md) |
| J2-S.4 | [Deny scope escalation and separate attribution from authority](../docs/architecture/service-checks.md#scope-and-visibility) | accepted | cli caller | implemented | [Service trials](../tests/native/service.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J2-S.5 | [Recover a missed cutoff without losing the journal](../docs/architecture/service-checks.md#scope-and-visibility) | accepted | cli gm | implemented | [Service trials](../tests/native/service.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J2-S.10 | [Discover and browse records and submit a prepared change](../docs/architecture/service-checks.md#record-commands) | accepted | cli J2-S.1 | pending | [CLI trials](../tests/native/cli.blood) · [Earlier checks](log.md#beta-integration). Full comparison open |
| J2-S.11 | [Check per-action map and media rights, denials, retries and revocation](../docs/architecture/map-access.md#scoped-map-checks) | accepted | cli J2-S.1 J2-S.4 J2-S.3 gm sink gui | pending | [Nested Watermill](nested-market25.md) · [Export grants](read-cut25.md#export-one-attachment) · [Worker revocation](paint-cut25.md#revoke-a-moving-job) · [Two uploaders](paint-cut25.md#two-uploaders) · [Pending paint and uploads](paint-cut25.md) · [Restored proof isolation](pin-revoke25.md#copy-only-restore) · [Placement retry](placement-cut25.md) · [Independent readers](read-cut25.md) · [Pin revocation](pin-revoke25.md) · [Named commands](../cmd/campaign/art.blood) · [Linux runs](dev-linux.md#reproductions-and-fixes) · Scope, retry and concurrent edits open |
| J2-A.1 | [Prepare matched visible and mixed histories](../docs/architecture/journeys.md#j2-history-privacy) | accepted | caller | implemented | [Scoped history](../tests/native/authority.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J2-A.2 | [Compare permitted fields, page counts and expansion](../docs/architecture/journeys.md#j2-history-privacy) | accepted | caller | implemented | [Scoped history](../tests/native/authority.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J2-A.3 | [Revoke cursors and checkpoints after access, clear or expiry](../docs/architecture/journeys.md#j2-history-privacy) | accepted | caller gm | implemented | [Independent readers](read-cut25.md) · [Scoped history](../tests/native/authority.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J2-A.4 | [Validate discovery, stable anchors, limits and atomic pages](../docs/architecture/journeys.md#j2-history-privacy) | accepted | caller | implemented | [Scoped history](../tests/native/authority.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J2-A.5 | [Test delayed revocation, token binding and access after reopen](../docs/architecture/journeys.md#j2-history-privacy) | accepted | caller | implemented | [Independent readers](read-cut25.md) · [Scoped history](../tests/native/authority.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |

## Debug and diagnostics checks

[Distribution and privacy](../docs/architecture/diagnostic-checks.md) · [Generated fault](../docs/architecture/presenter-checks.md#using-debug-for-setup)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| J1-S.8 | [Seed and verify disposable fixtures and cancellation cleanup](../docs/architecture/diagnostic-checks.md#disposable-setup) | accepted | debug | implemented | [Debug boundary](../tests/native/debug.blood) · [Rollback](../tests/native/graph.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J2-S.6 | [Exercise one-shot arms, direct denial and distribution exclusions](../docs/architecture/diagnostic-checks.md#release-boundary) | accepted | debug dist | implemented | [Mac bundle, direct denial and fault](log.md#paired-mac-builds) · [Linux ARM64 denial](log.md#linux-arm64-beta). Full isolation gate open |
| J1-S.9 | [Capture large-fixture rollback, held output, restart and retry](../docs/architecture/diagnostic-checks.md#save-and-restart) | accepted | debug sink | implemented | [Debug boundary](../tests/native/debug.blood) · [Rollback](../tests/native/graph.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J2-S.7 | [Compare offline CLI reports and stable media errors](../docs/architecture/diagnostic-checks.md#offline-report) | accepted | dist | implemented | [Mac release CLI and owner-down export](log.md#paired-mac-builds) · [Limits](log.md#integration-review) · [Cleanup and upgrade](beta-audit.md) |
| J2-S.8 | [Bound private logs and reject damaged or unavailable records](../docs/architecture/diagnostic-checks.md#offline-report) | accepted | dist | implemented | [Bounded log checks](../tests/native/diagnostics.blood). [Cross-interface gaps](log.md#integration-review) |
| J2-S.9 | [Verify preview, cancellation, explicit Copy and routing privacy](../docs/architecture/diagnostic-checks.md#copy-in-the-gm-window) | deferred | D J2-S.7 | implemented | [Private reports](../pkg/gmactivity/reports.blood) · [Explicit Copy](../pkg/desktop/window.blood). Clipboard and display QA open |

## Live map checks

[Gestures and workload](../docs/architecture/map-checks.md) · [Follow](../docs/architecture/journeys.md#j2-live-comparisons)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| J1-M.1 | [Commit a single token move or fog batch and retry once](../docs/architecture/map-checks.md#owner-commands) | accepted | cli | implemented | [Map actions](../pkg/maps/package.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| J1-M.2 | [Reverse gestures with dependency guards](../docs/architecture/map-checks.md#owner-commands) | accepted | cli | implemented | [Map actions](../pkg/maps/package.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| gesture-limits | Reject malformed moves and spans and test inverse limits | accepted | cli | implemented | [Map actions](../pkg/maps/package.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| J1-M.3 | [Complete rollback and interrupted multipart recovery](../docs/architecture/map-checks.md#owner-commands) | accepted | gesture-limits debug | implemented | [Map actions](../pkg/maps/package.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| J1-M.4 | [Retry lost Undo and Redo replies without duplicate effects](../docs/architecture/map-checks.md#owner-commands) | accepted | cli | implemented | [Map actions](../pkg/maps/package.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| J2-M.1 | [Privately preview, cancel, race edits and commit once on release](../docs/architecture/map-checks.md#gm-gestures) | accepted | gui | implemented | [GM shell and worker](log.md#beta-integration) |
| J2-M.2 | [Apply CLI fog atomically and recover from missing parts or base](../docs/architecture/map-checks.md#gm-gestures) | accepted | gui | implemented | [Map actions](../pkg/maps/package.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| J2-M.3 | [Compare hand-calculated edge, snap and zoom results](../docs/architecture/map-checks.md#gm-gestures) | accepted | gui J3-V.1 J3-V.2 | implemented | [Mounted Live](edge-mounted25.md) · [Live edge](edge-live25.md) · [Edge walk](edge25.md) · [GM shell and worker](log.md#beta-integration) · [Limited reveal](scope25.md) · Mac input and physical projector open |
| J3-M.1 | [Measure Mac gesture traffic, latency and zero static redraws separately](../docs/architecture/map-checks.md#workload-budget) | accepted | gui J3-V.5 | manual | Extended measurements · [Deferred checks](log.md#deferred-and-manual-checks) |

## Map authoring checks

[Proposed Mill Lane trial](../docs/architecture/map-authoring-checks.md) · [Public artwork](../docs/architecture/presenter.md#editable-maps)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| J1-M.5 | [Revise independent inn copies and their connected entrances](../docs/architecture/map-authoring-checks.md#parts-and-roads) | proposed | authoring | implemented | [Proposal workflow](../pkg/gmauthor/panel.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| J1-M.6 | [Keep flat artwork, site cleanup and media aligned](../docs/architecture/map-authoring-checks.md#parts-and-roads) | proposed | authoring | implemented | [Proposal workflow](../pkg/gmauthor/panel.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| J1-M.7 | [Refit roads around protected details and verify passage](../docs/architecture/map-authoring-checks.md#parts-and-roads) | proposed | authoring | implemented | [Proposal workflow](../pkg/gmauthor/panel.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| J1-M.8 | [Reject stale plans and review shared path repairs](../docs/architecture/map-authoring-checks.md#apply-and-reverse) | proposed | authoring | implemented | [Proposal workflow](../pkg/gmauthor/panel.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| apply-rollback | Inject precommit failure during a structural change | proposed | authoring debug | implemented | [Structural changes and reversal](../pkg/engine/commit.blood) · [Rollback and retry](log.md#paired-mac-builds). Full Mill Lane trial open |
| J1-M.9 | [Reverse complete repairs and reject stale retries](../docs/architecture/map-authoring-checks.md#apply-and-reverse) | proposed | authoring apply-rollback | implemented | [Structural changes and reversal](../pkg/engine/commit.blood) · [Rollback and retry](log.md#paired-mac-builds). Full Mill Lane trial open |
| J2-M.4 | [Search locally, adapt a proposal and deny bypasses](../docs/architecture/map-authoring-checks.md#tools-and-the-open-window) | proposed | authoring caller | implemented | [Proposal workflow](../pkg/gmauthor/panel.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| J2-M.5 | [Review plans in Map and recover privately while typing](../docs/architecture/map-authoring-checks.md#tools-and-the-open-window) | proposed | authoring gui | implemented | [GM shell and worker](log.md#beta-integration) |
| J2-M.6 | [Hand off a scoped plan and reconcile lost Apply replies](../docs/architecture/map-authoring-checks.md#tools-and-the-open-window) | proposed | authoring caller | implemented | [Proposal workflow](../pkg/gmauthor/panel.blood) · [Desktop integration](log.md#native-desktop-and-authoring) |
| J3-M.2 | [Compare public pixels and metadata with different hidden routes](../docs/architecture/map-authoring-checks.md#player-artwork) | proposed | authoring sink | implemented | [Two hidden paths at the ordered sink](log.md#paired-mac-builds). Generated and physical checks open |

## Layers and terrain

[Watermill fixture](../docs/architecture/map-art-checks.md#watermill-fixture) · [Live gestures](#live-map-checks) · [Structural proposals](#map-authoring-checks)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| J1-M.10 | [Reorder nested artwork and reopen independent copies](../docs/architecture/map-art-checks.md#watermill-fixture) | accepted | gm J1-S.7 J1-H.1 | pending | [Nested Watermill](nested-market25.md) |
| J1-M.11 | [Check layer grants, denials and whole-edit recovery](../docs/architecture/map-art-checks.md#watermill-fixture) | accepted | J1-M.10 J1-S.6 J2-S.3 J2-S.4 debug | pending | [Nested Watermill](nested-market25.md) · [Two uploaders](paint-cut25.md#two-uploaders) · [Pending paint and uploads](paint-cut25.md) |
| J1-M.12 | [Compare coverage, blending, erasure and seams against an independent raster](../docs/architecture/map-art-checks.md#stroke-oracle) | accepted | J1-M.10 | implemented | [Linux raster](stroke25.md) · [Terrain checks](../pkg/engine/terrain_tests.blood) · [Tile-edge pixels](dev-interactions.md#generated-process-checks) · Repeat on Mac |
| J1-M.13 | [Check stroke grants, tile retention and recovery](../docs/architecture/map-art-checks.md#stroke-oracle) | accepted | J1-M.11 J1-M.12 J1-M.1 J1-M.3 | pending | [Worker revocation](paint-cut25.md#revoke-a-moving-job) · [Pending paint and uploads](paint-cut25.md) · [Two campaigns and a restore](brush-copy25.md) · [Saved tile reversals](stroke25.md) · [Grant and reversal cases](dev-interactions.md#owner-and-ordinary-cli) · Combined recovery checks open |
| J1-M.14 | [Preserve transparent sources through import, restore and reimport](../docs/architecture/source-art.md#transparent-import-checks) | accepted | J1-S.10 J1-S.7 J2-S.11 J1-G.3 | pending | [Failed copy and retry](overlap25.md#refuse-a-copy-and-retry) · [Pending paint and uploads](paint-cut25.md) · [PNG vectors](qualification25.md#transparent-sources). Verify limits, previews, scaling, retention and player pixels. |
| J2-M.7 | [Organize Watermill, verify locks and cancel layer edits](../docs/architecture/map-art-checks.md#visible-map-editing) | accepted | gui J1-G.3 J3-M.3 | pending | [Nested owner edits](nested-market25.md) · Mounted lock and cancel checks open |
| J2-M.8 | [Paint and cancel at two zooms while preserving live map edits](../docs/architecture/map-art-checks.md#visible-map-editing) | accepted | J2-M.7 J2-M.1 J2-L.2 J3-M.4 | pending | [Mounted selection](dev-interactions.md#private-editors) · [Stroke preview](../pkg/gmmap/stroke_tests.blood) · Verify visible editing and CLI conflict on Mac |
| J2-M.9 | [Measure large stacks and fill, resync and reopen a full terrain leaf](../docs/architecture/map-art-checks.md#visible-map-editing) | accepted | J2-M.8 | pending | [Full leaf engine case](../pkg/engine/terrain_fill_tests.blood) · Mounted measurements open |
| J3-M.3 | [Compare eligible artwork and invalidate stale layer order](../docs/architecture/map-art-checks.md#player-pixels) | accepted | J1-M.11 sink J1-M.14 | implemented | [Static delivery and Undo](layers25.md) · [PNG overlap](overlap25.md) · Repeat on Mac and the physical display. |
| J3-M.4 | [Keep private paint, exposed ground and fog out of unapproved deliveries](../docs/architecture/map-art-checks.md#player-pixels) | accepted | J3-M.3 J1-M.13 | implemented | [Linux tile pixels and orders](seam25.md) · [Watermill underlay pairs](dev-interactions.md#generated-process-checks) · Repeat on Mac and physical display |

## Record previews and proposals

[Fixture and evidence](../docs/architecture/record-checks.md#the-ferry-fixture) · [Linked records](#q05) · [Draft conflicts](#q18)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| J2-C.1 | [Filter saved summaries and reject stale or hidden targets](../docs/architecture/record-checks.md#preview-a-saved-link) | accepted | sink J1-S.3 J2-S.4 | implemented | [Preview permissions](read-card25.md) |
| J2-C.2 | [Preview and return by pointer, keyboard and VoiceOver](../docs/architecture/record-checks.md#preview-a-saved-link) | accepted | gui J1-G.2 J2-C.1 J2-U.8 | implemented | [Keyboard landing](link-landing25.md) · [Open and Back](read-card25.md#open-the-parked-draft) · [Read and Edit](edit-page25.md) · [Session reading](session-page25.md) · [Two saved links](ferry25.md) · [Link focus](link25.md#keyboard-contrast) · [Placement](link25.md) · [Linked session](review25.md) · [Mounted preview](../pkg/desktop/preview_tests.blood) · [Tab and Escape](dev-interactions.md#private-editors) · Repeat with VoiceOver on Mac |
| J2-C.3 | [Preserve typing across target changes, loss and reconnect](../docs/architecture/record-checks.md#preview-a-saved-link) | accepted | J2-C.2 J2.2 J2.4 | pending | [Incoming link edits](revise-link25.md) · [Held preview reply](read-card25.md#lose-the-subscription) · [Read and Edit](edit-page25.md) · [Composition and typed links](dev-interactions.md#private-editors) · Expired watch, permission changes and Mac input still open |
| J1-R.1 | [Offer, reopen, revise, withdraw and reject without editing content](../docs/architecture/record-checks.md#submit-and-decide) | accepted | gm J1-S.3 J2-S.10 J2-S.4 | implemented | [Linux runs](dev-linux.md#reproductions-and-fixes) · [Proposal process cases](../tests/native/proposals.blood) |
| J1-R.2 | [Accept one exact candidate and guard competing decisions](../docs/architecture/record-checks.md#submit-and-decide) | accepted | J1-R.1 J1-H.1 | implemented | [Linux runs](dev-linux.md#reproductions-and-fixes) · [Proposal process cases](../tests/native/proposals.blood) |
| J1-R.3 | [Refuse stale bases and recover offers and acceptance exactly once](../docs/architecture/record-checks.md#submit-and-decide) | accepted | J1-R.2 J1-S.6 debug | implemented | [Linux runs](dev-linux.md#reproductions-and-fixes) · [Proposal process cases](../tests/native/proposals.blood) |
| J2-R.1 | [Check ordinary and trusted permissions, pages, revocation and limits](../docs/architecture/record-checks.md#authority-and-the-gm-window) | accepted | J1-R.1 J2-S.3 J2-A.5 | pending | [Held check](inspect29.md#what-remains) · [Delegated offers](offer-rights25.md) · [Scope and limits](review25.md) |
| J2-R.2 | [Review in Records through a concurrent edit and draft conflict](../docs/architecture/record-checks.md#authority-and-the-gm-window) | accepted | gui J1-G.2 J2.3 J2.4 J3-R.1 J2-U.8 | pending | [Blocked and accepted](review25.md#focus-after-a-decision) · [Decision sheet](decision25.md) · [In-process controls](../pkg/desktop/proposals_tests.blood) · [Mounted run](dev-interactions.md#private-editors) · [Visible trial](../tests/native/README.md#visible-private-editing) pending on Mac |
| J3-R.1 | [Distinguish an offer from a commit on a reviewed dependency](../docs/architecture/record-checks.md#player-isolation) | accepted | sink J1-R.3 J2-R.1 | implemented | [Public label](proposal-loss25.md#identical-public-pixels) · [Control loss](proposal-loss25.md) · [Linux runs](dev-linux.md#reproductions-and-fixes) · [Proposal process cases](../tests/native/proposals.blood) |

## Observe an agent

[Real Mac GM editor](../docs/architecture/journeys.md#j2-observe-an-agent) · [Follow and Activity](../docs/architecture/journeys.md#j2-live-comparisons)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| J2.1 | [Observe the CLI rename without stealing focus](../docs/architecture/journeys.md#j2-observe-an-agent) | accepted | gui | implemented | [No-edit controls](reconnect25.md#no-edit-controls) · [Mounted reconnect](reconnect25.md) · [GM shell and worker](log.md#beta-integration) |
| J2.2 | [Recover missing edits by replay or snapshot with drafts intact](../docs/architecture/journeys.md#j2-observe-an-agent) | accepted | gui | implemented | [Queue pressure](reconnect25.md#queue-pressure) · [Lost snapshot and actions](reconnect25.md#combined-run) · [GM shell and worker](log.md#beta-integration) |
| J2.3 | [Reconcile uncertain submissions while retaining later typing](../docs/architecture/journeys.md#j2-observe-an-agent) | accepted | gui | implemented | [Reconciliation, retry and draft feedback](save25.md) · [GM shell and worker](log.md#beta-integration) |
| J2.4 | [Preserve conflicting edits and isolate drafts after epoch change](../docs/architecture/journeys.md#j2-observe-an-agent) | accepted | gui | implemented | [Field comparison](conflict-fields25.md) · [GM shell and worker](log.md#beta-integration) |
| J2.5 | [Attach in both launch orders, replace control safely and close drafts](../docs/architecture/journeys.md#j2-observe-an-agent) | accepted | gui | pending | [GM shell and worker](log.md#beta-integration) · [Additional hosts untested](../docs/audit/native.md) |
| J2-L.1 | [Emphasize visible changes with one selectable target](../docs/architecture/journeys.md#j2-live-comparisons) | accepted | gui | implemented | [GM shell and worker](log.md#beta-integration) |
| J2-L.2 | [Keep offscreen and typing feedback quiet with a current pin](../docs/architecture/journeys.md#j2-live-comparisons) | accepted | gui | implemented | [Mounted reconnect](reconnect25.md) · [GM shell and worker](log.md#beta-integration) |
| J2-L.3 | [Check cue timing, hover and keyboard focus](../docs/architecture/journeys.md#j2-live-comparisons) | accepted | gui | implemented | [GM shell and worker](log.md#beta-integration) |
| J2-L.4 | [Coalesce bursts while retaining separate Activity replays](../docs/architecture/journeys.md#j2-live-comparisons) | accepted | gui | implemented | [GM shell and worker](log.md#beta-integration) |
| J2-L.5 | [Exercise reduced motion, Follow off and rejected commands](../docs/architecture/journeys.md#j2-live-comparisons) | accepted | gui | implemented | [GM shell and worker](log.md#beta-integration) |
| J2-L.6 | [Keep catch-up quiet until the first new edit](../docs/architecture/journeys.md#j2-live-comparisons) | accepted | gui | implemented | [Mounted reconnect](reconnect25.md) · [GM shell and worker](log.md#beta-integration) |
| follow-lab | Capture Follow and any inspector messages in the lab | accepted | gui | manual | [Hidden Follow cue](log.md#beta-integration). Full message capture and video remain manual |
| J2-L.7 | [Film distribution routing while paused and running](../docs/architecture/journeys.md#j2-live-comparisons) | accepted | follow-lab lab | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| J2-L.8 | [Replay a historical move once on Map or fall back to text](../docs/architecture/journeys.md#j2-live-comparisons) | accepted | gui | implemented | [Replay contrast](replay-contrast25.md) · [Two-editor replay](sibling-replay25.md) · [Activity and conflict](private-edit25.md) · [Replay and return](dev-interactions.md#private-editors) · [Recording](sea-glass-trials.md#activity-and-replay) · Native clipping, host and camera trials open · [Access loss](sea-glass25.md#map) |
| J2-L.9 | [Focus and pin live Activity inside one workspace without editor reflow](../docs/architecture/journeys.md#j2-live-comparisons) | accepted | gui | implemented | [Two-editor replay](sibling-replay25.md) · [Activity and conflict](private-edit25.md) · [Mounted panel focus](dev-interactions.md#private-editors) · [Recorded pin move](sea-glass-trials.md#activity-and-replay) · Verify actual Mac focus, typing and accessibility · [Mounted keyboard](sea-glass25.md#activity) |
| J2-L.10 | [Keep the selected revision in an inspector or verify no detached window opens](../docs/architecture/journeys.md#j2-live-comparisons) | accepted | gui | implemented | [Inline inspector](../pkg/gmactivity/view.blood). Optional detached window unsupported |

## Reveal a clue

Keep [J3](../docs/architecture/journeys.md#j3-reveal-a-clue) as one procedure.
Record each numbered step separately against its journeys.md Git blob and
the [fixture specification](../docs/architecture/presenter-checks.md#reproducible-trial).
Use the real CLI, trusted test GM, owner and ordered sink without Debug or generated inputs.

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| J3/1 | Deny unsafe input and ordinary controls, hold A and reveal reviewed B | accepted | sink | implemented | [J3.1-controls](log.md#paired-mac-builds) · [Fixed actions](../tests/native/reveal.blood) |
| J3/2 | Invalidate every dependency change and require fresh review | accepted | sink | implemented | [J3.2-visibility](log.md#paired-mac-builds) · [Earlier variants](log.md#cli-and-owner-integration) |
| J3/3 | Race Resume against a dependent edit in both orders | accepted | sink | implemented | [J3.3-edit](log.md#paired-mac-builds) · [Earlier variants](log.md#cli-and-owner-integration) |
| J3/4 | Reject stale approvals, continue A and acknowledge identical reveals | accepted | sink | implemented | [J3.4-identical-resume](log.md#paired-mac-builds) · [Earlier variants](log.md#cli-and-owner-integration) |
| J3/5 | Stop safely on loss, stale frames, timeouts and expired leases | accepted | sink | implemented | [J3.5-paused](log.md#paired-mac-builds) · [Earlier variants](log.md#cli-and-owner-integration) |
| J3/6 | Hold A on data loss and require fresh Publish after player loss | accepted | sink | implemented | [Replacement ACK](replacement25.md) · [J3.6-snapshot](log.md#paired-mac-builds) · [Earlier variants](log.md#cli-and-owner-integration) |
| J3/7 | Keep control alive without data clients and shut down safely | accepted | sink | implemented | [Headless reveal](../tests/native/reveal.blood) · [Owner and CLI](log.md#cli-and-owner-integration) |
| J3 | [Complete the deterministic clue procedure](../docs/architecture/journeys.md#j3-reveal-a-clue) | accepted | J3/1 J3/2 J3/3 J3/4 J3/5 J3/6 J3/7 | implemented | [28 fixed cases on Linux x86-64](linux-native.md#journey-limits) · [Headless cases](log.md#cli-and-owner-integration) · [Paired smoke and limits](log.md#paired-mac-builds) |
| J3-V.1 | [Move with distance, cancel or commit once](../docs/architecture/live-checks.md#approved-motion) | accepted | sink J1-M.1 J1-M.3 | implemented | [Mounted Live](edge-mounted25.md) · [Live edge](edge-live25.md) · [Lost reply](release25.md) · [Held Move and ruler](motion25.md#held-ruler) · [Linux runs](dev-linux.md#reproductions-and-fixes) · [Ordered motion](../tests/native/motion.blood) · Visible and physical tests open |
| J3-V.2 | [Reveal only reviewed cells progressively and undo the stroke](../docs/architecture/live-checks.md#approved-motion) | accepted | sink J1-M.2 J1-M.4 J1-M.1 J1-M.3 | implemented | [Mounted Live](edge-mounted25.md) · [Live edge](edge-live25.md) · [Restricted edge](scope25.md) · [Mounted Reveal](reveal25.md) · [Linux runs](dev-linux.md#reproductions-and-fixes) · [Ordered motion](../tests/native/motion.blood) · Visible and physical tests open |
| J3-V.3 | [Reject private inputs, revoked rights and unapproved paths](../docs/architecture/live-checks.md#ordering-and-loss) | accepted | J3-V.1 J3-V.2 J2-S.1 | implemented | [Linux runs](dev-linux.md#reproductions-and-fixes) · [Ordered motion](../tests/native/motion.blood) · Visible and physical tests open |
| J3-V.4 | [Race Pause against samples and release, then revoke on loss](../docs/architecture/live-checks.md#ordering-and-loss) | accepted | J3-V.3 J3 return-policy | implemented | [Mounted interruption](interrupt25.md) · [Linux runs](dev-linux.md#reproductions-and-fixes) · [Ordered motion](../tests/native/motion.blood) · Visible and physical tests open |
| J3-V.5 | [Confirm black, reject old controls and require fresh Publish after Blank](../docs/architecture/live-checks.md#ordering-and-loss) | accepted | J3-V.4 | implemented | [Mounted interruption](interrupt25.md) · [Linux runs](dev-linux.md#reproductions-and-fixes) · [Ordered motion](../tests/native/motion.blood) · Visible and physical tests open |
| J3-V.6 | [Check image-only default, caption approval, reset and portrait return](../docs/architecture/live-checks.md#introduce-an-npc) | accepted | sink J3 J3-V.5 name-default | implemented | [Inspect in place](slot25.md) · [Caption focus](caption25.md) · [Live and return](introduction25.md) · [Mounted preview](portrait25.md) · [Linux runs](dev-linux.md#reproductions-and-fixes) · [Portrait variants and return](../tests/native/portrait.blood) · Mac and projector open |

## Generated replay

[Real process driver](../docs/architecture/presenter-checks.md#drive-real-processes) · [Manifest, shrinking and replay](../docs/architecture/presenter-checks.md#qualification-and-replay)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| driver | Pin the native driver, fresh fixture, manifest and ordered oracle | accepted | sink model | manual | [Fixed cases on Linux x86-64](linux-native.md#journey-limits) · [Fixed process oracle](../tests/native/capture.blood) exists. Generated replay deferred |
| leak-linux | Detect a planted Stage leak, shrink and replay twice on Linux, then pass clean | accepted | driver runner-linux | manual | Generated external process replay · [Deferred checks](log.md#deferred-and-manual-checks) |
| leak-mac | Repeat the planted leak and clean control on macOS | accepted | driver runner-mac | manual | Generated external process replay · [Deferred checks](log.md#deferred-and-manual-checks) |
| J3-T.1 | [Reject drift, compare manifests and qualify both targets](../docs/architecture/presenter-checks.md#qualification-and-replay) | accepted | leak-linux leak-mac | manual | [Generated process evidence](dev-linux.md#generated-checks) · Repeat matched builds on Linux and Mac. Gate E open |
| J3-T.2 | [Observe required generated clue paths, denials and fog reversal](../docs/architecture/presenter-checks.md#qualification-and-replay) | accepted | E | manual | [Generated process evidence](dev-linux.md#generated-checks) · Repeat matched builds on Linux and Mac. Gate E open |
| J3-T.3 | [Run a separately pinned Mill Lane generation model](../docs/architecture/presenter-checks.md#qualification-and-replay) | proposed | E authoring | manual | Generated external process replay · [Deferred checks](log.md#deferred-and-manual-checks) |
| J3-T.4 | [Generate private edits, denials and reviewed reveals on both targets](../docs/architecture/presenter-checks.md#qualification-and-replay) | accepted | E J3-M.4 J2-C.1 J3-R.1 | manual | [Paired Linux traces](dev-interactions.md#generated-process-checks) · Repeat on matched Linux and macOS binaries |
| J3-T.5 | [Generate authorized motion, late samples and portrait choices](../docs/architecture/presenter-checks.md#qualification-and-replay) | accepted | E J3-V.4 J3-V.6 | manual | [Generated gestures and receiver faults](dev-interactions.md#live-replay). Repeat on both matched targets |
| fault-replay | [Generate a small-fixture rollback and recreate the arm on replay](../docs/architecture/presenter-checks.md#using-debug-for-setup) | proposed | E debug | manual | Generated external process replay · [Deferred checks](log.md#deferred-and-manual-checks) |

## Physical output and puzzles

[Distribution video and separate lab captures](../docs/architecture/display.md) · [Helper confinement](../docs/architecture/puzzles.md#puzzle-checks)

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| timing | Measure loss to blank, expiry and delayed renewals with timing error | accepted | lab | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| J3-D.1 | [Refuse unsafe routes and confirm an initially blank display](../docs/architecture/display.md#physical-checks) | accepted | lab | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| J3-D.2 | [Compare approved clues and GM-only operations while paused](../docs/architecture/display.md#physical-checks) | accepted | lab | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| J3-D.3 | [Interrupt routing and processes and require fresh publication](../docs/architecture/display.md#physical-checks) | accepted | lab | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| J3-D.4 | [Hold static A during private gestures and publish the complete clue](../docs/architecture/display.md#live-map-checks) | accepted | lab | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| J3-D.5 | [Reject flashes on reconnect and check blanking while paused](../docs/architecture/display.md#live-map-checks) | accepted | lab timing | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| J3-D.6 | [Observe static views for 30 minutes and correlate lab counters](../docs/architecture/display.md#live-map-checks) | accepted | lab | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| J3-D.7 | [Film private Mill Lane edits, display loss and blank recovery](../docs/architecture/display.md#live-map-checks) | proposed | D authoring | manual | Physical Mac, audience observer and projector required · [Deferred checks](log.md#deferred-and-manual-checks) |
| J3-D.8 | [Film private layers, paint, previews, proposals and blank recovery](../docs/architecture/display.md#private-editing) | accepted | D J2-M.8 J2-C.3 J2-R.2 | manual | Distribution Mac, observer and physical projector required · [Evidence gap](log.md#native-editing-evidence-gap) |
| J3-D.9 | [Protect two GM displays and a separate projector](../docs/architecture/display.md#physical-checks) | accepted | lab J2-U.5 J3-V.5 | manual | [Current routing limit](../docs/audit/routing.md). Physical Mac, observer and paired lab required |
| J3-D.10 | [Observe motion, Pause holding the publication and deliberate Blank on a physical display](../docs/architecture/display.md#live-map-checks) | accepted | lab J3-V.5 J2-M.3 J3-D.9 | manual | [Current routing limit](../docs/audit/routing.md). Physical Mac, observer and paired lab required |
| J3-D.11 | [Film portraits, names, safe return and loss](../docs/architecture/display.md#live-map-checks) | accepted | lab J3-V.6 J3-D.9 | manual | [Current routing limit](../docs/audit/routing.md). Physical Mac, observer and paired lab required |
| J3-P.1 | [Deny forbidden operations and confirm process and profile cleanup](../docs/architecture/puzzles.md#puzzle-checks) | accepted | helper | implemented | [Native helper checks](native-puzzles.md) · [Confinement probe](../tests/native/sandbox.blood). Full H open |
| J3-P.2 | [Reuse private setups, show only a reviewed board and save a result separately](../docs/architecture/puzzles.md#puzzle-checks) | accepted | D H | implemented | [Interrupted return](puzzle-return25.md) · [GM and Presenter checks](native-puzzles.md) · [Release reuse](../tests/native/puzzles.blood). Full H and physical D open |

## Blood verification

[One model per contract](../docs/architecture/verification.md) · [Release probes](../docs/research/blood-verification.md) · [Actual process boundaries](../docs/architecture/presenter-checks.md#test-channels)

Use pinned Blood with verdict caching disabled. Keep verification code test-only.
Run targeted regressions in development and a periodic smoke suite in CI.
Keep exhaustive, sampled and incomplete observations separate.

| ID | Work | Scope | Needs | State | Evidence or blocker |
| --- | --- | --- | --- | --- | --- |
| runner-mac | Qualify the released runner, library and child probe on macOS arm64 | accepted | - | manual | [Historical 0.0.23 result](log.md#blood-v0023). Repeat [the current probes](blood26.md#released-runner) on Apple Silicon. |
| runner-linux | Repeat runner, library and child probes on Linux | accepted | - | implemented | [Debian 0.0.26 runner, child and library](blood26.md#released-runner). Matching CI open. |
| model | Explore finite Presenter states, including denial replies, silence and progress | proposed | - | implemented | [Native model and adapter](../tests/verification/README.md) · [Separate evidence](log.md#separate-evidence-streams) |
| conform | Compare observed replies and complete output intervals after reset | proposed | model | implemented | [Native model and adapter](../tests/verification/README.md) · [Separate evidence](log.md#separate-evidence-streams) |
| walks | Exercise alternate model histories and mandatory generated paths | proposed | model | implemented | [Native model and adapter](../tests/verification/README.md) · [Separate evidence](log.md#separate-evidence-streams) |
| wire-properties | Compare frame and cursor properties to explicit protocol rules | proposed | - | manual | [Sampled properties](log.md#native-package-and-owner) · [Fog grid](../pkg/maps/oracle_tests.blood). Extended differential checks deferred |
| fog-properties | Compare generated strokes against an independent cell grid | proposed | - | manual | [Sampled properties](log.md#native-package-and-owner) · [Fog grid](../pkg/maps/oracle_tests.blood). Extended differential checks deferred |
| schedules | Check both race orders against independent expected events and replay mutants | proposed | model | implemented | [Replacement ACK](replacement25.md) · [Two pure pairs](../docs/audit/concurrency.md) · [Mac migration](log.md#blood-v0023) · [Linux event assertions and fault control](log.md#linux-toolchain-and-race-controls). No general explorer or OS scheduling claim |
| histories | Test recorded owner races for a legal serial order and reconcile uncertain calls | proposed | cli | manual | Extended model and history analysis · [Deferred checks](log.md#deferred-and-manual-checks) |
