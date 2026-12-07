# Linux dependency notice and source triage

**Status: candidate evidence only.** This bounded pass does not produce a
redistribution-ready NOTICE, an SBOM, a determination of the linked or shipped
dependency set, or legal clearance. No retrieved license text is copied into
the repository. Treat the exact links and content hashes below as inputs to the
final release notice/source review. No builds, installs, or dependency changes
were required.

## Scope and method

- Input: the existing 479-package locked Linux candidate inventory for
  `x86_64-unknown-linux-gnu`, expanded scan SHA-256
  `be5bd02801bdbca1b8f4c0ccc4b761a1667bebb187f646eacf49f96bf00256c4` (the local temporary report, not a release manifest).
  It identifies **34 missing local top-level candidates**, 15 MPL-2.0
  declarations, and 13 overlapping packages: **36 unique package/version targets**.
- Locked SHA-256 at this pass: root `Cargo.lock`
  `424a017cba5edfb83c57b2f79d235c01af9414635799745e16ccc91d6b16877e`,
  native `apps/campaign-native/Cargo.lock`
  `4f34961cfb41c4918f5363f3dde193606342b409ab9219b00d2e3498ba404468`.
  The exact cached registry `.crate` archives for all 36 targets were read
  without extracting or executing dependency source. SHA-256 matched every
  corresponding lock checksum; archived Cargo.toml name/version/license and
  publisher VCS commit/path matched the inventory. This verifies the bytes
  against the current locks, not the identity or intent of the publisher;
  extracted source/build identity is a separate release check.
- For all 16 distinct publisher repository+commit groups, fetched the official
  GitHub repository tree at the exact publisher-supplied commit, then bounded
  candidate files at that exact revision. Each reported upstream notice blob
  matched the tree entry Git blob SHA-1 (hash of Git blob header plus bytes);
  its SHA-256 is recorded below. For missing root candidates, inspected bounded
  root manifest/README files and likely package subdirectories; this was not
  an exhaustive recursive review of every source file or bundled component.
- This metadata graph includes normal/build edges, not necessarily code or
  assets in shipped binaries. Re-run the inventory for the selected release
  checkout/target and identify the actual built/embedded/system-library/asset
  set before selecting notices or fulfilling obligations.

### Post-session-beat inventory comparison

The repeated locked Linux inventory after native session-beat integration
(`88a1141`) has local report SHA-256
`429497abf3982fa06c7670ecfa10799d5846542aa1a5fad3d19d2941e12daeae`
(`/tmp/campaign-linux-license-inventory-post-beats.json`).
Independent JSON comparison with the expanded report above confirms the
same 479 exact name/version identities and metadata entries: removing the
new `sourceProvenance.packagedVcsDirty` field from each repeated entry
makes the complete JSON objects equal. The missing root-candidate count
remains 34; the MPL-2.0 declaration count remains 15. The current root lock
hash remains unchanged; the post-beat native lock SHA-256 is
`6d0c2d3a2b5b815920dc2fff1d14bdb61978d3935fb1700f476572f100934714`.

Six packages declare publisher-reported `packagedVcsDirty: true`:
`codespan-reporting 0.13.1`, `data-url 0.3.2`, `http 1.5.0`,
`percent-encoding 2.3.2`, `spellbook 0.4.2`, and `weezl 0.1.12`.
The other 473 entries have null, not affirmative evidence of a clean tree.
The pinned repository revisions therefore are provenance hints, not proof
that the exact packaged source equals the upstream checkout. This repeat
covers candidate metadata only: exact archived/extracted source review and
actual shipped-component/notice obligations remain release gates, not
legal clearance or a current shipped-set determination.

## Result

| Classification | Count | Status |
| --- | ---: | --- |
| Missing local root candidate, exact pinned upstream repository-root candidate located | 30/34 | Candidate located; package/component applicability and terms still need review. |
| No local or checked pinned wrapper/root notice candidate | 3/34 | genawaiter, genawaiter-macro, pack1: manifest metadata only; appropriate original notices remain unresolved. |
| Vendored component notices located, wrapper notice still missing | 1/34 | libwebp-sys: pinned vendor COPYING and PATENTS match archive bytes; wrapper MIT gap remains. |
| MPL-identified packages with candidate evidence | 15/15 | 13 Symphonia packages use one exact pinned root MPL candidate and archive source headers; opuscule and spellbook archive LICENSE matches upstream. This is **not** MPL compliance. |

## Exact pinned upstream candidate files

Each commit link points to the publisher-supplied repository revision. Each
file link names the exact verified blob; the SHA-256 below is computed from
that blob, not from a generic SPDX text or latest default branch. Repeated
hashes across commits are expected for identical files. Root files may be
shared across crates or concern a different component; do not infer scope
from filename/metadata alone.

### AccessKit/accesskit — `f302622255`

Pinned [repository tree](https://github.com/AccessKit/accesskit/tree/f3026222559c7f5f46d8f25cb7404de68eb149f0) (`f3026222559c7f5f46d8f25cb7404de68eb149f0`). Packages: `accesskit@0.25.2`.

- [LICENSE-APACHE](https://github.com/AccessKit/accesskit/blob/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-APACHE) — SHA-256 `62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a`.
- [LICENSE-MIT](https://github.com/AccessKit/accesskit/blob/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-MIT) — SHA-256 `23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3`.
- [LICENSE.chromium](https://github.com/AccessKit/accesskit/blob/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE.chromium) — SHA-256 `845022e0c1db1abb41a6ba4cd3c4b674ec290f3359d9d3c78ae558d4c0ed9308`.

### AccessKit/accesskit — `6d0a5fef47`

Pinned [repository tree](https://github.com/AccessKit/accesskit/tree/6d0a5fef47a2b4a4395b8689eb6db9d35874f7f8) (`6d0a5fef47a2b4a4395b8689eb6db9d35874f7f8`). Packages: `accesskit_consumer@0.39.3`.

- [LICENSE-APACHE](https://github.com/AccessKit/accesskit/blob/6d0a5fef47a2b4a4395b8689eb6db9d35874f7f8/LICENSE-APACHE) — SHA-256 `62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a`.
- [LICENSE-MIT](https://github.com/AccessKit/accesskit/blob/6d0a5fef47a2b4a4395b8689eb6db9d35874f7f8/LICENSE-MIT) — SHA-256 `23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3`.
- [LICENSE.chromium](https://github.com/AccessKit/accesskit/blob/6d0a5fef47a2b4a4395b8689eb6db9d35874f7f8/LICENSE.chromium) — SHA-256 `845022e0c1db1abb41a6ba4cd3c4b674ec290f3359d9d3c78ae558d4c0ed9308`.

### aretta-ai/aristo — `b6f9585a26`

Pinned [repository tree](https://github.com/aretta-ai/aristo/tree/b6f9585a26a5ff2064134143aa10c813d2795546) (`b6f9585a26a5ff2064134143aa10c813d2795546`). Packages: `aristo@0.4.1`, `aristo-macros@0.4.1`.

- [LICENSE](https://github.com/aretta-ai/aristo/blob/b6f9585a26a5ff2064134143aa10c813d2795546/LICENSE) — SHA-256 `e581d9bf9d912c35c1c4c975edd5bb696ef232e0e193fdcd518257b9dff41e55`.

### bryal/opuscule — `eb32fc40a3`

Pinned [repository tree](https://github.com/bryal/opuscule/tree/eb32fc40a31589f96db833a48e4d3624fa400896) (`eb32fc40a31589f96db833a48e4d3624fa400896`). Packages: `opuscule@0.2.2`.

- [LICENSE](https://github.com/bryal/opuscule/blob/eb32fc40a31589f96db833a48e4d3624fa400896/LICENSE) — SHA-256 `66a3107d5ad6a058aab753eaac2047ccb2ed0e39465dd0fe5844da3e300d5172`.
- [LICENSE-XIPH](https://github.com/bryal/opuscule/blob/eb32fc40a31589f96db833a48e4d3624fa400896/LICENSE-XIPH) — SHA-256 `01e1167d54a096d123cf6dfbbeb19587278845c6481d2d66d545669846079551`.

### aclysma/profiling — `8271551172`

Pinned [repository tree](https://github.com/aclysma/profiling/tree/8271551172eb6fa4cba47369aedd93790c623df9) (`8271551172eb6fa4cba47369aedd93790c623df9`). Packages: `profiling@1.0.18`.

- [LICENSE-APACHE](https://github.com/aclysma/profiling/blob/8271551172eb6fa4cba47369aedd93790c623df9/LICENSE-APACHE) — SHA-256 `10d30a673cd5e9349bdc02aeb48f14b3386d27d0da32df8f0a555d4aa16aa551`.
- [LICENSE-MIT](https://github.com/aclysma/profiling/blob/8271551172eb6fa4cba47369aedd93790c623df9/LICENSE-MIT) — SHA-256 `c8167fdeeed46d3f244d3f85c5bf998ce889343691c32be2c61a8bc4b5c08333`.

### ashvardanian/SimSIMD — `fb7cbdda3d`

Pinned [repository tree](https://github.com/ashvardanian/SimSIMD/tree/fb7cbdda3d187e4875cef71f2d16c1b739bff38f) (`fb7cbdda3d187e4875cef71f2d16c1b739bff38f`). Packages: `simsimd@6.5.16`.

- [LICENSE](https://github.com/ashvardanian/SimSIMD/blob/fb7cbdda3d187e4875cef71f2d16c1b739bff38f/LICENSE) — SHA-256 `c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4`.

### helix-editor/spellbook — `2d278335f5`

Pinned [repository tree](https://github.com/helix-editor/spellbook/tree/2d278335f592defadeb1133917481bf510b5e635) (`2d278335f592defadeb1133917481bf510b5e635`). Packages: `spellbook@0.4.2`.

- [LICENSE](https://github.com/helix-editor/spellbook/blob/2d278335f592defadeb1133917481bf510b5e635/LICENSE) — SHA-256 `1f256ecad192880510e84ad60474eab7589218784b9a50bc7ceee34c2b91f1d5`.

### gfx-rs/rspirv — `8afc3d0ac8`

Pinned [repository tree](https://github.com/gfx-rs/rspirv/tree/8afc3d0ac8e158128cd1410bb2e4b4c26ab11bb4) (`8afc3d0ac8e158128cd1410bb2e4b4c26ab11bb4`). Packages: `spirv@0.4.0+sdk-1.4.341.0`.

- [LICENSE](https://github.com/gfx-rs/rspirv/blob/8afc3d0ac8e158128cd1410bb2e4b4c26ab11bb4/LICENSE) — SHA-256 `cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30`.

### pdeljanov/Symphonia — `6d533f2615`

Pinned [repository tree](https://github.com/pdeljanov/Symphonia/tree/6d533f26150953a882a6a111ebd13f0abf7129d5) (`6d533f26150953a882a6a111ebd13f0abf7129d5`). Packages: `symphonia@0.5.5`, `symphonia-bundle-flac@0.5.5`, `symphonia-bundle-mp3@0.5.5`, `symphonia-codec-aac@0.5.5`, `symphonia-codec-pcm@0.5.5`, `symphonia-codec-vorbis@0.5.5`, `symphonia-core@0.5.5`, `symphonia-format-isomp4@0.5.5`, `symphonia-format-mkv@0.5.5`, `symphonia-format-ogg@0.5.5`, `symphonia-format-riff@0.5.5`, `symphonia-metadata@0.5.5`, `symphonia-utils-xiph@0.5.5`.

- [LICENSE](https://github.com/pdeljanov/Symphonia/blob/6d533f26150953a882a6a111ebd13f0abf7129d5/LICENSE) — SHA-256 `c76f740d1521b9bed9ca7a04ad526c310493c62621b1341d623b431736533b30`.

### DioxusLabs/taffy — `0064bd54cb`

Pinned [repository tree](https://github.com/DioxusLabs/taffy/tree/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a) (`0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a`). Packages: `taffy@0.15.1`.

- [LICENSE](https://github.com/DioxusLabs/taffy/blob/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/LICENSE) — SHA-256 `f97daf1a0124413dccf399a4e6626b4b74acd05282f80b6d64ac82225650b77a`.

### tursodatabase/turso — `2829ee1662`

Pinned [repository tree](https://github.com/tursodatabase/turso/tree/2829ee1662bd01d79f60c2c170af684a2b50af86) (`2829ee1662bd01d79f60c2c170af684a2b50af86`). Packages: `turso@0.8.0`.

- [LICENSE.md](https://github.com/tursodatabase/turso/blob/2829ee1662bd01d79f60c2c170af684a2b50af86/LICENSE.md) — SHA-256 `b646f9ee8bcaf87e8de75153b9df7a2861c7ac445c87e741768b3c2bccf47bc5`.
- [NOTICE.md](https://github.com/tursodatabase/turso/blob/2829ee1662bd01d79f60c2c170af684a2b50af86/NOTICE.md) — SHA-256 `efbb757e38448cca646247fd07a4201735533acad9aa1e92184821c02fff9e94`.

### tursodatabase/turso — `607bff9fd0`

Pinned [repository tree](https://github.com/tursodatabase/turso/tree/607bff9fd0e547a25a97b3bf06e83bcc5d99d53c) (`607bff9fd0e547a25a97b3bf06e83bcc5d99d53c`). Packages: `turso_core@0.8.3`, `turso_ext@0.8.3`, `turso_macros@0.8.3`, `turso_parser@0.8.3`, `turso_sdk_kit@0.8.3`, `turso_sdk_kit_macros@0.8.3`, `turso_sync_engine@0.8.3`, `turso_sync_sdk_kit@0.8.3`.

- [LICENSE.md](https://github.com/tursodatabase/turso/blob/607bff9fd0e547a25a97b3bf06e83bcc5d99d53c/LICENSE.md) — SHA-256 `b646f9ee8bcaf87e8de75153b9df7a2861c7ac445c87e741768b3c2bccf47bc5`.
- [NOTICE.md](https://github.com/tursodatabase/turso/blob/607bff9fd0e547a25a97b3bf06e83bcc5d99d53c/NOTICE.md) — SHA-256 `efbb757e38448cca646247fd07a4201735533acad9aa1e92184821c02fff9e94`.

AccessKit also has the distinct `LICENSE.chromium` candidate; Turso has
`NOTICE.md` in addition to its root MIT-style license at both pinned
commits. Preserve and review these separate attribution candidates rather
than substituting a generic license file. Likewise, opuscule has a distinct
`LICENSE-XIPH` file. No third-party file applicability is assumed here.

## Unresolved wrapper/root notices (four packages)

These are *bounded negative search results*, not proof that a license was
never granted. Do not invent a copyright line or substitute a generic
license text as if it were the original notice. Obtain an authoritative
package-specific original notice or approved attribution resolution before
redistribution if that package/component is shipped.

### `genawaiter@0.99.1`

Pinned [repository tree](https://github.com/whatisaphone/genawaiter/tree/b7e93c2d444a5c63e94e14f6809c8dc27785c1c7) (`b7e93c2d444a5c63e94e14f6809c8dc27785c1c7`): no matching root notice file. Checked archive, root manifest/README, and applicable likely package directory candidates.

- Pinned [Cargo.toml](https://github.com/whatisaphone/genawaiter/blob/b7e93c2d444a5c63e94e14f6809c8dc27785c1c7/Cargo.toml) metadata only; SHA-256 `976e626e7931f71616d71a9affc97b297a1d55171e7c33bc5028b41c1726a6e4`.
- Checked pinned root README files contained no license-related text matching the bounded scan; no corresponding notice artifact found in the archive.

### `genawaiter-macro@0.99.1`

Pinned [repository tree](https://github.com/whatisaphone/genawaiter/tree/f48046a9f66fbd2e535d5614fa7fe0d0b1a6a046) (`f48046a9f66fbd2e535d5614fa7fe0d0b1a6a046`): no matching root notice file. Checked archive, root manifest/README, and applicable likely package directory candidates.

- Actual pinned [genawaiter-macro/Cargo.toml](https://github.com/whatisaphone/genawaiter/blob/f48046a9f66fbd2e535d5614fa7fe0d0b1a6a046/genawaiter-macro/Cargo.toml) declares the legacy spelling `MIT/Apache-2.0`; SHA-256 `a1c63a093f4df6472cb3fd912e5e94c22b13632963b95d444ecf491572be2c5b`, verified against the subtree blob. No matching shared-root or macro-local notice in checked paths.
- Checked pinned root README files contained no license-related text matching the bounded scan; no corresponding notice artifact found in the archive.

### `libwebp-sys@0.9.6`

Pinned [repository tree](https://github.com/NoXF/libwebp-sys/tree/4007a323c1dcc4ad11d70ddadffc51ecfa1dbb5e) (`4007a323c1dcc4ad11d70ddadffc51ecfa1dbb5e`): no matching root notice file. Checked archive, root manifest/README, and applicable likely package directory candidates.

- Pinned [Cargo.toml](https://github.com/NoXF/libwebp-sys/blob/4007a323c1dcc4ad11d70ddadffc51ecfa1dbb5e/Cargo.toml) metadata only; SHA-256 `e8fa9813934a847cd404f30ea93848fac2adbd3b6afe8eb55c773398a79e3306`.
- Pinned [wrapper .gitmodules](https://github.com/NoXF/libwebp-sys/blob/4007a323c1dcc4ad11d70ddadffc51ecfa1dbb5e/.gitmodules) identifies the
  `vendor` submodule as webmproject/libwebp at gitlink
  `95ea5226c870449522240ccff26f0b006037c520`.
- Archived `vendor/COPYING` and `vendor/PATENTS` match the exact
  upstream submodule [COPYING](https://github.com/webmproject/libwebp/blob/95ea5226c870449522240ccff26f0b006037c520/COPYING)
  SHA-256 `5aec868f669e384a22372a4e8a1a6cd7d44c64cd451f960ca69cc170d1e13acf`
  and [PATENTS](https://github.com/webmproject/libwebp/blob/95ea5226c870449522240ccff26f0b006037c520/PATENTS)
  SHA-256 `cc3273e0694ea5896145e0677699b53471b03ea43021ddc50e7923fbb9f5023c`
  (both verified Git blob hashes at that submodule revision). This establishes
  the **vendor notices** candidate only, not the Rust wrapper MIT notice.
  The alternate Chromium Gitiles URL returned HTTP 403; the actual official
  GitHub submodule repository was accessible. Actual vendored codec source
  and applicable third-party patent/attribution terms still require review.

### `pack1@1.1.0`

Pinned [repository tree](https://github.com/Lokathor/pack1/tree/fb975e9d592d94fe4624908ebfae3a71c984d3ff) (`fb975e9d592d94fe4624908ebfae3a71c984d3ff`): no matching root notice file. Checked archive, root manifest/README, and applicable likely package directory candidates.

- Pinned [Cargo.toml](https://github.com/Lokathor/pack1/blob/fb975e9d592d94fe4624908ebfae3a71c984d3ff/Cargo.toml) metadata only; SHA-256 `b6e9eae213907cbd6b06be7c7393e18b122c2a454143aaffea0e88def1aa93f9`.
- Checked pinned root README files contained no license-related text matching the bounded scan; no corresponding notice artifact found in the archive.

## MPL source and constituent material review

All 15 MPL declarations are reachable from the native resolution graph only
in this sample, not proof of actual linked content. The 13 exact Symphonia
0.5.5 archives contain MPL source-header examples, listed in the archive table;
their shared pinned upstream root license hash is recorded above. The two
remaining packages have root notices in their exact archives:

- **opuscule 0.2.2:** archived `LICENSE` and `LICENSE-XIPH` hashes exactly
  match the two upstream candidates above. Review the constituent Xiph
  notice/patent-related terms as well as MPL, and any code/source actually
  distributed.
- **spellbook 0.4.2:** archived `LICENSE` hash exactly matches the upstream
  candidate above. Its actual archive `.cargo_vcs_info.json` declares
  `git.dirty: true`, although the temporary inventory had omitted that field.
  The pinned commit alone **cannot stand in for the packaged source**.
  Retain the exact verified registry archive and verify the actual release
  source/patches; do not promise recipients source equivalence based only
  on the commit URL. Archived separate material candidates include
  `tests/legacy/license.hunspell` SHA-256
  `3f7ddd07c296edbfe0a47c7bcc82038ad347a2c4f672345b24f95c624db68513`,
  `vendor/en_US/license.txt` SHA-256
  `df84246204e3c54cd24aebbc23714235f5fc41d754d53b65444a2afbf070130f`,
  and `vendor/fr_FR/license.txt` SHA-256
  `1f256ecad192880510e84ad60474eab7589218784b9a50bc7ceee34c2b91f1d5`.
  These test/dictionary assets are not presumed to be embedded in the executable;
  if they are distributed, account for their terms separately.

For any actually distributed MPL-covered executable component, separately
review the exact terms, including source availability and recipient
information under [MPL 2.0 §3.2](https://www.mozilla.org/en-US/MPL/2.0/)
and preservation of applicable notices under §3.4. Verify the exact covered
source form (including any actual local modifications), its durable distribution
mechanism and recipient instructions. A publisher commit pointer or a cache
archive hash alone is not source availability to recipients. Obtain a suitable
release/licensing review; this report is not a legal conclusion.

## Exact cached archive evidence (all 36 unique targets)

All entries below were present in the local Cargo registry cache
and matched the exact lock SHA-256. “Root candidate” means a file in the
registry archive itself, not the upstream repository root. VCS path is the
publisher-reported path inside the pinned repository above; absent path/dirty
metadata is not proof of a clean package. The optional MPL example is a
bounded source-header marker read from the archive, not a source audit.

| Package/version and declared license | VCS path | Exact archive SHA-256 | Archive root candidate / MPL marker |
| --- | --- | --- | --- |
| `accesskit@0.25.2` — `MIT OR Apache-2.0` | `accesskit` | `4e883d1d28c5fd5568c79ed2d2bd48d9f2fd3945c8974ed0f53690ceddb051be` | none |
| `accesskit_consumer@0.39.3` — `MIT OR Apache-2.0` | `accesskit_consumer` | `d3c24cf7f7bebc256ccf27aa3a1e41a3bac8c3ceb8f6a6a61ec987f9f0fca43d` | none |
| `aristo@0.4.1` — `MIT` | `crates/aristo` | `fcdeefa800110050103e2459a2f8dbdbd560ad046e30f1f87e24ce19c2cb8bde` | none |
| `aristo-macros@0.4.1` — `MIT` | `crates/aristo-macros` | `d64a66d21a80182b35b1741997a6d2456911f54b7eb1918aa4e2382fc205268d` | none |
| `genawaiter@0.99.1` — `MIT` | not declared | `c86bd0361bcbde39b13475e6e36cb24c329964aa2611be285289d1e4b751c1a0` | none |
| `genawaiter-macro@0.99.1` — `MIT/Apache-2.0` | not declared | `0b32dfe1fdfc0bbde1f22a5da25355514b5e450c33a6af6770884c8750aedfbc` | none |
| `libwebp-sys@0.9.6` — `MIT` | repository root | `54cd30df7c7165ce74a456e4ca9732c603e8dc5e60784558c1c6dc047f876733` | none; vendor notices above |
| `opuscule@0.2.2` — `MPL-2.0` | repository root | `418827b94acaa183462024021324b6e733086466375604eb60e584c7acd4462c` | `LICENSE`, `LICENSE-XIPH` |
| `pack1@1.1.0` — `Zlib OR Apache-2.0 OR MIT` | repository root | `e3b7bb0ecf2e447b1f20ee94ee79ef6eed1e9d4b3c36ce1903b9dea3bf205523` | none |
| `profiling@1.0.18` — `MIT OR Apache-2.0` | `profiling` | `3d595e54a326bc53c1c197b32d295e14b169e3cfeaa8dc82b529f947fba6bcf5` | none |
| `simsimd@6.5.16` — `Apache-2.0` | repository root | `f4fb3bc3cdce07a7d7d4caa4c54f8aa967f6be41690482b54b24100a2253fa70` | none |
| `spellbook@0.4.2` — `MPL-2.0` | repository root | `0d204abcbdf8e88729306a8d0ca01a79d8a49969fe1f84696909d6dbc4321c1a` | `LICENSE`; **dirty:true** |
| `spirv@0.4.0+sdk-1.4.341.0` — `Apache-2.0` | `spirv` | `d9571ea910ebd84c86af4b3ed27f9dbdc6ad06f17c5f96146b2b671e2976744f` | none |
| `symphonia@0.5.5` — `MPL-2.0` | `symphonia` | `5773a4c030a19d9bfaa090f49746ff35c75dfddfa700df7a5939d5e076a57039` | none; e.g. `src/lib.rs` |
| `symphonia-bundle-flac@0.5.5` — `MPL-2.0` | `symphonia-bundle-flac` | `c91565e180aea25d9b80a910c546802526ffd0072d0b8974e3ebe59b686c9976` | none; e.g. `src/decoder.rs` |
| `symphonia-bundle-mp3@0.5.5` — `MPL-2.0` | `symphonia-bundle-mp3` | `4872dd6bb56bf5eac799e3e957aa1981086c3e613b27e0ac23b176054f7c57ed` | none; e.g. `src/common.rs` |
| `symphonia-codec-aac@0.5.5` — `MPL-2.0` | `symphonia-codec-aac` | `4c263845aa86881416849c1729a54c7f55164f8b96111dba59de46849e73a790` | none; e.g. `src/aac/codebooks.rs` |
| `symphonia-codec-pcm@0.5.5` — `MPL-2.0` | `symphonia-codec-pcm` | `4e89d716c01541ad3ebe7c91ce4c8d38a7cf266a3f7b2f090b108fb0cb031d95` | none; e.g. `src/lib.rs` |
| `symphonia-codec-vorbis@0.5.5` — `MPL-2.0` | `symphonia-codec-vorbis` | `f025837c309cd69ffef572750b4a2257b59552c5399a5e49707cc5b1b85d1c73` | none; e.g. `src/codebook.rs` |
| `symphonia-core@0.5.5` — `MPL-2.0` | `symphonia-core` | `ea00cc4f79b7f6bb7ff87eddc065a1066f3a43fe1875979056672c9ef948c2af` | none; e.g. `src/audio.rs` |
| `symphonia-format-isomp4@0.5.5` — `MPL-2.0` | `symphonia-format-isomp4` | `243739585d11f81daf8dac8d9f3d18cc7898f6c09a259675fc364b382c30e0a5` | none; e.g. `src/atoms/alac.rs` |
| `symphonia-format-mkv@0.5.5` — `MPL-2.0` | `symphonia-format-mkv` | `122d786d2c43a49beb6f397551b4a050d8229eaa54c7ddf9ee4b98899b8742d0` | none; e.g. `src/codecs.rs` |
| `symphonia-format-ogg@0.5.5` — `MPL-2.0` | `symphonia-format-ogg` | `2b4955c67c1ed3aa8ae8428d04ca8397fbef6a19b2b051e73b5da8b1435639cb` | none; e.g. `src/common.rs` |
| `symphonia-format-riff@0.5.5` — `MPL-2.0` | `symphonia-format-riff` | `c2d7c3df0e7d94efb68401d81906eae73c02b40d5ec1a141962c592d0f11a96f` | none; e.g. `src/aiff/chunks.rs` |
| `symphonia-metadata@0.5.5` — `MPL-2.0` | `symphonia-metadata` | `36306ff42b9ffe6e5afc99d49e121e0bd62fe79b9db7b9681d48e29fa19e6b16` | none; e.g. `src/flac.rs` |
| `symphonia-utils-xiph@0.5.5` — `MPL-2.0` | `symphonia-utils-xiph` | `ee27c85ab799a338446b68eec77abf42e1a6f1bb490656e121c6e27bfbab9f16` | none; e.g. `src/flac/metadata.rs` |
| `taffy@0.15.1` — `MIT` | repository root | `31f7bd2d97198df05186f93a3a3c306845f40e8b3c22bf9279cdd7e5cf5fea7d` | none |
| `turso@0.8.0` — `MIT` | `bindings/rust` | `deb4cd3f179499e7477582e7033c032de1d88f5ff6a5f0f341e381e1e5e5f165` | none |
| `turso_core@0.8.3` — `MIT` | `core` | `810ee7b139fd6aa9304cb2fa278c1be0bb964c92457e2a24c1d384196ce5e217` | none |
| `turso_ext@0.8.3` — `MIT` | `extensions/core` | `e5003ed7e98f082fe4114627c8d7c7ab569c27766e9bd350a0c09af06ad3fd46` | none |
| `turso_macros@0.8.3` — `MIT` | `macros` | `74770c0d0c8b272b479b5343f19dbd2f8f2677d85a4d6222fc214dcac2882beb` | none |
| `turso_parser@0.8.3` — `MIT` | `sqlite/parser` | `a69bb856ec8306ad7ed1c13fc61de6a79452bf646ca53d99bb4cc646d5bfc4ff` | none |
| `turso_sdk_kit@0.8.3` — `MIT` | `sdk-kit` | `819a17926d04dbeb5b03f00cdab6ed7351bbb6778d00840364b9af62bca02914` | none |
| `turso_sdk_kit_macros@0.8.3` — `MIT` | `sdk-kit-macros` | `8f315d7f8c5bba49d1c7ca000664a455085cb95f0fa8031c6dc1f67d6d0f28e1` | none |
| `turso_sync_engine@0.8.3` — `MIT` | `sync/engine` | `f8d37dca9e05cc090ca3d73083f82fc63b0d11c33550308ca5d93668a8441b71` | none |
| `turso_sync_sdk_kit@0.8.3` — `MIT` | `sync/sdk-kit` | `93fe4b961c9cc90f6339447dabfe83ed13a498721e41378932ab7eaf8ddd6976` | none |

## Remaining gates

- Establish the actual locked build source and linked/shipped dependency set
  for the final default optimized Linux artifact (including generated
  source, embedded assets/fonts, dynamic system libraries and build-time
  inputs possibly excluded from the shipped payload).
- Resolve the four root/wrapper notice gaps and verify the applicability,
  exact attribution and redistribution terms for the 30 located root
  candidates plus all other shipped components—not just these 36 packages.
- Verify license selection for OR expressions against authoritative original
  notices. Do not infer a choice from the first SPDX alternative.
- Assemble the release notice/source package only after independent
  applicable-term/source/asset review and verify its complete contents in
  the actual artifact. There is no signing, release authorization or
  approval to remove the legacy reference implied by this triage.

Reproduce the input inventory with
[`scripts/inventory-linux-rust-licenses.py`](../scripts/inventory-linux-rust-licenses.py)
using the locked Linux target and check each cached package archive against
the relevant lock checksum. The pinned official tree/blob links above
allow the same bounded notice-hash check without downloading source trees.
