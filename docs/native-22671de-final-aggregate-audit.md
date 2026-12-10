# Frozen 22671de final-registry aggregate (complete, nonpassing)

This is an immutable synthetic Linux GUI regression result, not a passing
aggregate, a release certificate, physical projector acceptance, or an
owner-package compatibility result. The seven corrected targeted retests
below are separately passing evidence on the indicated pinned binaries.

## Exact frozen invocation and independent audit

- Source commit: `22671de5f3e28ce58dd4b616777c0f3f9c82a3ce`. The frozen
  checkout at `/tmp/native-parity-final-candidate/source` still resolves to
  that exact commit with a clean tracked status.
- Registry runner SHA-256:
  `7316807fc1f0b8a26ac9ecd1bb4a90013f516503ff23fac4714e62bed238d190`.
- Ordered registry manifest `registry.tsv`:
  `cdc27fe0df328179000111fe303acc76adb9e9890366945e16b100886f8d1dc7`.
- Frozen aggregate `/tmp/native-parity-final-candidate/summary.json`:
  `34044e7d209f066648f768becbd87f2bd93cbbf6f32051b0bd65c441d0949deb`.
  `registry.exit` and `summary.exit` are both **1**. The aggregate
  explicitly records `complete:true`, `passed:false`,
  `allObservedPassed:false`, seven failed cases, no missing cases/results.

The three exact sibling binary pairs were independently rehashed from their
retained stage files. All use host
`586b3fa090f6dd42223746cca044489c352e64c72564b99a73259d3a4b2b5e24`.

| Partition | Native SHA-256 | Selected | Passed | Failed |
|---|---|---:|---:|---:|
| Ordinary optimized release | `682b63b9d2f2dfbb7849d196203a08bb46b6e82301b440f297383b625a7608a4` | 105 | 101 | 4 |
| Nonshipping debug replay | `74ada87303c6597b97d32080ce6ad53d59708f1c8c0bb65b9bcfd19b8bd45929` | 26 | 23 | 3 |
| Nonshipping development fixture | `60cd6cdd2f88b2efa4792f0590e6485000facb50f81e89cdb53e94a48da4ec05` | 2 | 2 | 0 |
| **Total** | | **133** | **126** | **7** |

Independent audit rehashed all **133** per-case report files against their
exact hashes embedded in `summary.json`, verified every report's source,
clean state, runner, host, native, binary mode, replay/fixture flags, one
selected case and matching one result, and compared the common **149**
tracked verifier hashes to the retained frozen source files. All 133 case
identities are unique. All seven nonpassing results have `exitCode:1`;
no runner-level timeout is reported (some verifiers failed an internal
bounded assertion). The 133 report hashes are preserved in the exact hashed
aggregate rather than copied into redundant prose.

## Original failures (not overwritten)

| Registry ordinal / case | Frozen mode | Observed boundary | Original report SHA-256 |
|---|---|---|---|
| 15 `visible-records` | Release | Dirty navigation Cancel prompt not observed after prior exact private comparison/Quick Capture; original action admission lacked settled checkpoint witness. | `fb0a44bdd1228a1381d803b2f28b12605cded022cb0cf7219d41d1d5dcca45e9` |
| 27 `recent-gm-tabs` | Release | Both recent rows not observed after one menu click; actual GM retained exact current draft, closed menu and held Player. | `9c5dd6fed5bec7e7846f96c27266293cf116c7f7fd15400e6c324835165f7153` |
| 30 `search` | Debug replay | Fixed replay could not find `record-search-query`. | `1dde8fe95fc9a6d2fbc2dc8336cea633203b28e3ed3a7b617f15531a9de46d3e` |
| 68 `relationships` | Debug replay | Independent fresh Player capture's GM `npc-0` fell outside the drawn sibling viewport. | `e525f6e7838dfce466057c6290d3bf7a4b587b19c48b71db02fe27a0b22f8894` |
| 69 `faction-membership` | Debug replay | Independent fresh Player capture's GM `npc-0` fell outside the drawn sibling viewport. | `76a6c9da428f2d28bd42198f2a698659a3ba1c6f23810e59c13ba1e083591ebe` |
| 97 `map-authoring-pager` | Release | No first staged ghost after one Stage pin edit; 30 geometric samples had zero ghost registration. | `9e0601fbf83e7f2601f7e7d472dee608c0baf4357d353fe42dcfbaa0e226b77c` |
| 102 `map-public-title` | Release | Second clear-title Apply's direct accessibility admission changed before its sole dispatch; no clear request emitted. | `793d16545d1c7d3f1ab8aafb63f5acf3c311caaf2c87a762298cb1a8b25216db` |

These are observed failure boundaries, not blanket proof that the product
itself was defective or that all failures were solely harness errors.

## Seven independently reviewed, committed targeted retests

All seven separate execution directories have `gui.exit=0`. The executed
verifier bytes independently match the indicated committed source blobs.
Release retests keep the original optimized pair; relationship and faction
retests use the exact nonshipping replay pair. Search's replacement is actual
release X11 rather than the earlier timed replay; that changes the *current*
registry classification, not the frozen partition counts.

| Case / correction commit | Retest mode and evidence root | Executed verifier SHA-256 | Passing report/result SHA-256 |
|---|---|---|---|
| Visible records `b70a2d7` | Actual release, private one-to-one relay; `/tmp/native-parity-visible-records-final-retest-v3/evidence` | `37cee478dfcdbc52839e989a62d280fbea6eed6fbdeb29f1b27c7b3c0d9c1035` | `81c25df8bdee9d08dafddd7846a982d65c573a1f553d87d493076d9f4caf453b` (`report.json`) |
| Recent GM tabs `295a594` | Actual release, direct unproxied sibling; `/tmp/native-parity-recent-gm-tabs-final-retest/evidence` | `06835ed2d7b08529b8dca0ea53cea17e2f0621b8071c2d31926b29ccbd617e47` | `bdb75722239245111e2b68d4b1bf9fddf7be2b0a9cba6ac87411816544c249ad` (`report.json`) |
| Search `c1e4a12` | Actual release, private relay replacing replay; `/tmp/native-parity-search-final-actual-v3/evidence` | `f1507baaa4e770b6e010fee493484f7f74aff3cf74641439b6fc4f6ed470331e` | `6038c8ed4e18ae6f937d2f5c44439b3ace8578a1d9ed185d6b63219e08558bc9` (`report.json`) |
| Relationships `7c7e1bc` | Actual and nonshipping debug Player replay; `/tmp/native-parity-relationships-final-retest/evidence` | `3c17273e4c74a44d961e6a018dde769286ecd2e178f6e9c610f1bf4c53d58283` | `a073e60c0127ad7efee16dcad8c37517183df2c4ea1d7b686737886adb4550dd` (parent `gui.log`) |
| Faction membership `ce85d36` | Actual and nonshipping debug Player replay; `/tmp/native-parity-faction-membership-final-retest/evidence` | `1ed48918e0e862533eaf6959dfa9c708eeee8077a67991f23806ac74407f4538` | `c1a48acfdd8309920f57e0732aee3e05ed8e842d333bf3f3534b411993921117` (parent `gui.log`) |
| Map authoring pager `7390fe8` | Actual release, private relay; `/tmp/native-parity-map-authoring-final-retest-v2/evidence` | `7fe6e4735f47dc7b8bd0accaeb64902772bef7bcf80abe6d723d3f9cae280d0f` | `08c0279ac3f8f15d9d1dd1bfb9457efb5ddca2ff044125e8f8475c7c2836f5ca` (`final-result.json`) |
| Map public title `6ba7244` | Actual release, private relay; `/tmp/map-public-title-predispatch-reacquisition/evidence` | `7ffd4716bea056a86107e7c17a7c4e860fcd68ffff4aaa20ba760a83ec2c9be6` | `7c5acf18195bf5e98a6199389e1b3a6e52b9c7a6c76d72c131f4bc0feafa922c` (`final-result.json`) |

Detailed coverage and adverse/intermediate outcomes remain in the seven
case-specific proof documents: visible records, recent GM tabs, Search,
relationships, faction membership, map authoring pager, and map public
title. The failed original and any incomplete intermediate retest are
retained. The passing retests do not establish a clean combined run and
do not qualify product changes made after the frozen source.

## Late warning scan

The final 17 cases (registry ordinals 117–133: Session Quick Capture/beat
title/beat note/body sections/metadata/places recovery, Thread and NPC
recovery, Location/Faction dossier recovery, large-campaign transport)
contain 103 `*.log` files. Independent search found **zero**
`rune: unkeyed sibling shift` warnings in those files, so this late portion
adds no new unkeyed identity scope to the previously observed eight.
Earlier warning scopes remain separate product issues, not retroactively
fixed by a passing verifier retest.
