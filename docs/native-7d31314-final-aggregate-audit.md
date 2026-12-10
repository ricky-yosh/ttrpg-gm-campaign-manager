# 7d31314 complete frozen GUI registry — independent audit

**Complete, not passing: 129/133 original passes, four original failures, zero missing or outer runner timeouts.** Both registry and summary exit 1; strict aggregate `passed=false` and `allObservedPassed=false`. All four failed originals have separately passing targeted corrections, independently reviewed and committed, on the identical frozen product binaries; this does not retroactively pass the strict aggregate. No new product code between frozen source and the four correction commits.

Evidence root `/tmp/native-parity-identity-candidate`. Exact frozen clean source `7d31314963375aef26d3535471b6b148a8608882`; runner `7a586de419fab409d5e669b832411eba1e024fccba709f7cee24ea631a26bc9a`. Independently rehashed all **133 per-case report manifests** against each exact digest retained in summary.json, all **150 verifier source files** against the actual frozen checkout and Git commit, matched all case modes/one-result complete flags/source revision/clean state/replay/fixture flags and exact expected pair hashes, and rehashed all three pairs. Registry TSV exact case/mode equality; no missing, timeout, duplicate or wrong-profile result.

| Binary scope | SHA-256 native | Original pass / fail |
|---|---|---|
| Release (106) | `d1edf754dfa8da1d1bd9513e98af203adb761794f0a5649687628263eb04b17e` | 104 / 2 |
| Debug replay (25; nonshipping) | `4f58fbb36c1718e22cb7c88632c3842c8d43d98e8320b9c2a9246070da5b083a` | 24 / 1 |
| Development fixture (2; nonshipping) | `0d3ae695615de25b4b1c0e4600f0c6eb805b20ccfc9c0f9038e86dfe15625094` | 1 / 1 |

Shared exact host `3cac43e65328164cf9783c02d667255ae2c66f51b80524637702b61c0d085b14`.

| Aggregate artifact | SHA-256 |
|---|---|
| summary.json | `10bef0ddf0a7109170039f10309fb3f36a0e7e709d9bee97062ae8a03632f9f0` |
| registry.tsv | `d3347cd570ea61e81474a65ecf19bdddf430389b2d3eb758386e052e72c68b7e` |
| registry.txt | `bff2172f03d18e07c03566c04c66e386aeb76fec77ba3707acff3791ee48462e` |
| registry-run.log | `484dd0dba7720b34db3e03e664142ec2e7d00e9bc995903c95800d1b521549d0` |

## Four original failures and separate exact-pair corrections
Each original report hash below refers to nonpassing immutable report, not the correction. All four separate GUI exit markers 0, executed script hashes independently byte-matched committed verifier; all launchers pin/recheck the appropriate frozen pair.
| Case | Original report SHA-256 | Separate correction |
|---|---|---|
| workspace | `3f9676a18af68998f694ffa7660101e1fa34ab7b64e151f38add203970cba39f` | 680adeb: actual development fixture, one background tab physical focus after exact settled heartbeat/owner/geometry; full scope completed |
| records | `f424436a833b96aa73246a1df6b5695a545b1017c6c50be447efbcad08ef3953` | b0350d5: offscreen debug timing-only one-shot dirty navigation/Cancel; same original archive/delete/restore and all downstream assertions |
| session-places | `88d7279287b0e3a9fd8886b322cd856e3117f24e44d8630e4bff60e8d35fedeb` | d336df1: actual optimized X11, settled exact clear-beat Review once, all prior raw/held/visit/order/recovery/Save checks retained |
| location-faction-dossier-page | `99e08d09c7274fd34de3ca8c93d19f69d13ace385df30db372ec0e29e72aa73d` | 15a360a: actual optimized X11, unique enabled Action interface before each single artwork slot opening; full owner/raw/held/privacy checks retained |

| Correction | Executed verifier SHA-256 | Evidence |
|---|---|---|
| workspace | `f33848b3da739e8bfc674a1627eb213db37642eed4713a7596a585cf71e81854` | /tmp/native-parity-workspace-focus-admission/evidence |
| records | `aa231d7a3e8e10167cf121f4440f55d0c4b0dc58c3765c9aef45a4bb3e4a5d8e` | /tmp/native-parity-records-timing-only/evidence |
| session-places | `b39e6ad7527ed7f35b8c035a03c3babad53d55d8bb00240d86fbc1cb80eaf8cb` | /tmp/native-parity-session-places-clear-review-admission-v3/evidence |
| location/faction | `cbf5d5e25d2a159cf3b4b53622df1c27b73af712bb37051d5b1ce971e436a90f` | /tmp/native-parity-location-faction-action-admission-v2/evidence |

Original failure mechanisms: workspace local focus emitted no workspace.apply request; records fixed dirty replay could not find draft-nav-cancel (no archive/NPC write); Session Places one Review emitted no review panel or beat mutation; dossier button snapshot lacked Action interface (no dispatch). Separate corrections preserve original proof assertions and do not replay those actions. Intermediate failed setup/verification remains distinct from final corrected PASS evidence. See committed individual proof documentation for raw wire and image hashes.

## Prior 22671de seven failures now direct original passes
All seven previously failing original cases passed this new frozen registry directly with committed verifiers. Exact new report hashes:
| Case | Report SHA-256 |
|---|---|
| visible-records | `c85e5e649f9e288294af6b0fce0b36689d5fcae324721b270597ed8436ebfa98` |
| recent-gm-tabs | `e6ed48055a98ad67c32bfcf21985625ccfad8030fa1b019b7224f610d3896fb0` |
| search | `78afd2e4205492137abef9e1b6f61f2c6175b304572ab7781ed895ff335630ca` |
| relationships | `ebdb8ee025e9a43d3880a55b963c0686f6530fea546038d45c4dda4c28914a2c` |
| faction-membership | `0a3335c992818bd601d209c4abed645256fc07ae3ebdb3d86560fc7570055fab` |
| map-authoring-pager | `b010fa070da7fa8f8bac6b8fe9d5d66b904905831cdde10b9dc60aee2862741a` |
| map-public-title | `7d7170c10cd82c8832f3021a9cf61fffc94fdff68d40aa599fcc5c1b52d9dda4` |

## Diagnostic scope and gate
Scanned all 889 captured case-local *.log files: zero unkeyed sibling-shift/positional identity diagnostics (searched unkeyed, positional identity, keyed and unkeyed, reconcile child). This is captured-log scope only: some helpers suppress stderr, so absence in retained logs does not prove absence in every process or runtime path. No claim of all warnings eliminated, physical display/projector qualification, owner-backed campaign validation, macOS or distribution/release clearance. Current stage/benchmark is separately audited; strict current suite remains nonpassing even though all 133 cases have a direct or targeted passing witness on the frozen binaries. A new strict all-pass registry run would be distinct evidence and is not implied.
