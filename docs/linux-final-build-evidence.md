# Linux final-build local evidence capture

This opt-in engineering evidence path complements, rather than replaces,
[Linux staging](linux-native-distribution.md), the locked dependency metadata
inventory and [bounded notice triage](linux-notice-triage.md). It does not
qualify a stage for redistribution or establish license compliance.

## Capture during the single actual optimized build

From a reviewed committed revision, on a Linux host with sufficient space for
the sequential optimized builds (plus the existing 1.5 GiB reserve), use:

```sh
mkdir -p /tmp/campaign-linux-artifacts
python3 scripts/stage-linux-native.py \
  --revision <approved-commit> --offline --jobs 2 \
  --output /tmp/campaign-linux-artifacts/manager \
  --evidence /tmp/campaign-linux-artifacts/manager-evidence
cd /tmp/campaign-linux-artifacts/manager
sha256sum -c SHA256SUMS
cd ../manager-evidence
sha256sum -c SHA256SUMS
```

Both destinations must be different and unused, with existing parents outside
campaign packages. The normal stage command without `--evidence` is unchanged.
It creates the same exact six-file local stage and no evidence directory. The
evidence option requires Linux `readelf` on PATH; it does not build an additional
target, rerun either optimized build, enable development features, modify the
selected checkout, copy dependency build outputs, or include evidence in the
distribution payload.

The archived committed source still builds the two approved binaries
sequentially with the same locked target/release/default-off options. Opt-in
adds Cargo's `--message-format=json-render-diagnostics` to each existing
command; the owned subprocess stdout is drained throughout the same build.
The script does not retain raw compiler diagnostics, source snippets,
build-script environment variables, or raw absolute cache/build paths.
Cargo progress on stderr remains ordinary local console output. The normalized
events include:

- Exact Cargo package identity where safely representable; local package
  IDs use relative committed-source identities. Remote locations must match
  the corresponding committed lock's source location and restricted public
  registry/Git URL syntax; other locations are redacted, not hashed or
  reproduced. Public source identifiers and relative package/target names
  remain in this local report. This is **not** a secret-scanning or
  externally publishable artifact; review before sharing.
- `compiler-artifact`: package, target name/kind/crate types, enabled
  features, profile flags/optimization, normalized output paths and final
  executable. Exactly one approved workspace binary artifact with the
  expected path and empty feature list is required per build; unexpected
  executable targets, non-optimized profiles and incomplete/malformed
  streams fail closed.
- `build-script-executed`: normalized requested linked libraries/search
  paths and cfg **names** only; values and env are excluded. Paths outside
  recognized source/target/cache/runtime-root classifications are redacted.

The parser and drain enforce a 128 MiB input stream ceiling, 4 MiB maximum
message, bounded message/artifact/file sizes and counts (20,000 retained rows
and 24 MiB serialized JSON per file), and the existing disk guards on
build/output/evidence filesystems. The process-group cleanup and inherited
stdout grace protect against an exited build leader leaving the capture
waiting on a descendant. Invalid, oversized or incomplete evidence fails the
opt-in staging attempt, rather than claiming partial evidence complete.

Before the private target tree is reclaimed, the script copies the exact
approved binary and runs bounded non-executing `readelf --wide -h -l -d -V -n`
against that staged copy. The report selects and normalizes known ELF header
and numeric program-header fields, classified interpreter, dependency and
runtime-path tags, ABI version needs and ordinary GNU build ID. Arbitrary
note descriptions, symbol strings, diagnostics and unrecognized fields are
omitted; suspicious path/library/version strings are redacted. The raw
readelf output is **not stored**, but its exact SHA-256 is retained along with
the invocation arguments and selected readelf executable SHA-256; capture has a 1 MiB output ceiling and 30-second
timeout. These values describe the exact executable, not the operating
environment's complete runtime load graph.

## Evidence files and verification

The separate directory is private (mode 0700; regular evidence files 0600)
and contains only:

| File | Contents |
| --- | --- |
| `campaign-build.json` | Normalized actual Cargo artifact/build-script events for the CLI build; exact staged ELF bytes/hash |
| `campaign-native-build.json` | Same for the Rune GUI build |
| `campaign-elf.json` | Selected normalized ELF evidence for the exact staged CLI; binary and raw readelf-output SHA-256 |
| `campaign-native-elf.json` | Same for the exact GUI |
| `evidence.json` | Source commit, provenance, target/compiler/locks, exact stage manifest/checksum and executable hashes, evidence-file sizes and hashes, limitations |
| `SHA256SUMS` | Exact hashes of the other five evidence files |

Check both directories independently and confirm the stage manifest, stage
SHA256SUMS and binaries match the hashes bound in `evidence.json`. Evidence
contains no dependency source archive or binary copy.

Both trees are assembled privately and completed before either no-replace
publication. Linux cannot atomically rename two independent destination
folders together: the evidence directory is published first; if a competing
stage destination appears before the stage rename, the command fails without
overwriting or deleting it, and the already complete evidence remains for
the **built candidate**, not a published stage. A failed build or capture
before publication leaves neither final directory.

## What still requires review

Cargo's resolved normal/build graph is only a candidate license inventory.
Actual compiler-artifact events narrow it to compiled units and selected
features, including host build helpers and procedural macros; they do not
prove which Rust code or assets survived optimization/dead stripping or
which generated/native objects were embedded. Build-script linked library
requests are not a proof of final link inclusion. DT_NEEDED/interpreter and
ABI versions are immediate ELF metadata, not all libraries later loaded
with dlopen or by graphics, portal or font services. Neither report is an
SBOM, complete notice file, source-availability offer or legal clearance.

Use the exact commit and locks from the evidence, and:

1. Re-run the locked target inventory on that commit, correlate actual
   package/version/source identities and compiled features, and review
   native static archives, generated sources/embedded scripts, Rust
   toolchain runtime/compiler-builtins and linked Rust code as applicable.
   Unknown or redacted identities remain unresolved; do not assume absence.
2. Verify exact cached registry archives against their committed lock
   checksums and pinned Git sources/patches. Review actual applicable
   license/NOTICE/COPYING/PATENTS files and embedded assets separately;
   existing missing wrapper/root notice candidates remain unresolved.
   Publisher VCS pointers are not proof of exact source, especially
   publisher-reported dirty archives. Determine and fulfill source-
   availability and modification/attribution obligations for any actual
   applicable MPL-identified or other covered components with qualified
   review, using exact archived source rather than a commit pointer alone
   where necessary. Preserve license terms and notices as required; this
   evidence intentionally does not distribute a source or notice bundle.
3. For an approved owned synthetic stage smoke, observe actual dynamic
   loads using bounded child-only process maps or file-open tracing, identify
   the host's system package/version/driver/font/portal prerequisites, and
   distinguish unbundled system components from shipped content. Do not
   trace the user's desktop or unrelated processes. Verify graphics, file
   dialogs, projector and startup across representative supported Linux
   targets. Review bundled versus system-library obligations separately.
4. Inspect pinned enabled asset declarations (including Rune fonts/cursors
   and generated shader data), source/notice files and exact ELF bytes. A
   bounded exact-byte asset match and hash can positively establish an
   embedded untransformed asset; absence of a raw match does not establish
   absence after compression, derivation or code generation. Review
   font/graphics licenses, source obligations, attribution and redistribution
   separately, rather than relying on Cargo package metadata.

The owner selected Apache-2.0 for the application; this does not resolve
third-party terms, missing notices, runtime distribution policy, signing or
release qualification.

## Current validation scope

The pure staging tests exercise unchanged default payload/commands,
synthetic split Cargo message parsing, malformed/duplicate/overflow/missing
terminal/incorrect binary handling, exact source and environment redactions,
bounded owned pipe read and inherited stdout cleanup, section-aware ELF
filtering (including private dynamic-path/note canaries), exact hash-bound
separate evidence, no-clobber and second-publication race behavior. A
read-only parser check against the historical optimized GUI ELF confirmed
selected interpreter, four immediate needed libraries, GCC/GLIBC version
requirements and GNU build ID without executing it or building anything.
That historical ELF is not the current approved optimized artifact.
An actual final optimized evidence capture requires sufficient storage and
an approved final revision; no new optimized build was run for this
milestone.
