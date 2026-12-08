# Linux explicit launch-folder candidate and local launcher (E5)

The new native startup grammar accepts zero arguments, one literal
`.campaign` folder path, or `--open PACKAGE.campaign`. A valid folder is UI-local
input only. The application first validates the new owned host's strict empty
epoch with independent null Live, then prefills the existing Open path in
the GM workspace. There is no automatic campaign Open, package lock, save,
stage, recovery or player window; the normal explicit Open action owns all
package and draft validation. A replacement host never replays the initial
candidate. Invalid launch syntax fails before any host starts.

Rune developer tooling is independent. The pinned Rune enabled flag metadata
identifies an exact first tooling flag; tooling arguments go to Rune without
forming a launch candidate, including real-window scripts. Normal application
paths use `OsString` and go through the strict literal parser; Rune receives
an explicit empty argument list, so a punctuation-heavy local filename cannot
be interpreted as a developer flag. In optimized default release builds Rune's
enabled developer flag metadata is empty. The release-case routing unit test
uses that empty matcher; this milestone does not build or qualify a new
optimized release artifact. A default-off synthetic development fixture is
also suppressed whenever a valid explicit launch candidate is present.

The local launcher generator emits exactly one optional non-installed
`.desktop` file. Its absolute `/usr/bin/env --` direct-exec prefix, escaped
absolute executable and `%F` field preserve literal argument boundaries,
including multi-selection (which the application rejects rather than silently
selecting the first). There is no shell execution, MIME registration, default
application change, or installation. Existing or racing destinations are
never overwritten. See [local launcher usage](linux-native-distribution.md#optional-local-linux-launcher-and-launch-folder-candidate).

## Reproduce actual private Linux GUI and launcher verification

```sh
/usr/bin/python3 scripts/test-generate-linux-launcher.py
CAMPAIGN_HOST=/absolute/path/to/campaign \
  CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
  apps/campaign-native/scripts/verify-launch-candidate-x11.py /tmp/native-launch-proof
```

The verifier owns a private auto-allocated Xvfb display, isolated XDG
directories and D-Bus/accessibility bus, and a disposable actual CLI child
relay. It tests a synthetic Unicode/whitespace/percent/quote/punctuation
folder with direct relative `--open` and actual generated `gio launch`,
using the real AT-SPI Open button rather than simulated backend calls.

Before explicit Open, the actual accessibility tree contains the exact
literal candidate and "No campaign open"; the wire contains only the four
strict empty-startup queries, and an independent CLI can acquire the package
writer lock. After one explicit Open, the wire path equals the literal
prefill (including relative `../` components), the independent CLI is
rejected by the writer lock, and every independently fetched Live is null.
Explicit Close releases the package and a fresh CLI reopens its original
unchanged campaign. No other mutation or public output is permitted. The
verifier cleans up only its exact synthetic processes, using token/executable
identity and Linux pidfds; it does not claim OS window-close behavior.

Malformed direct inputs (multiple paths, file URI, database file, missing
path, control character and invalid UTF-8) terminate before a host starts.
Actual `gio launch` with multiple folders is also rejected before any
host starts. Real-window and headless Rune developer tooling with a
script filename ending in `.campaign` starts the empty application without
prefilling or opening it. All fixture packages and launcher files are
synthetic and generated in private test locations; no real file association
or global desktop configuration is written.

## Verified candidate build

The exact private Linux X11/AT-SPI verifier passed using:

- Default development native binary SHA-256: `8ea05d5cb5ed61466daa28a6781d004ddc21f0097eb60946b358a79b41ddc48a`.
- Synthetic-fixture-feature native binary SHA-256: `f4c5f574a0263babdf913c40bc9e805a3d21578ecaec9c0b153f27b179f9135b`.
- Stable v26 CLI host SHA-256: `bc504398a4a64ac68e2d3dfbe7c71c7f9806327472e00b448982ccb19cbd5713`.

The optional feature-enabled binary independently verified that an explicit
launch candidate suppresses synthetic fixture startup. The native workspace
passed 332 tests in each of its default and all-feature configurations,
formatting, locked builds and denied-warning all-target/all-feature Clippy.
The headless workspace passed formatting, 295 locked all-feature tests
(including 63 CLI journeys), and denied-warning Clippy using the compact
debug/test profiles. Four launcher generator tests passed, including actual
GIO argument forwarding.

Actual screenshots:
[relative prefill](../apps/campaign-native/evidence/native-launch-relative-prefill.png),
[GIO prefill](../apps/campaign-native/evidence/native-launch-gio-prefill.png),
and [explicitly opened GIO package](../apps/campaign-native/evidence/native-launch-gio-opened.png).

This is a development-build and local launcher proof, not qualification of
a current optimized release or installer. The empty tooling-flag matcher
is tested independently; the optimized Rune build has no enabled tooling
flags.
