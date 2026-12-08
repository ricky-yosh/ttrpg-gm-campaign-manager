# Linux native distribution staging

This is a **local staging and acceptance workflow**, not a final installer,
package repository, signed distribution, or release declaration. It stages the
general Rust CLI and the independent Rune native executable together. The
legacy React/Tauri application is not part of this artifact.

## Build from a committed source revision

Prerequisites: Linux, Python 3.12+, Git, Cargo/Rust (a trusted configured
toolchain and Cargo dependency cache), compatible native build dependencies,
and enough disk space for an isolated optimized graphics build. From the
repository root:

```sh
mkdir -p /tmp/campaign-linux-artifacts
python3 scripts/stage-linux-native.py \
  --output /tmp/campaign-linux-artifacts/campaign-manager
```

- The output directory must not yet exist; its parent must already exist.
  A file, directory, or dangling symlink at that destination is never
  overwritten. Staging inside a `.campaign` package is rejected.
- The script resolves **one immutable committed Git revision** (default
  `HEAD`) and builds its tracked source from `git archive`. Uncommitted
  source changes are intentionally ignored. Use `--revision <commit>`
  for an explicit committed revision. Do not stage unreviewed code.
- Build commands explicitly request the host Linux Rust target,
  `--locked --release --no-default-features` and precisely the general
  `campaign` or `campaign-native` binary. The current package defaults are
  empty; a future nonempty default requires revisiting this feature
  allowlist. Neither `development-diagnostics` nor
  `development-fixture` is enabled. No tests or other binary targets are
  automatically built.
- `--offline` requires cached locked dependencies. `--jobs` defaults to 2
  (1–8 permitted). `--work-parent <existing-folder>` chooses the temporary
  build filesystem; the default is system temporary storage. The isolated
  headless and native target directories are built sequentially, reclaiming
  **only the script's own completed targets**. The script requires and
  monitors a 1.5 GiB free-space reserve on build and publication filesystems;
  this is a protective reserve, not a full build-size estimate. Plenty of
  additional space and build time may be needed for Rune/wgpu.
- The selected compiler is used explicitly and recorded; common environment
  overrides for target, wrappers, and profile are cleared. The local trusted
  toolchain, Cargo configuration and system linker/library environment remain
  prerequisites; this is not a claim of bit-reproducible builds.

A private same-filesystem directory is assembled with **only** these files:

| File | Purpose |
| --- | --- |
| `campaign` | General executable JSON-RPC CLI host |
| `campaign-native` | Rune GM and separate player window application |
| `LICENSE` | Exact root license text from the selected commit |
| `README.txt` | Launch, verification, and staging limitations |
| `manifest.json` | Commit, target/toolchain, package versions/license metadata, lock-file hashes, exact allowlisted file sizes/modes/SHA-256 |
| `SHA256SUMS` | Checksums for the four payload files and manifest |

A complete stage is published with Linux's atomic no-replacement directory
rename on the same filesystem. If unsupported, staging fails safely. Failed
builds or verification leave no final output; the script removes only its
private temporary directories on normal failure or interruption. There is no
power-loss durability promise or cleanup policy for forcibly killed processes.
The output contains no campaign package, source tree, debug host, old web app,
development fixture, or credentials.

## Run and verify staged files

```sh
cd /tmp/campaign-linux-artifacts/campaign-manager
sha256sum -c SHA256SUMS
./campaign-native
# Or the host itself:
./campaign serve
```

Keep both executables together. With `CAMPAIGN_HOST` unset the GUI resolves
the general sibling `campaign` host before its development source fallback.
The stage relies on a compatible Linux graphics/window stack and GPU driver;
a suitable software graphics adapter may work. Native file dialogs also need
the relevant desktop services. Test the target distribution/architecture and
display server explicitly; the executables are not a universal Linux package.

A synthetic acceptance verifier checks the exact stage allowlist and
checksums, runs the packaged CLI against a new temporary campaign, and
optionally launches the packaged GUI. Release builds deliberately omit the
Rune debug/headless tooling; the verifier starts a private auto-allocated
Xvfb display and uses actual xdotool pointer/text input. It never opens user
campaigns or the user's existing desktop. The optional `strace` proof traces
only the owned synthetic child and checks that the GUI actually launched the
sibling CLI. Supply Xvfb, xdotool, ImageMagick's `import`, and an appropriate
graphics environment for the release GUI smoke (`CAMPAIGN_XVFB` and
`CAMPAIGN_XDOTOOL` may identify installed test tools):

```sh
python3 scripts/test-stage-linux-native.py
python3 scripts/verify-linux-native-stage.py /tmp/campaign-linux-artifacts/campaign-manager
python3 scripts/verify-linux-native-stage.py /tmp/campaign-linux-artifacts/campaign-manager \
  --gui --trace-sibling --evidence /tmp/campaign-linux-artifacts/startup-evidence
```

The GUI smoke opens the synthetic package with `CAMPAIGN_HOST` unset, runs
from an unrelated temporary working directory, and sets a synthetic unused
development fixture path to verify that the default GUI ignores it entirely.
The release smoke proves the exact package is opened by checking the
writer lock from a second packaged host, then terminates only its owned
synthetic process group and reopens the package. A stage created separately
for debug layout testing must be explicitly labeled `debug-smoke` in its
manifest; it uses Rune scripted headless tooling and is **not evidence of
a release build**. The supported staging command builds release binaries
only.

## Optional local Linux launcher and launch-folder candidate

The native application accepts one literal local campaign folder at startup:

```sh
./campaign-native "/absolute/path/My campaign.campaign"
./campaign-native --open "../My campaign.campaign"
```

The path is only a **candidate**: the GM window prefills the existing Open
field after its newly owned host has proven an empty, stopped startup baseline.
Choose **Open** explicitly to acquire the campaign writer lock. The launcher
does not load, stage, save, restore, or publish anything automatically.
Multiple paths, file/remote URIs, database files inside a package, invalid
UTF-8/control characters, and non-`.campaign` paths are rejected before any
host starts. Relative paths are joined to the caller's working directory;
there is no URL decoding or canonicalization by the launch parser.

An optional, path-bound freedesktop launcher can be generated outside the
staged artifact (which keeps its original exact file allowlist) and outside
standard installation locations:

```sh
python3 scripts/generate-linux-launcher.py \
  --executable /tmp/campaign-linux-artifacts/campaign-manager/campaign-native \
  --output /tmp/campaign-manager-local.desktop
gio launch /tmp/campaign-manager-local.desktop "/absolute/path/My campaign.campaign"
```

The generator never overwrites a destination, never registers a MIME type or
default application, and never installs into launcher discovery or autostart
directories. A `.campaign` package is an ordinary Linux directory; do not
associate this launcher with `inode/directory`. If the staged executable moves,
generate a new local launcher at a new path. This is explicit local launch
support, **not** system file association, installer, or Windows/macOS
integration. See [actual Linux launch-candidate proof](native-linux-launch-candidate-proof.md).

## Remaining release gates

- The owner has selected **Apache-2.0**, matching the root `LICENSE`.
  Earlier tracked revisions declared `MIT` Cargo workspace metadata instead;
  those historical artifacts are not release-qualified. The metadata
  correction is a separate change. The staging script copies the selected
  revision's root license text verbatim and records its package-license
  metadata; stage an aligned committed revision for any later release review.
- Generate and review the target-specific dependency inventory with
  [`scripts/inventory-linux-rust-licenses.py`](../scripts/inventory-linux-rust-licenses.py);
  for example, `python3 scripts/inventory-linux-rust-licenses.py --target x86_64-unknown-linux-gnu > /tmp/linux-license-inventory.json`.
  It traverses the locked Cargo metadata graph with target-filtered normal/build
  edges and reports license metadata and top-level notice candidates, not the
  actual linked/shipped set. The migration-branch sample found 479 resolved
  packages, 34 lacking top-level license candidates, and 15 with MPL-2.0
  metadata. Review actual shipped dependencies, bundled source/graphics/fonts
  and other assets, system runtime libraries, missing notices, license terms,
  and applicable MPL source-availability/attribution obligations. The
  inventory and stage manifest are not legal clearance, a completed NOTICE,
  signing, an SBOM, or authorization to redistribute.
  The expanded local inventory also reads bounded publisher-supplied
  `.cargo_vcs_info.json` commit/path/dirty metadata and scans crate-local
  nested notice filenames without following symlinks. A repeated locked
  Linux run found 446 packaged VCS commit pointers, eight packages with
  nested notice candidates and eleven truncated scans. `libwebp-sys` had a
  vendored `vendor/COPYING` candidate but no top-level wrapper notice: this
  does not resolve the missing wrapper/license obligation. The follow-up
  [bounded notice/source triage](linux-notice-triage.md) verifies exact
  archive hashes against the locks and pinned upstream notice candidates
  for 30 of the 34 local top-level gaps; four wrapper/root gaps remain.
  All 15 MPL declarations have candidate evidence, not compliance;
  notably the published spellbook archive declares dirty VCS metadata,
  requiring exact source rather than a commit-only pointer. Actual shipped
  dependency/asset/terms and source-availability review, complete notices
  and final artifact qualification remain open. Publisher metadata is not
  independent authentication.
- Verify optimized builds, graphics/file-picker/projector behavior, clean
  installation and startup on representative Linux hosts; define supported
  CPU/OS targets, runtime libraries, packaging, signing, rollback and update
  policy. Windows/macOS packaging is separate.
- A checksum detects changed files against this manifest; it does not prove
  authenticity or supply-chain security. Distribution signing is not
  implemented.
- Product migration acceptance and release qualification remain separate from
  this staging workflow.

## Staging acceptance evidence

The staging-only unit suite passed 7/7, including exact payload/hash/mode
checks, rejection of malformed executable inputs and extraneous files,
immutable Git source and lock-file provenance, discarded compiler/profile overrides, no-clobber publication against
a competing empty directory, and cleanup of only owned temporary paths after
a failed build.

A separately labeled **debug-smoke** stage of paired local native/CLI binaries
passed the packaged CLI synthetic Save/Close/Open and actual Rune synthetic
Open against software Vulkan. The verifier ran from an unrelated temporary
working folder, with no `CAMPAIGN_HOST` override, and `strace` observed one
successful sibling `campaign serve` execution. The development fixture
environment canary did not create a package. See
[debug-smoke startup screenshot](../apps/campaign-native/evidence/linux-package-startup-debug-smoke.png).
This evidence establishes staged layout and startup in the current test
environment, not release optimization, installation, or platform parity.

The real optimized, locked offline stage of historical commit
`4606265caf565b13e3830faee5804d873547ebc6` also completed. Both private
target directories were reclaimed by the script. The published artifact
contained only the six allowlisted files; the two ELF executables were
34,235,088 and 61,873,904 bytes. Manifest/checksum and mode checks passed
independently. The original build began before the final environment
sanitization and license-metadata reporting refinements, with the same
selected compiler and an unoverridden local build environment; the recorded
commit, locked hashes, target and toolchain identify that historical build.
Its root LICENSE/Cargo metadata mismatch predates the owner's later Apache-2.0
alignment and it is not release-qualified.

The real release GUI started on an isolated Xvfb X11 display with software
Vulkan, using actual OS text/pointer input and no Rune tooling flags. The
CLI synthetic Save/Close/Open passed; the native GUI opened the exact
synthetic package, a second packaged CLI confirmed its writer lock, and
a fresh CLI reopened it unchanged after the owned GUI process group ended.
`strace` confirmed a single successful sibling `campaign serve` launch with
`CAMPAIGN_HOST` unset; the fixture canary was not created. See
[optimized release startup screenshot](../apps/campaign-native/evidence/linux-package-startup-release-x11.png).
No binaries or synthetic campaign packages are committed to this repository.
This is actual Linux release-mode startup evidence, not an installer,
distribution license clearance, or proof of all latest-branch workflows.
