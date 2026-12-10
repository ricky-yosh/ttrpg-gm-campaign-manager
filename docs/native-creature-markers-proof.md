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

## Dynamic actual-X11 uncertain acknowledgement regression

The separately frozen `81298de` aggregate's older fixed-clock recovery
journey failed before `creature-catalog-confirm` mounted; no definition
mutation or malformed acknowledgement was exercised. Its original failed
result is retained. The registered recovery case now uses the exact
sibling actual-X11 verifier, with passive fresh-object/settled-wire
admission before one semantic click per action.

On the frozen exact native `a61d50aeb706931fa33ba78d3236fd90e20f4e247a933d0bb561dc76c7e81075`
and host `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`,
the final dynamic verifier passed on a fresh fictional package. It
observes one successful definition creation at revision 1, deliberately
corrupts only its acknowledgement, preserves the private input, requires
explicit Refresh without retry, and explicit retained-draft Discard
before the single Save at revision 2. The same-session read-only
history probes and actual reconciliation response show exactly one
undo step; Save advances to revision 3 without changing history.
Fresh raw readback exactly equals the synthetic campaign baseline plus
the returned definition, and fresh session history is empty. No Player
window is admitted and `presentation.live` is null; no held physical
display claim is made.

Independent review verified 31 matching successful app request/ACK
pairs, four separate read-only probes with disjoint unique IDs, exact
create parameters (including default reference metadata), one
reconciliation history ACK and one Save; no retry or instance,
token or publication mutation. Both exact binary hashes remain unchanged.
The preceding dynamic v3 reached GUI/close/fresh readback but its final
probe expected an unrequested creature-list query rather than the actual
reconciliation `history.status`; v4 corrected that assertion and the
Save revision boundary, then failed before Review at a remounted object.
The final v5 waits for the same exact enabled reference/action and
closed wire in two read-only observations. No semantic action replay or
unverified aggregate pass is claimed.

Evidence `/tmp/native-parity-creature-recovery-dynamic-v5-actual/evidence`;
report `2dea241e6078985f2aba1736f6573015c119113725be76b8938d616d86bfd0a3`;
wire `5b75c96f0de767eababecf5a1ab9fbea328780d8edb15bcab22af573da39d36e`;
history probes `8cc372829cb8151a5b87c962d949d3746190b0851c7e17d52ec1831979e6578e`;
verifier `ec3d5d982b78573d0a29fc5dfdf34fe047b9ed29da2cd7a8bd0c2bb495a8bb8c`.
The registry still includes the private marker lifecycle as a separate case.

The registered selected-case wrapper from clean `8594bb8` passed on
the same frozen exact pair, 13.41 seconds. Wrapper report
`f533581372004c3fa3638a2d2f1dafa834aa7037106684a456da240a368437c1`;
inner report `5c6bd8185b60abf12e218cfec8547857d110f26098e72c232de1931eeb2ca6ec`;
wire `5d28d815d17d20b36adbeef1acac94784bf2d6b1a5f1f8843d2d37c292cfdab1`.
Evidence `/tmp/native-parity-8594bb8-creature-recovery-registry/evidence`.

## Dynamic actual-X11 creature and marker lifecycle regression

The frozen `81298de` marker case also failed before its timed Confirm;
no marker/definition mutation was exercised. The dynamic replacement
recreates the original fictional seed: an active opaque Paper Fox
definition, a historical instance and its map marker created while the
source is active, then archived instance/definition, plus the active NPC
and generated artwork. An initial dynamic seed attempt correctly failed
when it tried creating a marker after archival; the final version
restores the original exact order. No actual GUI mutation occurred in
that failed setup.

The final dynamic verifier passed on the same frozen exact sibling
pair as the recovery proof above. Actual input creates one Paper Bird
definition; deliberately attempts Save during its local review with no
host Save; creates `Paper Fox One` from the original opaque definition
with private notes; updates its name only and retains both notes and
opaque statblock; opens the exact map and source; cancels one center
placement with zero token RPC; confirms one distinct center token; then
explicitly removes the exact old archived marker, not the new token.
The final explicit Save and fresh package readback preserve all
unrelated fields and historical identity. The new marker has exact
acknowledged x/y .5/.5, center anchor and footprint 1.

Independent audit verified **86** unique closed successful request/ACK
pairs, exact one each definition/instance/create/update/token
create/remove/Save, and no movement, publication or unintended write.
The only Save follows removal, and the final whole-campaign readback
matches the exact expected synthetic transition. The actual Player
window is absent and live output null; no held physical display claim
is made.

Evidence `/tmp/native-parity-creature-markers-dynamic-v3-actual/evidence`;
report `1f7f14c2b621245559a24a7211a5b1ce7d01985b73910af071a4a6d92af13244`;
wire `112318bd511121c6ae09264b59d6e46f281d190b3018111a65843381f2f5a173`;
verifier `770f92ba65d822101fe1d81efe00cca9304279129bdaf0eafc9ec6cedc39eb8a`.
The registered case now uses this dynamic exact-sibling verifier; the
older original aggregate remains nonpassing.

The registered case also passed on the exact new
[combined optimized stage](native-a568047-optimized-stage-proof.md)
(34.00 seconds; clean verifier source `63f1a84`). Wrapper report
`aeb1a85be2e5f6098ef3a3a40ed76eb6cbe9509e5a28d8c10cd3386b0e01b886`;
inner report `099ce3f5e2857ef49334971b7723e5fa36ea06cf710cd7d4b64a69cfeb897503`;
wire `938a10843a161b3d77189b9db27d021fe70895669b1c8a8e5470c718a4771409`.
Evidence `/tmp/native-parity-63f1a84-creature-markers-optimized-registry/evidence`.
