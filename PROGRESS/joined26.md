# What passed together on Blood 0.0.26?

[Progress](README.md) · [Upgrade](blood26.md) · [Open work](scope26.md) · [Map and player evidence](boundaries26.md)

**The Debian headless sequence passed on matched products.** This result
uses only disposable synthetic fixtures. The [Mac and physical gates](../docs/architecture/gates.md)
and Ubuntu repeat remain open. A prior [mounted comparison](windows26.md)
used a different build.

## Reproduce

On Debian 13 x86-64-v3 use `d830f6f216f32337754e64350ce84237e0795a40`,
the [verified inputs](blood26.md#pins-and-rewrite), native engine, one build
job and [the standard sequence](../docs/builds.md#reproduce-the-checks).
Use build 87671215, manifest SHA-256 prefix `627e6c11`. See the logs
below in `../dev-evidence/dec29/blood26/joined/` from the checkout.

1. `scripts/test.sh` passed 470 app and 11 driver tests with no skips or
   refusals. `scripts/verify-models.sh` passed 8. See `t02-app.log`,
   `app-account.log` and `t02-models.log`.
2. Run `BLOOD_JOBS=1 scripts/build.sh dev` and repeat for `release`.
   The release shell exit was lost on disconnect. The build reported
   completion. `release-check.log` and `t02-bind.log` checked the two
   executables, manifest and matching development inputs before crediting
   the results. See `t02-dev.log` and `t02-release.log`.
3. `scripts/test.sh --integration` exited 0. All 226 executions across
   20 runs passed. There are 225 distinct suite and case pairs because
   `render lanes` ran in both sizes. Count the 6 IPC tests, 6 generated
   driver tests and 4 extended storage and engine tests separately.
   `t02-bind.log` ties `t02-integration.log` to the manifests, driver,
   source files, SDK, binaries and traces in `build/evidence/native/`.
4. `scripts/test.sh --smoke` repeated 13 checks. [Generated replay](#generated-replay)
   repeated seven. The [distribution check](../scripts/ci/distribution.py)
   verified the extracted unsigned archive (`94b805f3`). It contained
   only the CLI, owner, license and manifest. See `t02-extra-bind.log`,
   `t02-smoke.log` and `t02-archive.log`.

## Generated replay

On `bfd6a80b` integration stopped after 219 passes at a stale
[portrait setup call](../tests/verification/process/live_trial.blood).
See `../t01-integration.log`. Passing the enclosed Trial fixed this test
driver defect. No deadlines changed.

Run `scripts/test.sh --trial generated --replay run-gZFkSOGc`.
`run-qCJ8yFkN` matched all seven witnesses and their fixture inputs.
Both runs retained Live captures. `t02-witness.log` verifies clean
controls and the reduced failures below. Keep original actions and
tokens in the [driver traces](../tests/verification/README.md#process-witness).

| Planted fault | Seed | Actions | Reduced replay token |
| --- | ---: | ---: | --- |
| Unapproved swap | 4 | 10 → 1 | `bt1_12_presenter-v1_4_1_0` |
| Outside | 2 | 4 → 2 | `bt1_25_presenter-live-outside-v1_2_z2` |
| Retired packet | 2 | 6 → 4 | `bt1_25_presenter-live-retired-v1_2_z4` |

These are bounded traces. [General exploration and cross-target replay](../docs/architecture/verification.md)
remain open.
