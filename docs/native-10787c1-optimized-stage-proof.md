# Map image scope correction: clean optimized Linux stage

The exact product revision `10787c16108da1b5171f30467fa76e20bac0e8b4`
was rebuilt from a clean Git archive with Rust/Cargo 1.100.1,
locked and offline, release profile and no default features. This includes
the [map image Stop scope correction](native-image-jobs-proof.md#sticky-stop-and-the-exact-unrelated-map-image-owner)
after the combined a568047 product.

Artifacts: `/tmp/native-parity-10787c1-stage/manager`

| Artifact | SHA-256 |
| --- | --- |
| campaign (36,963,944 bytes) | `a5e6dc61e44f3137d15c2e8b2532f61586dbbeba3e8d245ce3033dacd6375ea4` |
| campaign-native (70,612,320 bytes) | `1a119d4e02e24d6acda666a63366d54e3887e5b5b5c0d3a7d523602da5b8c025` |
| stage manifest | `0745541175b16d264e0c98175bd4a75ac70c0f9d7b50c243fb49d661bcd305b7` |
| stage checksums | `6fb9ad26b3e77dfa68cd832d4ae6d9b4ee17d1fe807c486ecd84a8d3bfc66efc` |
| build evidence checksums | `bffc51e0e7cfc149ee9230ccd6dc5e597f4c15ea7267b5e14b2f8a1801532fdc` |

The stage, schema and packaged qualification exit markers are all zero.
The exact staged host validated 398 actual successful CLI results against
all 142 advertised Draft 2020-12 schemas. Packaged CLI synthetic
Save/Close/fresh reopen, actual isolated X11 GUI writer lock, exact
sibling host process trace, and ignored development-fixture startup all
passed. Evidence includes the stage logs, compiled-input/ELF metadata,
startup screenshot and process trace.

This is an intermediate local Linux engineering candidate, not a
release, redistribution approval or whole-current GUI regression pass.
A separate development-only fixture build is not part of the stage.
Physical projector, owner-copy, other-platform, distribution and puzzle
runtime gates remain distinct. Prior source and original campaign data
remain preserved.
