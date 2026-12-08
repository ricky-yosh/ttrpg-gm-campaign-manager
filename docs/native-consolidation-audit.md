# Native consolidation audit

**Scope:** local `rust/native-consolidation`, based on PR #1's transport correction
`afdaee0a5229faeff3fcb58c3c55892b6d2a503f`. This audit concerns the safe
consolidation of the native architecture and its verification, not a claim that
all approved product requirements have parity. No original campaign was opened,
modified or deleted; all exercised packages were synthetic. The branch is
neither merged nor distributed.

## Changes and independent review

| Commit | Consolidation slice and disposition |
|---|---|
| `bb82d61` | Consolidated current architecture authority; archived superseded tactical map prompt and backend architecture as historical context; added local Markdown link checker and regression tests. |
| `dbbb2aa` | Restricted the legacy-only artwork focal helper to its optional SQLite adapter. Both callers remain present, and default and all-feature strict Clippy pass. |
| `ac733ae`, `98cbe15` | Removed three unreferenced Vite/React/Tauri starter logos and obsolete template lint exclusions. No campaign artwork, Tauri icons, reference flows or dependencies removed. |
| `ccbf3c7`, `f244380` | Separated native state and core session/storage regression tests from production modules. Independent diff comparison confirms unchanged non-test code, function order and assertion counts in the extracted modules. |
| `7574ed7` | Corrected read-only AT-SPI admission for a remounting control before one click dispatch; mutation replay is still prohibited. Verified against the exact pinned real-host pair. |
| `d1899bc` | Condensed the active migration requirement ledger, preserving requirement IDs and historical evidence in [the archived checklist](history/migration-checklist-through-pr1.md). Marked the obsolete Blood proposal historical. |
| `65b4c5e` | Added separate locked headless, native Linux and preserved reference frontend CI gates. Workspace tests inspect the actual resolved package graph, protect nested GUI isolation and default-off diagnostics; actual Cargo compiler artifacts distinguish the shipped host from the debugger. |
| `6e92d22` | Replaced the cumulative native README with a concise current workflow and reproducible verification guide. The [archive](history/native-readme-through-pr1.md) preserves the original guide byte-for-byte after reversing relative-link rebases. |

The meaningful change slices received independent review and corrective
follow-ups before commit. The final architecture comparison against the base
found no changed product behavior in the extraction slices, no changed Cargo
manifests or lockfiles, and no references to the removed starter logos. The
only core production change is the existing legacy helper's feature gate.
The active [backend architecture](backend-architecture.md) and [requirement
ledger](rust-migration-checklist.md) distinguish current authority from earlier
proposals and evidence.

## Verified local results

Rust 1.100.1 was used with locked dependencies. The following are local observed
results, not a report of executed hosted Actions.

| Check | Result |
|---|---|
| Root workspace formatting, locked default/all-feature tests and strict Clippy (both configurations) | PASS — 269 default, 311 all-feature; 69 public CLI journeys in each. |
| Nested native formatting, locked default/all-feature tests and strict Clippy (both configurations), production locked build | PASS — 455 passed, two opt-in ignored in each test configuration. |
| Headless default binary build and compiler artifact inspection | PASS — general `campaign` built, `campaign-debug` absent from default artifacts. |
| Actual CLI output consumer | PASS — 352 successful replies against all 141 advertised Draft 2020-12 schemas. Reply count is per-run evidence, not a fixed method count. |
| Workspace boundary, Markdown local-link and tooling unit tests | PASS — root dependency isolation, nested workspace, diagnostics, verifier, stage, launcher, license inventory, and recovery receipt tests. |
| Preserved legacy frontend | PASS — frozen lockfile offline install, lint, 63 tests, Vite build. Full Tauri shell build not evaluated: GTK3/WebKit2GTK4.1/JavaScriptCoreGTK4.1 build prerequisites unavailable. |
| Actual private X11 native lifecycle / Presenter | PASS — exact sibling host startup, Edit/Discard/Apply/Save, held pixels, distinct Next, Resume, Stop, fresh CLI and GUI reopen. |
| Actual private X11 docking and shell modes | PASS — both selected official real-host cases, independently staged synthetic packages. |

Current focused real-host evidence:

- Host SHA-256 `710706472b516d67b3ca370c99bb4652508879bd391ce58fe496201aa10f9f99`;
  native SHA-256 `6f1cf9655852b0a3699ae212a1ad4c9f9f3ac1514acdb9c5f0d493f791710c59`.
- `/tmp/consolidation-schema-consumer.log` records 352/141; the verifier
  SHA-256 is `1fef7cfd93dcd040426605b3ae45f928c854802bc645d2cc57a3d934fe84487c`.
- `/tmp/consolidation-native-focused-x11-rechecked/report.json` SHA-256
  `e43ab7e24435e5089fa3119d85505a9a61bab25a12cfc54e93b9efec7f1a9319`
  records exact before/after executable hashes, no host proxy and pixel
  equality across the held frame.
- `/tmp/consolidation-ci-workspace-actual/report.json` SHA-256
  `53ec50b0ad8a715c08be1523204858f410bfb386af469acb71ee25f99740c846`
  records both completed actual cases using that same pair. Its source-dirty
  marker reflects the in-progress workflow worktree during the narrower
  test, not an assertion that the hosted workflow ran.

The original `/tmp/consolidation-native-focused-x11` run failed while reading
a remounted accessibility Action interface before the click. The corrected
admission requires the exact enabled reference and its click index in one
bounded observation, then dispatches once outside the retry.
The older `verify-workspace.sh` fixture failed with a clipped NPC Edit control
in its viewport (`/tmp/consolidation-ci-workspace.log`); the CI workflow instead
uses the official actual docking and shell-mode journeys, which passed. Neither
failure is erased or reclassified as a product PASS.

Earlier broad regression and targeted acceptance are retained separately in
[the GUI disposition ledger](native-regression-dispositions.md): the complete
fixed-pair run was 61/73 PASS and 12 targeted reruns subsequently passed on
that exact pair. This is not a new single 73/73 pass. PR #1's large response
correction has separate [actual aggregate transport evidence](native-large-aggregate-transport-proof.md).
No new full 73-case current-source run is claimed.

## Compatibility and retirement assessment

The independent audit confirms that the retained React frontend (Dockview,
Zustand, Plate, Konva) and Tauri command/shell are active behavior references,
not unused template infrastructure. Their optional legacy SQLite core adapter
and Dockview importer are compatibility mechanisms. Synthetic all-feature
regressions pass for v1–v30 schema handling, moved legacy package round-trip,
lazy Dockview import preserving the original layout row, shared SQLite/Turso
round-trip and stale legacy writer protection of native-only state. Native core
validation, portable package storage and saved-only player projections are not
duplicated in the Rune view layer.

Legacy retirement remains **not verified**: continuous and nested rich editing,
complete in-place draft recovery, specialized record/atlas navigation and
editing, additional GM windows, theme/IME/accessibility and broader atlas and
presentation performance/fidelity all retain incomplete parity. The [domain
audits](native-requirements-audit.md) enumerate bounded PASS and partial
requirements. Original owner-backed-up package compatibility is not established
by the synthetic compatibility fixtures. Thus the actual reference code,
adapters, migration paths, dependencies, sample assets and historical evidence
remain intact; removing them is not a safe consolidation step.

## Optimized Linux build and remaining release gates

A fresh locked, featureless, offline Linux x86_64 optimized build from
immutable source revision `65b4c5e202ad287d47e323bd3c09a71e36050770`
**passed**. The later guide and audit commits are documentation-only. Independent review
confirmed every staged checksum, both committed lockfiles, the compiled-input
provenance and screenshot hashes; all Cargo compiler artifacts were fresh
(non-cached) builds with optimization enabled and no development features. The
stage at `/tmp/consolidation-stage/manager` is an exact six-file allowlist
(two executables, Apache-2.0 LICENSE, README.txt, manifest, checksums); no
debugger, development fixture, or original data ships. Both checksum
manifests and the exact git-archive lockfiles match. Local staging is not
redistribution approval.

| Artifact | SHA-256 |
|---|---|
| Optimized host (36,481,224 bytes) | `cbbf6d7497fbdc466beda18a293981c1d2c83867826c345f0984d2252f0029d1` |
| Optimized native (69,166,112 bytes) | `11910a2df4f43762b74c56348e6a8250f9dc3110e6c5e8ef325b3bdfc8798741` |
| Stage manifest | `5e590597a959518fa6f23a37771d9834804bef512f8b8d95dda2768bd4aa90c2` |
| Separate compiled-input/ELF evidence manifest | `6b768ebdf50f02489683e358b9e70365bb541229bb8137be640764741128652c` |

The packaged CLI synthetic save/close/reopen, actual isolated X11 GUI open
and writer lock, traced sibling `campaign serve` startup, and ignored
development fixture all passed. The exact same optimized pair then passed
all four actual no-proxy focused synthetic journeys, with retained screenshots,
logs and independent CLI readback under `/tmp/consolidation-stage`:

| Journey | Report SHA-256 |
|---|---|
| Lifecycle, exact Apply/Discard/Save, held pixels, Next/Resume/Stop, fresh GUI and CLI reopen | `a4879520316d01acda693da5174c8a57c240a22a9b6726e5fb7697b9ad2a1350` |
| Combined first Save, abrupt exit, automatic snapshot discovery, explicit detached restore, unchanged source and preserved private review buffer boundary | `94a2eec32286180c31dd550911f77bb5f7ab3d2a7615e875ae9a94fa44f94875` |
| Saved note image explicit review/confirmation, held Pause/Next, Clear and frozen restart | `cbb3840df0526cb422082666fa305b512dd16cb0c912a3ffee05cd0e6df6c1b2` |
| Large aggregate Open/Apply/Save and independent exact readback (142,763,823-byte Open and Inspect responses, 142,762,569-byte map.list response) | `a97523cfd2d590dd72c8ab38424151688eeda23631a420db9a9f750244d03e70` |

These are focused current optimized virtual-X11 results, not a complete
optimized regression or physical acceptance. The earlier optimized evidence
belongs to its own historical artifact.

The refreshed locked offline Cargo metadata inventory has 479 package rows
(239 native-only, 139 CLI-only, 101 shared); SHA-256
`429497abf3982fa06c7670ecfa10799d5846542aa1a5fad3d19d2941e12daeae`
(`/tmp/consolidation-stage/license-inventory.json`). Resolution may overinclude
packages, and metadata is not an attribution bundle or legal clearance.

Remain distinct from the verified consolidation changes:

- Full current-source regression run and performance/fidelity parity; broader
  native state modularization remains a future maintenance opportunity.
- Representative owner-provided backed-up packages with managed assets and
  layouts; never experiment on the only original.
- Actual physical Linux second monitor/projector and desktop qualification
  (mixed DPI, hotplug, placement loss/fullscreen, Wayland, keyboard/IME).
  Private X11 software Vulkan does not certify physical hardware. Windows/macOS
  are deferred for later platforms.
- Complete linked/embedded/runtime attribution and third-party terms, notices,
  MPL source availability, installer/file association/signing/update policy,
  and legal/distribution approval. The application license is Apache-2.0; see
  [Linux distribution](linux-native-distribution.md).
- Hosted CI execution is pending branch publication.
- Puzzle runtime selection/implementation remains separately deferred; see
  [feasibility research](puzzle-runtime-feasibility.md).

The [cutover readiness](native-cutover-readiness.md) report and [current
migration checklist](rust-migration-checklist.md) remain the entry points for
product acceptance. This consolidation does not authorize retiring the legacy
reference, overwriting original data, or publishing/merging the branch.
