# Which Linux libraries did the release check cover?

[Runs](README.md) · [Dependency policy](../docs/builds.md#what-the-dependency-checks-cover) · [Scan](../scripts/ci/scan-linux.sh)

**The Ubuntu gate passed locally. The Debian host needs security updates.**
The same Blood version can link different system libraries. Keep the results
by host. Neither scan can assess Blood source packages.

## Ubuntu 24.04

On 2026-12-26 UTC, an isolated x86-64 container ran the unmodified
`bash scripts/ci/scan-linux.sh` on the clean `9649e4d9` release.
This result covers the linked libraries. The [process run](render-observer.md#what-failed)
at that revision failed during large fog delivery. At `12313ff6` and
[`b39c7f31`](linux-native.md), the same scan passed with the same linked
providers and advisory rows. See `infra/ubuntu-12313-scan` and
`infra/ubuntu-b39c-scan` in the local logs.
Use the [workflow dependencies](../.github/workflows/campaign.yml) and
Clang/LLD 18.1.3. The official Ubuntu image digest was
`sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09`.

- Trivy 0.77.0 matched both linked providers, `libc6 2.39-0ubuntu8.14`
  and `libssl3t64 3.0.13-0ubuntu3.18`. Five medium findings had no listed
  fixes. No fixable high or critical findings. The language scan found
  zero supported manifests. Keep the [SDK and lock checks](log.md#linux-toolchain-and-race-controls).
- The first scratch checkout used umask `0000`. The packaging regression
  suite correctly rejected a world-writable `LICENSE` before its intended
  assertion. A fresh checkout under `0022` passed all 28 infrastructure
  tests unchanged. Preserve the [archive permission guard](../scripts/ci/distribution.py).

## Debian 13

At `c372a696` the first DB mirror returned HTTP 403 before scanning.
Retrying with `TRIVY_DB_REPOSITORY=ghcr.io/aquasecurity/trivy-db:2` worked
for the download. Trivy identified the script’s minimal root as `none`
and the [Ubuntu assertion](../scripts/ci/scan-linux.sh) failed. Both hosts
used the database updated 2026-12-26 at 01:21 UTC.

Separately, a disposable root with the actual Debian release identifiers
and dpkg metadata matched all four linked providers for the release pair.
Trivy reported **four fixable high findings**. Treat these as host maintenance
before distributing those binaries. At `12313ff6` and [`b39c7f31`](linux-native.md)
the library list and installed provider metadata still matched those scan
inputs (`infra/debian/comparison-12313` and `comparison-b39c`). No host
packages were changed.

| Provider | Installed | Fix reported by the feed | Findings |
| --- | --- | --- | --- |
| libc6 | 2.41-12+deb13u4 | 2.41-12+deb13u6 | 1 |
| libssl3t64 | 3.5.7-1~deb13u3 | 3.5.10-1~deb13u1 | 2 |
| libzstd1 | 1.5.7+dfsg-1 | 1.5.7+dfsg-1+deb13u1 | 1 |
| zlib1g | 1:1.3.dfsg+really1.3.1-1+deb13u1 | — | 0 |

## Local evidence

In the private sibling directory `gm-blood23-evidence/log`, verify the 20
inputs with `sha256sum -c dependencies.sha256`. The index SHA-256 is
`31ab096be7a9707ff7a89001da5cb80933462500fdefd9d7f416bfe4449aebba`.
It covers `infra/ubuntu-9649-scan`, `infra/ubuntu-scan-official`,
`infra/debian/report.json`, `infra/trivy-metadata.json` and the permission
comparison in `ubuntu/console-open-modes` and `ubuntu/infra`. These logs
stay outside Git. For a fresh result, rerun the [scan](../scripts/ci/scan-linux.sh)
on Ubuntu and record the feed date.

Next → [Clean package verification](../docs/builds.md#reproduce-the-checks) · [Release gates](../docs/releases.md)
