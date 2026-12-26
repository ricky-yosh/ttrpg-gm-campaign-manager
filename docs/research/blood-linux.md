# How do I check Blood on Linux?

[Stack probes](../architecture/gates.md) · **The earlier v0.0.19 starter passed on Linux x86-64. The current pin needs a fresh Linux run.** See the separate [Campaign GM trials](../../PROGRESS/log.md#continuous-build-trials) for owner and IPC results.

## Set up the toolchain

For Campaign GM, use the [project bootstrap](../../scripts/bootstrap-blood.sh)
and [Linux build instructions](../builds.md#development-checkout). The steps
below reproduce the standalone compiler probe.

Use the [v0.0.23 release](https://github.com/anomalyco/blood/releases/tag/v0.0.23) on an [x86-64-v3 host with glibc 2.27+ and Clang 16+](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/README.md#get-started).

- For the tested setup put **Clang and LLD 19.1.7** on `PATH`. With Debian 13’s `clang-19` and `lld-19` packages, use `export PATH="/usr/lib/llvm-19/bin:$PATH"`.
- Have the native C development files (`libc6-dev` and `libgcc-14-dev` here), `curl`, `sha256sum`, `tar` and `gzip` available. The final linker check uses `readelf` from `binutils`.

<details>
<summary>Original upstream installer, which changes the user default</summary>

Read the [Blood skill](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/skills/blood/SKILL.md) and inspect the [installer](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/tools/install/install.sh). It checks the release archive against `SHA256SUMS.txt`, installs the compiler and standard library under `~/.blood` and selects this version as the user default. Skip installation if already set up.

```sh
export PATH="$HOME/.blood/bin:$PATH"
(
  set -eu
  work=$(mktemp -d /tmp/blood-install.XXXXXXXX)
  trap 'rm -rf -- "$work"' EXIT
  cd "$work"
  rev=f3fc22cb0beab5bef698feaf274a7d472deb61af
  curl -q -fsSL --proto '=https' "https://raw.githubusercontent.com/anomalyco/blood/$rev/tools/install/install.sh" -o install.sh
  echo 'efcfc001edd1fe2ca77705a0efbed7b780ce7efc7516ed6d64ec13699e1c6fc3  install.sh' | sha256sum -c -
  sh install.sh --repo anomalyco/blood --version 0.0.23 --root "$HOME/.blood"
)
```

</details>

## Run the starter

From a prepared checkout, select the project compiler for this shell with
`export PATH="$(dirname "$(scripts/blood --compiler-path)"):$PATH"`.
For a standalone upstream install use `export PATH="$HOME/.blood/bin:$PATH"`.
The commands create and clean up a disposable package outside the checkout.

```sh
(
  set -eu
  export BLOOD_TOOLCHAIN=local
  work=$(mktemp -d /tmp/blood-check.XXXXXXXX)
  trap 'rm -rf -- "$work"' EXIT
  cd "$work"
  blood --version | grep '^blood 0[.]0[.]23 '
  clang --version
  ld.lld --version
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
  readelf -p .comment hello-native
)
```

## Observed on 2026-12-22

Debian 13, glibc 2.41, Blood `0.0.19 (#5e13f0cd, store vintage #c0ae8ad1)`. Linux x86-64 archive SHA-256 `1ed9c1a22f26a5de04901a0cd2ac4e5dc86fc74dc1151231d30cc01f88a1b9c8`.

The unedited starter passed one test in each mode with zero skips or refusals. Both runs and the standalone binary printed `hello from hello`. Check passed, lint found zero issues and `readelf` identified Debian LLD 19.1.7.

**If the linker reports a thread-local storage mismatch**, check which linker Blood can [discover](https://github.com/anomalyco/blood/blob/2d107f137191b2c89b36998034017627a48fbf34/compiler/drive_core/toolchain/link_toolchain.blood#L52-L75). With GNU ld 2.44 here, the release build succeeded while default test and run failed. Putting `ld.lld` on PATH fixed both in a fresh starter.

Next → [Verification probes](blood-verification.md) · [Apple Silicon setup](blood-macos.md) · [Gate B](../architecture/gates.md) · [Owner checks](../architecture/storage-checks.md#one-owner) · [Implementation matrix](../architecture/matrix.md)
