# Which work comes first?

[Architecture](README.md) · **Deliver a usable beta.** Build on the owner, storage and both CLIs. Finish the native GUI, player and puzzle workflows. Debug never ships. The [queue](../../PROGRESS/queue.md) and [gates](gates.md) track evidence prerequisites. Deferred checks carry no passing credit and do not block feature work.

## Backend and CLI first

The [build](../../scripts/build.sh) produces the owner and ordinary CLI on both targets.
Mac builds also include the launcher, native GM and player windows and puzzle helper.
Only the dev build includes the Debug CLI and lab owner. The same [engine](../../pkg/engine/dispatch.blood)
handles edits and [Presenter](../../pkg/presenter/owner.blood) controls.
Use [focused tests](verification.md) and occasional real smoke runs during beta.
The table preserves the criteria for full acceptance.

| Stage | Qualification prerequisites | Exit evidence |
| --- | --- | --- |
| Local owner | B on Linux and macOS | [Lock replacement](owner.md#hold-ownership), peer checks, shutdown and both launch orders with test peers. Repeat with the real CLI below. |
| Durable campaign | Owner and T | Check [creation and admission](migration.md#format-and-compatibility). Run [J1.1–3](journeys.md#j1-save-and-reopen), [owner history checks](journeys.md#j1-history-controls), [J1-S.3–4](storage-checks.md#guarded-records) and [J1-S.5–7](storage-checks.md#recovery-and-media) with test peers. Use the [test GM](presenter-checks.md#test-channels) for clears. Exercise staged media later with Presenter. Run J1.4 per [admitted reader](migration.md) separately. |
| Regular CLI | Durable campaign | Run [package races and standalone edits](storage-checks.md#one-owner), [service checks](service-checks.md) with a trusted test GM, [offline export](diagnostic-checks.md#offline-report) on a distribution build and [map commands](map-checks.md#owner-commands). J2-S.4 and [scoped history](journeys.md#j2-history-privacy) need proven caller binding. Verify [historical access](history.md#historical-access) after reopen. Inject rollback later with Debug. |
| Dev-only Debug CLI | Regular CLI and isolated test owner | [Seed disposable fixtures](diagnostic-checks.md#disposable-setup). Arm a named fault, exercise the real CLI, complete J1-M.3 rollback and [prove direct denial](diagnostic-checks.md#release-boundary) on ordinary development and distribution endpoints. No GUI or projector needed. |
| Headless Presenter | Backend, CLI, trusted GM channel and ordered test sink | [J3](journeys.md#j3-reveal-a-clue) and the [J1-S.7 staged media case](storage-checks.md#recovery-and-media) without Debug, then [save failure through restart](diagnostic-checks.md#save-and-restart) with Debug. |

Include the [record command walkthrough](service-checks.md#record-commands)
and [artwork, backup and restore](storage-checks.md#cli-artwork-and-backup)
in regular CLI acceptance on both targets. Keep these results separate from
the Mac window checks below.

**Expanded presentation.** Extend the trusted channel and ordered sink for reviewed interaction bounds, black readiness and [Pause and Blank fences](presenter.md#serialized-transitions). Recheck the seven still-scene steps. After guarded map edits exercise [J3-V.1–5](live-checks.md) and then qualify [image-only portraits, opt-in captions and return](npc-projection.md). Require [J3-T.5](presenter-checks.md#qualification-and-replay) only for full generated qualification after E.

**Generated qualification.** After B/T, exercise the owner, CLI, trusted GM
and ordered sink. Qualify E with the planted leak on both targets. The
[Linux replay](../../PROGRESS/dev-linux.md#generated-checks) covers only the
named build and fixture. After E require [generated paths](presenter-checks.md#qualification-and-replay)
including J3-T.4–5. The [small Debug fault trial](presenter-checks.md#using-debug-for-setup)
remains proposed. Neither exercise gates direct J3, the Blood GUI or D.

## GUI and the table

The [GM view contract](../../pkg/gmview/types.blood) defines private state,
requested effects and correlated replies. The [native desktop](../../pkg/desktop/window.blood)
connects it to the owner. Keep manual acceptance separate from implementation.

- **Mac editing.** After both CLIs, headless Presenter and R, check the [launcher, Records, Map, encounter, reversal and cleanup workflows](journeys.md#j1-mac-editing). After the Records pilot, exercise [private statblocks and repeated combatants](statblocks.md). Record [visual comparisons and behavior tests](verification.md#ui-completion) for each affected UI, including proposed workflows under review. Keep their scope unchanged.
- **Shared editing.** With the same prerequisites run [J2](journeys.md#j2-observe-an-agent), [Follow](journeys.md#j2-live-comparisons), [gestures and sampling](map-checks.md#gm-gestures) and the Settings UI for [J1-H.2–3](journeys.md#j1-history-controls). Repeat [Pause, edits and Resume](journeys.md#gm-publication) with the ordered sink. Capture J2-L.7 messages here and repeat on physical D.
- **In-person play.** Recheck [distribution exclusions](diagnostic-checks.md#release-boundary) and run [physical D](display.md#physical-checks) on a distribution build, including [independent blanking and timing](display.md#loss-and-timing), [J2-L.7 and any inspector routing](journeys.md#j2-live-comparisons). Include [three displays, visible motion and portrait return](display.md#live-map-checks) after the new host and sink checks. Measure [idle, reveal and recovery](map-checks.md#workload-budget) separately.
- **Puzzle and Copy acceptance.** Qualify the [puzzle helper](puzzles.md#puzzle-checks) under H before testing a puzzle still on the projector after D. Verify the [Copy button](diagnostic-checks.md#copy-in-the-gm-window) against CLI export with the same physical safeguards.

Neither deterministic J3 nor Mac checks need to wait for E. Keep all three [evidence streams](matrix.md#evidence-rules) separate. [Representative campaign review](migration.md#representative-campaign-review) requires separate authorization.

### Native UI foundation

1. Preserve the [existing source paths](../audit/README.md). Probe [R](gates.md) with two hosts and late callbacks before integration. Before detaching replace the fixed window binding with a [private host registry](windows.md) and prove safe placement while hidden. Never loosen the two-screen limit on its own.
2. Apply [shared primitives and accessible roles](visuals.md) across Records and Map for [Q58](matrix.md#q58). Run [J2-U.1](journeys.md#j2-native-ui) before claiming reuse. Connect stable editor identities and the shared client before allowing independent drafts on one row.
3. Exercise [Q59 workspaces](workspaces.md) and [Q03 native hosts](windows.md) in [J2-U.2–8](workspace-checks.md). The [host registry](../../PROGRESS/queue.md#prerequisites) and J2-U.6 precede detach. Q03 and Q59 share the resulting witnesses. A single-window split can proceed independently. Repeat command search, conflict review, replay and private editing with hidden and detached siblings. Keep the [physical display gate](display.md) separate.

## Linked records and review

These accepted workflows can proceed independently. Keep the existing
[guarded CLI edits](service-checks.md#record-commands) and [draft checks](journeys.md#j2-observe-an-agent).

- **[Q56](matrix.md#q56)** builds on Q05. Prove [filtered reads](record-checks.md#preview-a-saved-link)
  with linked records and scoped callers. Then verify the running Records
  window through keyboard use, navigation and interrupted editing.
- **[Q57](matrix.md#q57)** starts with [offer persistence and atomic acceptance](record-checks.md#submit-and-decide)
  using the CLI and trusted test GM. Test [access and competing edits](record-checks.md#authority-and-the-gm-window),
  crash recovery and [player isolation](record-checks.md#player-isolation)
  before comparing the Mac review flow. A live draft conflict and a
  structural proposal keep their separate resolution paths.

## Layers and terrain

1. Qualify caller binding, per-operation discovery, guards, media rights and [scoped ordinary commands](map-access.md#scoped-map-checks) as each becomes available. Check [alpha admission, transfer and reopen](source-art.md#transparent-import-checks) before depending on transparent inputs.
2. With the CLI and trusted test GM, prove [Q54](matrix.md#q54) on flat maps.
   Verify [ordering, independent copies, rollback and recovery](map-art-checks.md#watermill-fixture).
   Permit authorized private edits. Deny ungranted changes, public eligibility and structural Apply through the ordinary path.
3. Build [Q55](matrix.md#q55) on those targets. Compare with the
   [independent raster](map-art-checks.md#stroke-oracle), including
   clipping, mixed textures, lost replies and offline reopen.
4. For each workflow, check [public pixels](map-art-checks.md#player-pixels)
   at the ordered sink before [Mac interaction and performance](map-art-checks.md#visible-map-editing).
   Layers can qualify separately from paint. Neither depends on structural
   authoring or a library.

## Player checks for private editing

Before a complete privacy claim, repeat the new map and record cases in
[generated process trials](presenter-checks.md#qualification-and-replay)
after E and [distribution projector trials](display.md#private-editing)
after D. Record both separately from the direct owner and Mac interactions.
Keep the original clue pilot, gate definitions and seven J3 steps intact.

## Map authoring

Build on [structural edits](../../pkg/structure/editing.blood) and [road fitting](../../pkg/roads/fit.blood). Preserve the [live gesture checks](map-checks.md) throughout.

1. **Owner and CLI.** After B/T, use disposable fixtures for [parts, links and refits](map-authoring-checks.md#parts-and-roads). With the regular CLI and a trusted test GM, check [scoped search and handoff in J2-M.4 and J2-M.6](map-authoring-checks.md#tools-and-the-open-window) and [atomic Apply and reversal](map-authoring-checks.md#apply-and-reverse). Repeat rollback with dev-only Debug.
2. **Headless Presenter.** Compare [public artwork](map-authoring-checks.md#player-artwork) at the ordered sink. Add [J3-T.3](presenter-checks.md#qualification-and-replay) after E, separately from the first clue pilot.
3. **Blood GUI and the table.** After both CLIs, headless Presenter and R, run [J2-M.5 in Map](map-authoring-checks.md#tools-and-the-open-window). Verify [J3-D.7](display.md#live-map-checks) on distribution hardware. No generator or user asset library is a prerequisite.

Next → [Implementation matrix](matrix.md) · [Acceptance journeys](journeys.md)
