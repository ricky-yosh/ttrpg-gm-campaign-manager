# TTRPG GM Campaign Manager

Campaign GM is a local, offline Mac app for preparing and running a tabletop RPG.
Players need no devices. Only the GM can publish a reviewed image to a separate,
read-only display.

[First session](docs/beta.md) · [CLI examples](cmd/campaign/README.md) · [Work queue](PROGRESS/queue.md) · [Requirements matrix](docs/architecture/matrix.md)

## Try the beta

[Download a verified build](docs/builds.md#download-a-build) for Apple Silicon
or the headless owner and CLI for Linux x86-64. Development Mac builds use
an ad hoc signature.

Keep the projector disconnected for the first session. Physical output still
needs [manual QA](docs/architecture/display.md). Use a new disposable campaign
on local storage. Leave earlier campaigns and backups closed. The beta does
not import legacy packages.

On Mac, choose a folder, enter a name and select **Create and open**. The
[beta guide](docs/beta.md) walks through prep, maps, a concurrent CLI edit
and private review.

### Build from source

Use an Apple Silicon Mac with Xcode Command Line Tools and Python 3.
Campaign GM requires [Blood v0.0.26](https://github.com/anomalyco/blood/releases/tag/v0.0.26)
and Git for the locked packages. For an existing checkout, [check for older SDK copies](docs/builds.md#development-checkout) first.
Skip bootstrap if the pinned compiler is already installed.

```sh
scripts/bootstrap-blood.sh
scripts/blood --version
scripts/blood pkg fetch
BLOOD_JOBS=1 scripts/build.sh release
open "build/Campaign GM.app"
```

The native Blood Rune app and the regular CLI in `build/release` share
[one local owner](docs/architecture/owner.md). The [Debug CLI](docs/architecture/debug.md)
requires a development build.

See [development setup and tests](docs/builds.md#development-checkout)
and [process trials](tests/native/README.md). Maintainers can
[run the pipeline](docs/builds.md#choose-a-run) or [prepare a release](docs/releases.md).

## Product requirements

- [Prepare and save](docs/architecture/model.md) linked NPCs, factions, locations,
  items, threads, sessions and notes. Derive membership from NPC affiliations.
  [Undo and Redo](docs/architecture/history.md) last for one campaign owner
  session. Bounded Activity can survive reopening.
- Run encounters on [maps](docs/architecture/map-edits.md) with grids, pins,
  tokens and fog. Keep private gestures local until release. Commit one
  undoable move or one batch of changed fog rows per changed gesture.
- [Native editing](docs/architecture/matrix.md#native-editing)
  includes [private workspaces](docs/architecture/workspaces.md), independent
  editors, detached windows, linked-record previews and private proposals.
  [Scoped CLI editing](docs/architecture/map-access.md), transparent PNGs,
  independent map layers and terrain painting have [focused checks](PROGRESS/inspectors26.md).
- Extend the same [Map editor](docs/architecture/map-authoring.md) so GMs and
  agents can build, revise and clean up maps. The [proposed design](docs/architecture/map-decision.md)
  keeps buildings editable, refits modular roads and separates accepting a
  change from publishing it to the table.
- Give agents a [discoverable CLI](docs/architecture/rpc.md). JSON-RPC is
  the default. An accepted edit [updates the open GM view](docs/architecture/sync.md)
  without moving focus, losing drafts or publishing. [Follow](docs/architecture/follow.md)
  controls feedback.
- Keep GM data private by default. [Pause](docs/architecture/presenter.md)
  holds the last published frame while the GM stages Next. Resume reveals
  only the reviewed frame.
  An unchanged player frame requires no app redraws. Safety stops override Pause.
  After unsafe routing or restart, stay blank until the GM re-arms and publishes.
- Use [Live Play](docs/architecture/live-play.md) for deliberate public
  motion, measurement and progressive reveal on a reviewed scene.
  Deliberate Blank keeps the session open and requires fresh review and Publish.
  [NPC portraits](docs/architecture/npc-projection.md) start image-only. A public
  name or alias requires explicit approval.
  [Linux checks](PROGRESS/mounted26.md) cover selected interactions. Routing to
  [two private displays plus a projector](docs/architecture/audience-route.md) still needs Mac QA.
- Play [Nine Lanterns or Rune Pairs](docs/beta.md#run-a-private-puzzle)
  privately. Reuse a [Blood puzzle package](docs/puzzle-authoring.md) with
  different clues and presets across campaigns. Only the GM can stage a still.
- [Preview safe diagnostics](docs/architecture/diagnostics.md) offline through
  the regular CLI or **Settings → Copy Diagnostics**. Copy requires a separate
  action. Reports stay local.

## Work on a feature

Start with the [queue](PROGRESS/queue.md#requirements). Click a title or run
`python3 scripts/check-coverage.py --focus Q18` with that Q ID. The
[matrix](docs/architecture/matrix.md) links the owner, [design references](docs/design/README.md),
code, tests and [acceptance cases](docs/architecture/journeys.md).
Compare the [earlier source audit](docs/audit/README.md) with the
[studio decisions](docs/design/revisions.md). Use the [progress guide](PROGRESS/README.md)
to find and record evidence.

[Architecture](docs/architecture/README.md) · [Milestones](docs/architecture/milestones.md) · [Open choices](docs/architecture/matrix.md#open-choices) · [Agent guide](AGENTS.md)

## Documentation style

Keep the architecture index short. Give each decision one focused page
with its takeaway, a link to its parent and the next useful check.
Keep coverage in the matrix and [results in the queue](PROGRESS/README.md#updating-a-result).

## Historical builds and references

The [research archive](docs/research/README.md#historical-builds-and-references)
preserves earlier workflows and migration references. [Representative campaign review](docs/architecture/migration.md#representative-campaign-review)
requires separate GM authorization and an independently verified backup.

[Apache-2.0 license](LICENSE)
