# Current optimized Linux candidate: notice correlation refresh (43cf2fc)

> **Historical artifact:** this report covers `43cf2fc`. The
> latest focused optimized stage and its exact evidence are recorded in the
> [consolidation audit](native-consolidation-audit.md). All remaining notice
> and release limitations continue to apply.

**Local engineering review only; redistribution remains uncleared.**
This is a bounded comparison against the earlier
[74a9de3 compiled-input/notice review](linux-final-candidate-notice-review.md),
not a complete linked/shipped SBOM, a notice bundle, source offer, toolchain
or minimum-OS qualification, or legal advice. No GUI, source changes or
additional builds were used.

## Exact current stage

Current local stage:
`/tmp/final-linux-candidate-43cf2fc/{manager,manager-evidence}`.
Built from clean committed `43cf2fcc7fe965617ff3caf8854a8381c4c12024`
by the same locked, offline, optimized/default-off git-archive workflow.
The build metadata differs from the historical 74a9de3 stage only by
`sourceRevision`. Both checksum sets were independently verified, including
all file byte sizes/hashes bound by the stage manifest and evidence index.
The exact six-file payload remains two executables, project LICENSE,
README, manifest and checksum list; the private evidence is separate.

| Candidate evidence | SHA-256 |
| --- | --- |
| CLI `campaign` (36,038,760 bytes) | `676806bc40e21ccdcfa362b5b71b697b1f03734cb618cbdf1485bf97b46d5f62` |
| GUI `campaign-native` (68,431,424 bytes) | `a7f9badb3224b91024e10cc35645d2132b59a21bf2f9a46fb3a65b5a01e4204c` |
| Stage manifest | `af15dbd1a32750114dfbcf4098225353f46ad3e186beb4d14a5d6717826d594d` |
| Stage SHA256SUMS | `29d130cd82b9bdb1cee442074c0535e49b9761540c9054c9b902953c9f3609a6` |
| Evidence index | `3fad1a58e323cd2ee8d9ce46e28a8c52ab78ce75cf694f105c1d49476567445b` |
| Evidence SHA256SUMS | `d1eb2ae0155d0a88348ab06153b2817ca77f9720ddc1929871167dbd448cb8cd` |
| CLI build evidence | `31dd693ca9cfa3f5a8bac49d2153b3c196e89e987747c08b3d4c6dbfea5c31ca` |
| GUI build evidence | `61795d8945a870f03dfbae0a78ecf776146e2a83a479f7b175720d92be1964bc` |
| CLI ELF evidence | `d0dcf67ca9f231c4de6d1a5def13332a8045488e7f425d1f68ffaca32eb7042f` |
| GUI ELF evidence | `0bc661a0c2588b75db0286cc2d147245cfaf20ee8c3bda0426a79e4b66022089` |

The root and native committed lockfiles and package manifests are unchanged
between the two exact source commits. The original 479-package inventory
`/tmp/campaign-linux-license-inventory-final-74a9de3.json` SHA-256
`429497abf3982fa06c7670ecfa10799d5846542aa1a5fad3d19d2941e12daeae`
remains the applicable resolved comparison set. Headless/native lock
SHA-256 values respectively `424a017cba5edfb83c57b2f79d235c01af9414635799745e16ccc91d6b16877e`
and `6d0c2d3a2b5b815920dc2fff1d14bdb61978d3935fb1700f476572f100934714`.
The payload LICENSE and README are byte-identical to the old stage
(`c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4`
and `5252e2aaf32a18ac70c5fb91a82d03804fca4813c841daccbd11017ddfe091d8`),
and still do not include a third-party notice bundle.

## Compiled units and notice gaps are unchanged

Re-correlated each actual package instance against the exact current
committed lockfile and previous inventory (unique name/version/source).
Compared the **multisets of complete normalized Cargo artifact rows**,
not their nondeterministic stream ordering:

| Category | CLI | GUI |
| --- | ---: | ---: |
| Compiler-artifact rows (fresh=false) | 290 | 411 |
| Build-script-executed rows | 43 | 57 |
| Compiled distinct identities | 236 | 333 |
| Host-only / target-only / both distinct identities | 53 / 139 / 44 | 43 / 221 / 69 |
| Resolved identities | 240 | 340 |

CLI all 333 rows exactly identical to old stage; GUI's 468 rows differ in
only the normalized output filenames for the one **campaign-media** target
library, changing generated rlib/rmeta suffix
`540ff82f6f208ce6` to `9b1b030cc6fb677d`. Every other field of that row
and every other row is identical, including package identity, feature
selection, profile, target role, executable selection and actual
build-script native link requests. The current union remains **470**
compiled identities (99 shared; 444 registry, 22 Git, four local). All
444 observed registry cache archives were again hashed read-only
(60,416,423 bytes) and exactly match committed lock checksums. Rune's
tracked checkout has no changes at the exact pin
`7327a8767ca7bddf1e6cf4a09aa38fe8be9aac3a`.

The same **34** missing root-notice candidates, **15** MPL-identified
GUI target libraries, and **six** publisher-reported dirty archives are
actually compiled in the current candidate. Their exact roles and all
previous native link requests remain unchanged; compiling a target library
is not proof of final linked/shipped code. The four unresolved target
wrapper/root notice gaps remain:

- genawaiter 0.99.1 — CLI target lib;
- genawaiter-macro 0.99.1 — CLI target lib (not a proc-macro target);
- pack1 1.1.0 — CLI target lib with bytemuck;
- libwebp-sys 0.9.6 — CLI and GUI host scripts and target lib; wrapper
  MIT notice gap distinct from the vendored COPYING/PATENTS candidates.

The 15 MPL candidates still include opuscule, spellbook, and 13 Symphonia
packages. Exact applicable file/source and modification obligations,
including constituent notices/dictionary material and dirty archive
provenance, remain to be reviewed rather than inferred from package
metadata. See the historical review's complete field/source role detail.

## Positive embedded asset identification reverified on the current ELF

Bounded exact pinned Git blobs (each at most 10 MiB) searched against both
staged GUI executables read-only. **All 14 historical positive matches**
are still present as complete byte-identical sequences: Inter Regular,
Medium and SemiBold TTFs plus all eleven `pan_*.png` Chromium-derived
middle-click cursor images. Every blob matches the SHA-256 listed in the
[historical exact asset table](linux-final-candidate-notice-review.md#positively-identified-embedded-assets).
The three pinned notice blobs also retain their exact previous SHA-256:

- Inter SIL OFL 1.1 notice:
  `262481e844521b326f5ecd053e59b98c8b2da78c8ee1bdbb6e8174305e54935a`.
- Rune third-party notices (Chromium-derived cursor BSD-3-Clause terms):
  `7c3ebcc4e3302d57767608d9e55a95aca3ebb0461b3e20b5fabf6820d49e628b`.
- Rune root LICENSE:
  `b1fe69afe2f6fe0884efc8936dab69bbdf3a319b3828a965ee1304fbd6a60021`.

This is a positive identification of those actual complete bytes, not an
exhaustive list of embedded or transformed/generated assets or their
rights. The historical negative raw-blob checks are not reasserted as a
current absence audit.

## Current immediate ELF/system boundary

Both captured ELF records were independently rechecked against new
non-executing `readelf --wide -h -l -d -V -n` output with the exact same
tool SHA-256 `4a387d80a70e6e97ef940a666fab59d5c38e7cf19ff907192fa983cb8505a7de`;
raw output SHA-256 values exactly match their current evidence:
CLI `409972e97fe0b27362bd897270b211cba8531d25a5ba75dc643485bd3960a96d`,
GUI `98f356581523a09f35ddd48d2fb2e1a739601b2476f111ad17b34a0b7e2a0e8c`.

Both are still little-endian x86-64 ELF64 PIEs, same normalized system
interpreter `/lib64/ld-linux-x86-64.so.2`, precisely the same four immediate
DT_NEEDED entries (`libgcc_s.so.1`, `libm.so.6`, `libc.so.6`,
`ld-linux-x86-64.so.2`), no reported RPATH/RUNPATH, same required version
IDs including strong GLIBC_2.35 and weak GLIBC_2.39. Comparing sanitized
outputs to the historical candidate, CLI differs only in build ID
(`b8b973c7d2374bc3a05673ccd0e6a05ac08cf4d2`); GUI differs in executable
entry point/program layout addresses/sizes and build ID
(`080dd8bc85e5aefd7d486e5c2f90668e8006f4d5`), not loader/NEEDED/version
requirements. Review machine system package versions are still libc6
2.41-12+deb13u4 and libgcc-s1 14.2.0-19, all four known files resolving
under /usr/lib/x86_64-linux-gnu. None is separately bundled in the payload.
Runtime dynamic loading and actual supported OS/minimum requirements
remain separate, not established by these immediate ELF records.

Local read-only comparison logs:
`/tmp/compiled-correlation-43cf2fc.log` SHA
`43948fa5105128b1736a05348f8318c9298813d72318fc5a42b002a2b5fa36fa`;
`/tmp/compare-candidate-43cf2fc.log` SHA
`7693ebd4c28756b62ec33d303ad19a8c714e919cd18be6a6169ac8c51c019b82`.

**No distribution clearance.** The historical four notice gaps, applicable
MPL/source availability, third-party notice and actual embedded/generated
native and toolchain content, plus system/runtime attribution and
qualification remain open. The current optimized local stage does not
itself resolve those obligations.
