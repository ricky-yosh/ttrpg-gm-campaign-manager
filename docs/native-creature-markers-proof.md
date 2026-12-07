# Native private fictional creature catalog and decorative markers

The GM Characters directory now opens an explicit fictional creature catalog.
Create a blank immutable source definition, create an instance from an exact
active definition, and edit an instance's display name and private notes.
Opaque custom fields and historical source provenance are carried through
without reconstruction. A separate map panel allows choosing an exact active
fictional NPC/creature source and clicking the artwork to stage a decorative
marker, canceling the local ghost, confirming placement, or reviewing/removing
an existing marker from only that map. Historical sources remain retained even
when archived or missing. No operation saves, moves the party, reveals map
objects, publishes a player card, or changes Presenter selection.

Host admission checks exact campaign/package, revision, focused layout/tab,
UI mount epoch, editor admission and host generation. Draft and source
selection are local and cannot bypass explicit confirmation using Save or
navigation. Each successful edit is checked against the exact expected whole
campaign transition, independent same-revision list/get or map/token query,
and complete typed acknowledgement. Unsupported or uncertain successful
responses never retry; private retained draft text/point is recoverable for
copying and explicit discard. The client now classifies undeclared methods
conservatively as possibly mutating; the v26 `system.describe.queries` list
is an explicit allowlist, with a real-host discovery regression.

## Actual evidence

Environment: Rust toolchain used for the migration; software Vulkan Rune
renderer (Mesa llvmpipe), no production package. Exact independently staged
v26 host `/tmp/player-links-v26-host/campaign`,
SHA-256 `bc504398a4a64ac68e2d3dfbe7c71c7f9806327472e00b448982ccb19cbd5713`.
Native default and all-feature locked test suites each 265 passed, zero failed; strict all-target all-feature Clippy, nested
format check, locked development build and scoped `git diff --check` exited 0.
The discovery test ran against that actual host. Required root format,
locked all-feature workspace tests (295 passed), and strict all-target/
all-feature Clippy also exited 0. No legacy source changed. Independent
reviewer approved the exact acknowledgement and readback paths, historical
identity behavior, draft and recovery handling, and inspected both real GUI
screenshots.

```sh
# in apps/campaign-native, stable host configured explicitly
CAMPAIGN_HOST=/tmp/player-links-v26-host/campaign cargo test --workspace --locked
CAMPAIGN_HOST=/tmp/player-links-v26-host/campaign cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo fmt --all -- --check
cargo build --locked
```

Two actual Rune scripted-input/rendering journeys exited 0, with GUI trees,
RPC wire logs, final screenshots and independent fresh CLI readback:

- `scripts/verify-creature-markers.py /tmp/creature-marker-proof4`: a disposable
  synthetic catalog contains a retained archived definition/instance/marker,
  an active opaque custom definition and NPC, and generated fictional artwork.
  The GUI creates one definition, creates one instance, revises its metadata,
  rejects Save while a local review is present, cancels the first marker
  ghost, explicitly confirms one placement and one historical map marker
  removal, then explicitly saves. The readback proves exact opaque data,
  historical provenance, archive state, new marker's distinct ID and exact
  reference, exact unchanged unrelated campaign fields (including visibility
  and party), and no Live frame. Wire counts exclude movement, reveal and
  presentation stage. `final.png` shows the new fictional marker and blank
  Presenter; checkpoints record local review and active source directory.
- `scripts/verify-creature-recovery.py /tmp/creature-recovery-proof4`: a real
  host accepts exactly one definition creation; a test proxy alters the
  successful reply to an unsupported synthetic shape. GUI exposes the retained
  private values, explicit Refresh re-inspects without replay, retained input
  is copied/discardable, and the owner explicitly discards then saves. Fresh
  CLI open confirms exactly one definition and no Live frame. `recovery.png`
  and three trees record retention/discard and the resulting saved state.

The proof confirms fictional identity/provenance and generic artwork marker
metadata only. It does not claim cross-map transfer, full artwork composition,
external catalog import, actual physical monitor behavior, any tactical
adjudication, or final distribution/platform parity.
