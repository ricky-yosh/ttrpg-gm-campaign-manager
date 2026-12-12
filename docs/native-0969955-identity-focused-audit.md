# Independent identity-focused verification (0969955)

Original strict nine-case focused batch is complete, **7 passed / 2 failed**, not an all-pass suite. Source commit `0969955668b40812117d6674ca92355999087c49`; reports all explicitly clean source, debug-replay profile, no fixture, no timeout. Independently matched nine product source digests and all 150 verifier source digests to Git commit, and rehashed both binaries. Host `586b3fa090f6dd42223746cca044489c352e64c72564b99a73259d3a4b2b5e24`; native `a565fe4c8e34c6ae766ce8ce66db4f33969ac5c8a3a10ddbec8d6a4659e7ba89`. Runner `7a586de419fab409d5e669b832411eba1e024fccba709f7cee24ea631a26bc9a`. Evidence root `/tmp/native-parity-stable-root-keys-check`.

| Case | Exit | Seconds | report.json SHA-256 |
|---|---:|---:|---|
| compound-pin-recovery | 0 | 48.68 | `1bf4b8b105c502a7976e416280b3ab25097c546d103b236f98aafd1079a54b45` |
| faction-membership | 0 | 186.44 | `4886430a1af2afbd8458ab64ee824cce241c0f745d5838d59dcaffdd5f28faa3` |
| host-restart | 0 | 40.07 | `79db5629ae946ba2c6b61849f69db69946dd4aaa726ec933a6d4a254b0e6597c` |
| map-authoring | 0 | 91.28 | `f09eb59cc61702007c35bb22d3c9853b64332bf431f138418182b79f5eb4685c` |
| note-images | 0 | 177.69 | `944f5acfe3ee76a79f03116242846a8e15417dd8bdc5bade206b4bc8e3b85c46` |
| public-cards | 1 | 209.15 | `5958ece3db73b1ec32608233ffc48e66e3bcdb1ca8073f604520d4ae9eb8f4ba` |
| records | 0 | 136.19 | `f58a1f5901dbd2a7d941304d9f0a0d3e7a454574de14514d270421dcab9c3bc4` |
| relationships | 0 | 248.24 | `116dbaf003f94ee7fac870854804248633791669cdc511e7a281bd19adaccfac` |
| story-editors | 1 | 14.6 | `c4e2c3fb14885fa2690ca211408b03cef4fe8c28902e5913af668bbc825a5ef2` |

All 53 case-local runner/capture logs scanned, no unkeyed/positional identity diagnostics. The two failed originals remain failed: story-editors dirty prefix script exit 2; public-cards actual X11 subjourney timed out awaiting exact campaign.save ACK. The original strict batch exit is 1. Story has a separate independently reviewed timing-only corrected retest PASS0 on the identical pair (script SHA `92843bf774f8075ead5414c55485ee830221ef402dd57f345ede4f86436c82b8`, commit dc9f361); 14 +125 ordered method/ACKs all true, dirty Cancel no write, exact whole DTO fresh readback, single each update/create, five Saves, public-only Player, stopped Session/Thread reopen. Its four logs contain no targeted warnings. Public Cards subsequently passed a separate full corrected retest, described below; the strict original remains nonpassing.

Eight deterministic root identity cases passed (five root_keys, three root_identity); full native 688 passed/2 ignored, full root 332 passed including 70 CLI journeys; both fmt and strict all-feature Clippy passed; native clean-package default-off locked offline debug build and target clean passed. Initial fixture-only failure was corrected before these final checks. No release build/physical monitor/macOS/representative owner-campaign claim follows from this focused debug batch.

| Log | SHA-256 |
|---|---|
| focused-root.log | `7a952202c9d3c2173745bebd1301032b19a5b4e6b2b105f407f7fc7ecb8f65a9` |
| focused-mode.log | `924483f300d526b6947a1f5afb071023a162dc9a9e9642be23392a16684f6789` |
| all.log | `2c00a219da96285d8d05853420b74409a36ec8c3a318fa635510f5d3d6ef0313` |
| clippy-all.log | `2ee0800fc9b829df597aae65e3a646c0136463b2b1832f20de429f892e115232` |
| build.log | `2c5c7e9e979d284a04a11f938f09265c9a2145e1fdd24d3c2539ec638ba6fddb` |
| root-all.log | `b74f932eb3e890c9d4a40b0320da80a711875ae5f9f2dd5c4cd22183df7acd09` |
| root-clippy.log | `b49f5e4ea8c631ab42bea2eba4f5e0184c778ffef7f8b8990073b27b8ff21411` |
| affected-run.log | `68268a134b2f74895f8d29d091e65ed97430e8fe72317e48050eddb8ed95e7f5` |

## Separate corrected Public Cards retest

The original resumed branch accepted exact card concealment and owner
readback, recovery and subsequent heartbeat acknowledgements, but emitted
no Save request. The first corrected verifier v1 failed earlier at a stale
Item tab accessibility ref (`UnknownObject`), before its qualified Save.
V2 independently qualifies the exact current GM item-tab, local card-open,
conceal action and Save with a fresh paused checkpoint, current owner,
stable current accessibility identity and unchanged wire. It sends each
semantic action once, never retries a dispatch, and retains all previous
raw, held-player, resumed-card and adverse-response assertions.

V2 passed the full combined journey on the identical debug pair. Independent
review observed 343 ordered method pairs: 124 main, adverse 26/14/28, and
27/60/64 Player branches. Main has two configuration changes, three reveal
changes and three explicit saves; adverse branches have no replay, Save or
publication. Both actual conceal branches independently checked exact
selected Item tab/owner, two matching current action observations, card
conceal ACK revision 2, complete readbacks, recovery and fresh heartbeat,
and one exact Save revision 3. All five held rasters were byte-identical;
resumed live Thread title and literal description excluded private canaries.
Independent fresh host readbacks checked complete raw campaign/item/thread
and stopped/null endpoints in-process. The nested transparent relay records
ordered method pairs, not JSON-RPC IDs. The captured main and adverse logs
contain no targeted identity warning; nested GUI stderr is not retained by
that verifier and is not claimed warning-free.

Evidence `/tmp/native-parity-public-cards-save-admission-v2/evidence`:
- verifier `9b20a5cb22e006583c21644e2169cf0361c8622a4189bc7a873a70c3728c96ba`
- full exit log `b81bafe3f86fcbec6d2dc3b430c1b560ee76780ae9435b56b09d4b6075801170`
- main wire `1b721e53177df9b20a70c360fe0e37bb4fb01abe1daa98db43ee714d7a459ded`
- held-before/held-after/resumed wire `77ad0000cb148f2cc6d873a6bd6f48e82770a581d9c289a3f19be18aa913e864`, `196739f82df350edabf3730974e28f54ba6b0780b34cd832c75a43998203b1ae`, `da96400a2fcad16fdc83c77d79359ad67d998ad10f3dcfda56edc66173677a6b`
- qualified Save receipts `d31e3303473b04ec7f3de580ab2bc2d0776d04c495a8a264865125acfcf6b6cf`, `a59d2647176e8e647ebb4d62143247d39f96a369840560b415734338041b23d4`.

The strict nine-case batch remains 7/9; its two separately corrected passing
retests provide scoped current evidence and do not rewrite that result or
qualify an optimized binary, physical display, or clean combined registry.
