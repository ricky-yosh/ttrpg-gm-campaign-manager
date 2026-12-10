# Read-only GM faction hierarchy outline

This bounded B3 feature adds a deterministic, local, paged outline of
canonical accepted parent edges to the existing GM-only faction structure
surface. It is not a free-form organization chart or a new persistent
subgroup/reporting schema. Existing direct-child navigation, member
affiliation and directed ally/rival links are not changed. Archived
descendants remain labeled with their full exact IDs; duplicate names
cannot substitute for identity. Allies are not parent edges.

The outline is computed from the accepted catalog at panel mount and
recomputed after an exact acknowledged mutation using its freshly refreshed
catalog, not a stale pre-ack snapshot. Rooted parent cycles fail closed;
disconnected cyclic records do not invent descendants in a healthy root.
Bounded depth, catalog/node count, identity bytes, displayed UTF-8 names
and total row bytes fail closed instead of rendering unbounded data.
The local outline pager has 25 rows and sends no host mutation.

## Exact bounded verification

The isolated product passed 15 focused faction tests, all 633 native
all-feature tests (two ignored), strict Clippy/fmt and debug build, and
root all-feature/strict Clippy/fmt. Initial formatting, missing catalog
argument and alias compile issues, and incorrect disconnected-cycle test
expectation were corrected and retained as separate failures. The final
source includes a stale-versus-accepted-catalog remount test and a healthy
root versus disconnected cyclic node test.

The focused seeded-root actual GUI proof passed on native
`29a4d0239c1a3f00f2201752ee51918cb3c0028fa34aa8a2c1262a17f62791ae`,
host `115cff5a0e224da6478324e3e3388ebd7b49f676d21a5cd4d4e4554dc733d770`,
verifier `fc2bf66aa85c96a06725c6fbfccc0d5c3651df48c07341f6af77feea637cf6d2`.
The fresh synthetic package is explicitly prepared with an exact root
workspace destination and saved public NPC checkpoint through typed host
RPC, independently recorded before native launch. The actual native opens
that package, verifies the focused root and public held Player, opens the
root structure surface and physically operates the local page controls.
The outline shows 28 exact descendants including one grandchild, with
pages 25 → 3 → 25; direct child navigation rows stay separate at
27 children, pages 25 → 2 → 25. Duplicate names retain full exact IDs,
archived rows are labeled, and the ally-only faction is absent from the
outline.

The native wire has no workspace or campaign authoring mutation and no
Save; only campaign open and the explicit Player Play/Pause/heartbeat/Stop
lifecycle occur. Held Player images are byte-identical and public-only;
fresh raw campaign equals the synthetic baseline, with stopped retained
public checkpoint and null live output. The seeded focus and staged
public checkpoint are setup, not claimed as GUI navigation. The earlier
[direct sub-faction navigation](native-direct-subfactions-proof.md)
remains its own exact proof. Attempts to combine directory/child
navigation and child panel opening encountered separate intermittent
action admission failures; no full combined traversal or child-focused
structure-panel acceptance is claimed by this seeded-root proof.

Report `ce348e4d9f41f223bd75bf8b8f90fdf9fbe8ba4e2cdec51cf6fdc1ed2d0db379`;
wire `a46ebb668a539a19c4f02e5f5c5b5429636bffb3f8986efa65e09cfa21ac38ef`;
setup receipt
`e125ae6c743910388014b09bda87e08c32b5aa463ba4685266191f2df303aa21`;
raw readback
`73fc19edd5e099b24e8b7d002642554e08aff811de15c251a7c647825515c338`.
Held raster
`ee896cf17553a81b5e372737f4ca10c80a339f6aa49a68ffc8398973fd05cc7d`.
Evidence `/tmp/native-parity-faction-hierarchy-v4-seeded-root-v14-actual/evidence`.

This is synthetic private Linux X11 evidence for a bounded GM-only
read-only canonical hierarchy. The arbitrary legacy named subgroup,
reporting and chart design remains an owner decision, not silently
implemented or deferred as a complete chart. Preserve original data and
legacy app until all cutover gates pass.

The registered selected-case wrapper also passed in 36.72 seconds on
clean source commit `d5c4c0f` and the same isolated exact binary pair.
Wrapper report `ed3656afe1ab1d03b29ba50cc13bdecbbba342b100c0ac9ca2a12101c73939d0`;
inner report `f456ed5efa6ad9a847202e1e1d3c2198b10b3d911a5b5995d8866d8a47542761`;
wire `5a966defdba7f8ad44a0ac39737ae88fbe6db1df5d4e1a2e31d340b64999165d`.
Evidence `/tmp/native-parity-d5c4c0f-faction-outline-registry/evidence`.
Independent review confirmed the registered verifier's argument-only
adaptation preserved the scenario and assertions.

The exact combined optimized stage later exposed a direct-child pager
harness race: a control located before the directory-scroll checkpoint
could remount before the physical click. The initial optimized run
reached both outline pages but retained direct page one; no host
authoring mutation occurred. V16 resolved the direct Next but failed
before Previous when its fresh enabled tree and direct state read
differed during a heartbeat. The final v17 waits passively for two
stable exact current target observations (name, ref, enabled action,
bounds, GM focus and closed unique-ID wire) after scroll settling,
then issues one physical click without semantic replay.

The corrected v17 passed on the exact
[combined optimized pair](native-a568047-optimized-stage-proof.md).
Independent audit verified 28 successful correlated native request/ACK
pairs, the exact seeded root and both complete local pager cycles,
duplicate IDs and archived labeling, exclusion of the ally-only
edge, no workspace/authoring writes or Save, exact fresh raw campaign,
stopped/null Live and the unchanged public held raster/tree.

Evidence `/tmp/native-parity-faction-hierarchy-v17-optimized-actual/evidence`;
report `e3b13d7fc73309b06c59f8b34cc0d6f75b8b7c15dbfd7d6243da13551d550bf1`;
wire `0c0c9b3402ad9022cc06e880f3126ba8b89d4323bc75fde5964cd5be3ed3644c`;
verifier `be4d1dff9438116799bc58c64e875a89aea65621c23add88289f28000d91dc41`.
The earlier optimized aggregate remains nonpassing; the separate root
scope remains unchanged (not a combined child-navigation/structure test).
