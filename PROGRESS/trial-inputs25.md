# Which staged sources did the trial exercise?

[Progress](README.md) · [Trial evidence](../tests/native/README.md#evidence)

**The [native manifest](../tests/native/repro.blood) now fingerprints
the package trees copied by the [service and GM probes](../scripts/trial-probe.sh).**
Compare the inputs before and after the run. A hash identifies the
input, including unused files. It does not prove a code path ran.

## Linux source check

Debian 13 x86-64, Blood 0.0.25, build 63790566, synthetic fixtures.
Compare `adapterSources` to the staged directories and pinned SDK.
At `35b51bd1`, 86 of 88 service files and 300 of 478 project package
files for GM lacked their own entries. Prior runs still bind the
executables. Do not infer the missing file hashes from a passing run.

On `11f73274` use `scripts/test.sh --trial` with each suite and one
`--case` per name. Both passed under `gm-prep25/build/evidence/native`.

- `service` with read-cut, access-cut, stroke-pixels and preview.
  `run-M9SGNYir` matched all 88 files and 3,881 events.
- `gm-offscreen` with maximize and linked-save. `run-m4U8QC7v`
  matched all 478 tracked package files and 929 prepared SDK files.
  Checked 175 interactions and 38 PNGs.

See `dec28/studio/staged-inputs25-` logs `red4` (prior revision and both manifest hashes), `service2`,
`serviceproof2`, `verify2`, `walk3`, `walkproof3`, `verify3` and
`driver3`. Ten driver tests passed. Both Mac-only probes correctly
refused Linux. Repeat [visible editing](../tests/native/README.md#visible-private-editing)
and [the paired Mac runs](../tests/native/mac-comparison.md) on macOS.
