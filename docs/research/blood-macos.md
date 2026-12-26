# How do I check Blood on Apple Silicon?

[Stack probes](../architecture/gates.md) · [Linux setup](blood-linux.md)

**The [v0.0.23 starter](../../PROGRESS/log.md#blood-v0023) passed on macOS arm64.** This probe covers the starter only.
The [Campaign GM owner and client trials](../../PROGRESS/log.md#continuous-build-trials) are separate.
Campaign GM still needs [bsqlite and native UI qualification](../architecture/gates.md).

## Set up the toolchain

For Campaign GM, use the [project bootstrap](../builds.md#development-checkout)
and [starter check](../../scripts/check-blood.sh). The steps below reproduce
the standalone compiler probe.

[Blood v0.0.23](https://github.com/anomalyco/blood/releases/tag/v0.0.23)
[requires macOS 15+ on Apple Silicon and Xcode Command Line Tools](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/README.md#get-started).
Use a native terminal. `uname -sm` should print `Darwin arm64`. If
`xcrun --find clang` fails on a fresh Mac, install the tools with
`xcode-select --install` before continuing.

<details>
<summary>Original upstream installer, which changes the user default</summary>

Read the [Blood skill](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/skills/blood/SKILL.md)
and inspect the [installer](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/tools/install/install.sh).
**Skip this block if v0.0.23 is already the default.** It checks the pinned installer, which
verifies the Mac archive against `SHA256SUMS.txt` and sets the user default.

```sh
(
  set -eu
  work=$(mktemp -d /tmp/blood-install.XXXXXXXX)
  trap 'rm -rf -- "$work"' EXIT
  cd "$work"
  rev=f3fc22cb0beab5bef698feaf274a7d472deb61af
  curl -q -fsSL --proto '=https' "https://raw.githubusercontent.com/anomalyco/blood/$rev/tools/install/install.sh" -o install.sh
  echo 'efcfc001edd1fe2ca77705a0efbed7b780ce7efc7516ed6d64ec13699e1c6fc3  install.sh' | shasum -a 256 -c -
  sh install.sh --repo anomalyco/blood --version 0.0.23 --root "$HOME/.blood"
)
```

</details>

## Run the starter

From a prepared checkout, select the project compiler for this shell with
`export PATH="$(dirname "$(scripts/blood --compiler-path)"):$PATH"`.
For a standalone upstream install use `export PATH="$HOME/.blood/bin:$PATH"`.
The package and executable stay in a temporary directory outside the checkout
and are removed on exit.

```sh
(
  set -eu
  export BLOOD_TOOLCHAIN=local
  work=$(mktemp -d /tmp/blood-check.XXXXXXXX)
  trap 'rm -rf -- "$work"' EXIT
  cd "$work"
  sw_vers
  uname -sm
  xcrun --sdk macosx --show-sdk-version
  clang --version
  ld -v
  blood --version | grep '^blood 0[.]0[.]23 ' || { echo "Expected Blood 0.0.23" >&2; exit 1; }
  file -L "$(command -v blood)"
  blood new hello
  cd hello
  blood test
  blood run
  blood test --release
  blood run --release
  blood check
  blood lint
  blood build -o hello-native
  ./hello-native
  file hello-native
  xcrun vtool -show-build hello-native
)
```

## Observed on 2026-12-26

- macOS 27.3.1 (26C91), Darwin arm64. `xcodebuild -version` reported Xcode
  27.3 (27C47). SDK 27.3, Apple Clang 21.0.0 (clang-2100.5.3.3), Apple
  `ld-27200`. No linker workaround or extra LLVM install was needed.
- Blood `0.0.23 (#d1b78d0b, store vintage #ce5d0f30)`. The project bootstrap
  verified the macOS arm64 archive SHA-256
  `f211878a859e2c230a952092a10b07979783afc18d68ab321f4ea927c3e34355`.
- The unedited package executed and passed one test in each mode, zero
  skips or refusals. Both runs and the standalone binary printed
  `hello from hello`. Check passed and lint reported zero findings.
- `file` identified both compiler and output as `Mach-O 64-bit executable arm64`.
  `vtool` reported platform MACOS, minimum 15.0, SDK 27.3 and LD 27200.0.

## Check the official examples separately

With the same compiler in a new temporary directory, run `blood new hello`
and `cd hello`. Append the code blocks from
[Replace a service in a test](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/README.md#replace-a-service-in-a-test)
and [Race two requests](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/README.md#race-two-requests)
to `main.blood`. From that package, these passed:

```sh
blood test
blood test --engine native -k 'read the page size from a file'
blood test --engine vm -k 'the faster replica responds first'
```

The default run passed all three tests. Each filtered run passed one.
**The simulated race requires the VM.** Both `blood test --engine native`
and `blood test --release` passed two and refused the deterministic race
(exit 2). This leaves native cancellation unverified. The expanded package
passed check and build. Lint flagged one `unwired_export` warning for
`page_size` (exit 1).

Next → [Verification probes](blood-verification.md) · [Gate B](../architecture/gates.md) · [Owner checks](../architecture/storage-checks.md#one-owner) · [Implementation matrix](../architecture/matrix.md)
