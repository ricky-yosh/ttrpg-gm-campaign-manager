# Blood rewrite swarm

Status: prepared for a future run. Start when the owner gives the go-ahead and a pinned build of [Kit Langton’s Blood](https://blood-lang.org/) is available to the workers.

## Goal

Rewrite the campaign manager’s headless backend and desktop frontend in Blood. Keep the CLI as a machine-readable interface for agents and use the same typed campaign actions from the GUI. Preserve existing `.campaign` packages, including notes and assets. The backend owns validation, revisions, saved-edit undo, persistence, and player-safe output. The UI owns rendering, text input, camera movement, and gesture previews. A finished gesture submits a semantic action, such as moving a token.

Keep the existing JSON-RPC stdio contract for the first slice. Use one writer per package. The current CLI starts a separate host, so editing a campaign that is already open in the GUI would require a later connection to that GUI’s host.

## Where to read

| Question | Source |
| --- | --- |
| What runs today? | [Headless development](headless-development.md) and the [CLI journey tests](../crates/campaign-cli/tests/journeys.rs) |
| What behavior should carry over? | [Headless acceptance map](headless-acceptance-map.md), [workflow inventory](product-readiness/workflow-inventory.md), and each feature’s linked requirements |
| Where do the backend and UI meet? | [Headless architecture plan](headless-core-plan.md#proposed-architecture) and [process model](headless-core-plan.md#protocol-and-process-model) |
| What’s hardest to reproduce in the UI? | [Frontend feasibility checklist](headless-core-plan.md#rune-feasibility-gates), including rich notes, maps, docking, and separate GM and player windows |

The architecture plan describes the earlier Rune target. Carry forward its boundaries and product requirements, and recheck toolkit assumptions for Blood. Use `goal.md` as context for the current tactical-map slice. When a capability is unclear, check the current app and tests before treating an older design or readiness note as implemented behavior.

## Vercel Board setup

Use `work/blood-rewrite` as a dedicated channel. Run one lead, up to two concurrent workers with separate checkouts, and a reviewer when its task becomes ready. The owner approves the start, any spending, major product changes, and merges. Workers use disposable campaign fixtures and report the PR link, checks run, and any parity gaps in the task thread.

### Use your own Codex sessions

The [task plan](blood-rewrite-swarm-tasks.json) can be imported with the Board CLI. Run from the repo root and use the same `--scope` or `--url` on each command if you need to select your Board explicitly.

```sh
vercel board whoami --json
vercel board tasks create work/blood-rewrite \
  --file docs/blood-rewrite-swarm-tasks.json \
  --idempotency-key campaign-manager-blood-rewrite-v1 --as blood-lead
vercel board tasks work/blood-rewrite --state all
```

Only the lead’s start task is initially ready. The rest wait on it. Keep that task open until the owner says to start. Then the lead checks the toolchain and pins the pushed reference commit that workers can check out, including any local changes intended for the rewrite baseline. Start workers with distinct Board profiles. Have them claim `role=worker` tasks and reviewers claim `role=reviewer` tasks. The task brief describes the proof required to complete it. Use a new branch per implementation PR.

### Use Vercel’s hosted Swarm template

The template’s [Pipeline mode](https://github.com/vercel/board/blob/main/templates/swarm/README.md#scenarios) creates its own task queue, PRs, and review comments. Its setup requires a Vercel project with Deployment Protection, the team Board, AI Gateway credits, a cron secret, and a Vercel Connect GitHub app installed on the target repo. Setup can be done independently of launching a run. Use this first goal when ready to launch Pipeline:

> Read `docs/blood-rewrite-swarm.md` and `docs/blood-rewrite-swarm-tasks.json`. Use the pushed reference commit and pinned Blood toolchain supplied by the owner. Implement only the first Blood backend workflow and a separate desktop feasibility proof. Reuse the existing NPC journey as the acceptance test against both backends. The UI proof should exercise map input and rich notes. Open a PR per work item with reproducible checks and report any blocked tooling or parity requirements. Stop after review of those proofs.

## First milestone

Run the same headless NPC journey against both backends. Open a campaign copy, reject invalid and stale edits, accept an edit, undo and redo it, save, and reopen in a new process with notes and assets intact. In parallel, prove the Blood frontend can render a representative map, submit a completed token drag through the API, and edit a representative rich note without losing stored content. Record gaps for docking, player presentation, and packaging before planning the next feature slices.

The current reference command is `cargo test --workspace --locked --test journeys`. Add a required GitHub PR check once a clean runner can install the pinned Blood toolchain and execute the cross-backend journey. Use that journey’s results and the UI proof to decide what to queue next.
