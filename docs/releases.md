# Release Campaign GM

[Project](../README.md) · [Builds and downloads](builds.md) · [Qualification gates](architecture/gates.md)

A version tag starts the [full pipeline](../.github/workflows/campaign.yml).
Only the approved `release` job may publish. It uses the exact Mac ZIP and
Linux headless tarball from the two download verification jobs. A manual
workflow run cannot publish, even when the selected ref is a tag.

## Configure once, before tagging

In [GitHub Environments](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments)
configure `release` with required reviewers and restrict deployments to
version tags (`v*`). Protect the ability to push these tags. Make sure
reviewers can check the candidate, commit and qualification evidence before
approval. The tag preflight fails if it cannot confirm required reviewers.

Choose the repository Actions variable `MACOS_SIGNING` deliberately.

| Value | Result | Additional configuration |
| --- | --- | --- |
| `ad-hoc` (default) | Ad hoc signature, no Developer ID or notarization | None |
| `developer-id` | Developer ID Application signature, timestamp and hardened runtime | Protected `macos-signing` environment with signing secrets |
| `notarized` | Developer ID signing plus accepted Apple submission and validated stapled ticket | Same environment plus App Store Connect team key |

For the last two modes, configure `macos-signing` with the same tag
restriction and required reviewers. Store these **environment secrets** there
only. See [GitHub's certificate setup](https://docs.github.com/en/actions/how-tos/deploy/deploy-to-third-party-platforms/sign-xcode-applications)
and [Apple's notarization workflow](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow/).

| Secret | Value |
| --- | --- |
| `APPLE_CERTIFICATE_BASE64` | Single-line base64 of a password-protected PKCS#12 file with the Developer ID Application certificate and private key |
| `APPLE_CERTIFICATE_PASSWORD` | Export password |
| `APPLE_TEAM_ID` | Ten-character Apple team ID matching one valid signing identity |
| `APPLE_API_KEY_BASE64` | For notarization, single-line base64 of the App Store Connect team API private key (`.p8`) |
| `APPLE_API_KEY_ID` | For notarization, its key ID |
| `APPLE_API_ISSUER_ID` | For notarization, its issuer UUID |

The [signer](../scripts/ci/sign-macos.py) checks the ad hoc candidate, uses
a temporary keychain, signs the helpers before the bundle and checks the
team. It requires an accepted response before stapling. Missing credentials
or a failed check stop the requested mode. PR, main and manual builds always
use ad hoc signing. Linux ships unsigned.

## Publish an authorized version

1. Review the [milestones](architecture/milestones.md) and outstanding
   [manual checks](../PROGRESS/log.md#deferred-and-manual-checks). Update
   [VERSION](../VERSION) through review on `main`. Use `X.Y.Z` or a SemVer
   prerelease such as `0.2.0-beta.1` without a leading `v` or build metadata.
   The full version labels the archives. The app's short version is numeric.
2. Check a successful `full` run and the approved commit. From a clean
   checkout at that commit, use an **explicitly authorized** tag push.
   The tag must match `v` plus `VERSION` and point to a commit on `main`.

   ```sh
   git fetch origin main &&
   git merge-base --is-ancestor HEAD origin/main &&
   tag="v$(cat VERSION)" &&
   git tag -a "$tag" -m "Campaign GM $tag" &&
   git push origin "refs/tags/$tag"
   ```

3. Track the new **Campaign GM** tag run. For a signed build, approve
   `macos-signing` only after reviewing the tag, jobs and signing code.
   Verification runs on fresh machines after any signing and stapling.
4. Before approving `release`, download both [verified packages](builds.md#download-a-build)
   and match the run, SHA-256, target, signing policy and checks. Record
   [evidence](../PROGRESS/README.md#updating-a-result) for the exact builds.
   Check B/T/R/E/D/H and manual requirements for the intended claims.
   Withhold approval for missing prerequisites. In particular, require
   [physical display and loss checks](architecture/display.md#physical-checks)
   for in-person play. No automated result establishes projector safety,
   power-loss durability or full release qualification.
5. On approval the job requires two full-suite manifests from this run
   with the same CI build number. If rebuilding one target would mix build
   attempts, rerun the full workflow. Retrying a download check alone keeps
   the original build number.
   It rechecks smoke results, checksums and the tag
   commit, then publishes the two archives and four sidecars with generated
   release notes. A prerelease suffix marks a GitHub prerelease. Confirm
   the published hashes match the approved downloads. If checks fail,
   keep the release unpublished and investigate before retrying.

Next → [What the download checks cover](builds.md#reproduce-the-checks) · [Evidence limits](architecture/verification.md#what-counts)
