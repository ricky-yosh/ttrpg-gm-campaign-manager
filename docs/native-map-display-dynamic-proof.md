# Settled actual native map display tools regression

The frozen 81298de original fixed-clock map display journey stopped
after one local calibration point. It did not send a calibration or
measure RPC; this was not a demonstrated geometry defect. The replacement
uses real private X11/AT-SPI, a genuine synthetic fixture, a saved exact
map workspace and private camera. Stage, Play, Pause, Configure, two-point
calibration, ruler, fog, explicit Save, Resume and Stop are admitted
through current real controls with one semantic dispatch each, never
input replay. The previous script remains historical.

The final v10 passed on exact frozen native
`a61d50aeb706931fa33ba78d3236fd90e20f4e247a933d0bb561dc76c7e81075`
and host
`977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`.
Independent audit matched 76 successful native request/ACK pairs and
32 separate read-only verifier observations, unique IDs, no errors,
no asset import or workspace mutation. Stage 14, Play 17, Pause 21,
Configure 26, calibration 35, ruler 44 (read-only), fog 49 (one
confirmation), Save 58, Resume 68 and Stop 73 were exact. The same
two normalized source points (.25,.25) and (.625,.5) were used for
calibration and measurement, 13.25m; the actual 288×216 artwork geometry
and seeded camera (.5,.5,.8) were verified. An explicit Save during the
unconfirmed fog draft was refused, then one confirmed fog operation and
a separate Save accepted.

Nine actual held Player screenshots were byte-identical
(`c499e96f9a1d0c84ce4e4d2eecd20dd56ddb068ed09031804e7528eaa1e0a312`)
and their accessibility trees identical
(`62762ec379cd2a72915210bd6926e62d11b6023ec19a671e9ec76367f2a57903`).
After Resume the public fog marker appears, with no private canary in
either Player tree. Optional automatic checkpoints are checked as exact
private accepted raw snapshots with empty drafts, unique revisions 2/3/4,
canonical path, permission and integrity evidence; not explicit Save.
An independent fresh host opens the saved campaign, reads exact map,
presentation status and null Live; the complete campaign equals the saved
raw result and differs from the fixture only by the intended map display
settings/calibration/fog and monotonic timestamp.

The verifier handles a bounded exact read-only GM accessibility retry,
and admits the source-defined focus-generation alternate footer only
alongside exact scoped accepted raw readbacks. No synthesized control
or uncertain semantic replay is used. This is synthetic virtual Linux
X11 evidence, with a seeded workspace (no directory navigation in this
case), not current release or physical hardware qualification.

Evidence: `/tmp/native-parity-map-display-dynamic-v10-actual/evidence`.
Report `373e6749b590fc4c4b8c594e3b5727a45945a55c09b1d7bd69a9d2f491f13225`;
wire `7e4f2de620c156a1ddec9195d83e1f680ce6837fc889b3cb64effe4bba80ffef`;
final raw `9e9af0d904b0eb5cf38bc94dab83659897bef61021b6e2c5d6d8e30f8345c7bc`;
final wire `a6e6a5ad21af6d702de42b42d4513ef5b223f8b2d95a6e62c0843826ff00ebc1`;
private checkpoint audit `f5ae97a81543d6b366f995b64d5f8ed07988f4e559cdfef7eeb711dca937bd70`;
verifier `a2aa60104a9335277abcbbca185fb2fed8843c4ee0c69f13f7733fcf7d16b915`.
The original aggregate remains nonpassing.

## Registered optimized 10787c1 rerun

The same registered case passed in 40.2 seconds on the exact
[clean staged 10787c1 pair](native-10787c1-optimized-stage-proof.md).
Independent audit matched 70 successful application request/ACKs,
one each of the scoped configure/calibrate/measure/fog/save and
Presenter transitions, unchanged held Player pixels and no private
canary, resumed public marker, exact fresh saved campaign and stopped
output, and two actual private accepted-state checkpoints. One bounded
read-only stale accessibility object retry was observed.
Evidence `/tmp/native-parity-10787c1-optimized-map-display/registered/map-display/evidence`;
report `2eba4f617b88410a0fd5d7639d709c57ffcd81267654b52722a2f336460b8797`;
wire `4e2a46a2abc811a0feb0c6e24ce1f87160acf80a1c46930cfa0923add9b68b84`;
fresh raw `a00899460d6174c190f69393ffbcea7b0cf352cd110af606cd7c5e4dc49d3895`;
checkpoint audit `c4ba93f4505af3628c8578805e921fbb4ed9be13479f5932bef800b3a5dbb9f2`.
The outer registry checkout included pending unrelated Session changes;
the actual tested binaries are pinned by their independent clean-stage
manifest. This is one optimized case, not a clean-checkout aggregate.
