# Historical Blood rewrite proposal (superseded)

**Archived only. Do not execute the instructions below.** The owner selected the standalone Rust/Rune architecture; see [current architecture](../backend-architecture.md) and [the decision register](../product-readiness/decisions.md).

# Blood rewrite swarm

Status: prepared for a future run. Start when the owner gives the go-ahead and a pinned build of [Kit Langton’s Blood](https://blood-lang.org/) is available to the workers.

## Goal

Rewrite the campaign manager’s headless backend and desktop frontend in Blood. Keep the CLI as a machine-readable interface for agents and use the same typed campaign actions from the GUI. Preserve existing `.campaign` packages, including notes and assets. The backend owns validation, revisions, saved-edit undo, persistence, and player-safe output. The UI owns rendering, text input, camera movement, and gesture previews. A finished gesture submits a semantic action, such as moving a token.

Keep the existing JSON-RPC stdio contract for the first slice. Use one writer per package. The current CLI starts a separate host, so editing a campaign that is already open in the GUI would require a later connection to that GUI’s host.

## Where to read

The lead should review all of `docs/` before planning the rewrite. Start with the [documentation and requirements index](../README.md) to find the source for each workflow and its existing acceptance evidence.

| Question | Source |
| --- | --- |
| What runs today? | [Headless development](../headless-development.md) and the [CLI journey tests](../../crates/campaign-cli/tests/journeys.rs) |
| What behavior should carry over? | [Headless acceptance map](../headless-acceptance-map.md), [workflow inventory](../product-readiness/workflow-inventory.md), and each feature’s linked requirements |
| Where do the backend and UI meet? | [Headless architecture plan](../headless-core-plan.md#proposed-architecture) and [process model](../headless-core-plan.md#protocol-and-process-model) |
| What’s hardest to reproduce in the UI? | [Frontend feasibility checklist](../headless-core-plan.md#rune-feasibility-gates), including rich notes, maps, docking, and separate GM and player windows |

The architecture plan describes the earlier Rune target. Carry forward its boundaries and product requirements, and recheck toolkit assumptions for Blood. The completed tactical-map slice is preserved in the [historical goal](tactical-map-goal.md). When a capability is unclear, check the current app and tests before treating an older design or readiness note as implemented behavior.

## Requirements and acceptance

Keep a coverage checklist in the rewrite plan. For each confirmed requirement, record the source section, the Board task that owns it, and the test or manual check that can prove it. Track unassigned requirements and unresolved product decisions explicitly so later phases can find them. Workers report actual check results and any gaps. Before closing a phase, the reviewer matches that evidence against the checklist. A passing NPC journey establishes backend parity for the pilot. The first milestone also requires the UI proof described below. The full rewrite is complete when every confirmed requirement has acceptance evidence or an owner-approved deferral.

## Vercel Board setup

Use `work/blood-rewrite` as a dedicated channel. Run one lead, up to two concurrent workers with separate checkouts, and a reviewer when its task becomes ready. The owner approves the start, any spending, major product changes, and merges. Workers use disposable campaign fixtures and report the PR link, checks run, and any parity gaps in the task thread.

### Run the swarm with OpenCode

The pilot tasks are staged in `work/blood-rewrite` on the local Board. From the repo root, check the Board identity and inspect the live queue:

```sh
export BOARD_URL=http://127.0.0.1:4100/api/board
vercel board whoami --json
vercel board tasks work/blood-rewrite --state all
```

The lead’s start task is blocked, and the other pilot tasks wait on it. Once the owner authorizes the pilot and a pinned Blood compiler is available, open an OpenCode `build` session in this repo and give it this prompt:

> Lead the Blood rewrite on my local Vercel Board at `http://127.0.0.1:4100/api/board`. Use `vercel board` and act as `blood-lead`. Read this handoff and review `docs/` using its index. I’m authorizing the pilot. Unblock and claim the lead’s start task, verify the pinned compiler, and record the reference commit before completing the task. Coordinate up to two OpenCode worker sessions in separate checkouts and a review session once its task is ready.

Give each work session a distinct Board profile, such as `blood-worker-1`, `blood-worker-2`, or `blood-reviewer`. Use OpenCode’s built-in `build` agent for each worker and a fresh `build` session with a review-only brief for the independent review. Each session claims a ready task for its role, reads the task thread, and reports its result on Board. Use a new branch per implementation PR.

### Use Vercel’s hosted Swarm template

The template’s [Pipeline mode](https://github.com/vercel/board/blob/main/templates/swarm/README.md#scenarios) creates its own task queue, PRs, and review comments. Its setup requires a Vercel project with Deployment Protection, the team Board, AI Gateway credits, a cron secret, and a Vercel Connect GitHub app installed on the target repo. Setup can be done independently of launching a run. Use this first goal when ready to launch Pipeline:

> Read `docs/blood-rewrite-swarm.md`, then review `docs/` using `docs/README.md` as your index. Map confirmed requirements to their sources and acceptance evidence. Use the pushed reference commit and pinned Blood toolchain supplied by the owner. Plan and implement only the first Blood backend workflow and a separate desktop feasibility proof. Reuse the existing NPC journey as the acceptance test against both backends. The UI proof should exercise map input and rich notes. Open a PR per work item with reproducible checks and report any blocked tooling or parity requirements. Stop after review of those proofs.

## First milestone

Run the same headless NPC journey against both backends. Open a campaign copy, reject invalid and stale edits, accept an edit, undo and redo it, save, and reopen in a new process with notes and assets intact. In parallel, prove the Blood frontend can render a representative map, submit a completed token drag through the API, and edit a representative rich note without losing stored content. Record gaps for docking, player presentation, and packaging before planning the next feature slices.

The current reference command is `cargo test --workspace --locked --test journeys`. Add a required GitHub PR check once a clean runner can install the pinned Blood toolchain and execute the cross-backend journey. Use that journey’s results and the UI proof to decide what to queue next.
