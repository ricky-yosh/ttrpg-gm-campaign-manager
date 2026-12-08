# Explicit Location and Faction dossier draft rehydration

The [NPC text recovery path](native-npc-text-recovery-proof.md) establishes
the distinction between saved A, accepted unsaved B and unapplied private C.
Location and Faction dossier text now use the same verified detached recovery
boundary, without changing the portable campaign, recovery-file or RPC
schema. No original campaign is opened by restore, no local editor input is
implicitly accepted, and the restored Presenter remains stopped/blank.

## Closed local payload

A sole exact mounted Location or Faction dossier can carry a complete private
typed envelope in the existing v2 draft-field array. It contains the stable
kind and record ID, the canonical ordered unique literal fields with their
accepted baselines and raw local values, and an optional Location parent
change with explicit old/new IDs (including explicit top-level `null`).
Location text covers name, type, tags, public description, GM notes,
atmosphere, background, current situation and secrets. Faction text covers
name, public description and private GM notes. Artwork/relationship panels,
other editor drafts, detached late input and active IME composition are not
qualified. The ordinary review labels/values remain available; parent choices
also have an explicit manual-review field if typed rehydration is disqualified.

The optional parent change is qualified only if both non-null old/new parents
match the unique active accepted hierarchy, with the child baseline matching
the exact loaded record and registry and no self/descendant/cycle or missing
target. Repairs to malformed legacy ancestry remain explicit manual review,
not automatic rebasing.

Only after explicit verified detached restore is **Restore dossier text
draft** offered, scoped to the exact active focused dossier, campaign and
workspace/editor mount, complete private array digest, and clean local state.
Every field is prevalidated against its accepted baseline and ordinary input
bound before any buffer is replaced. The normal Edit transition creates a
fresh draft epoch; all fields are revalidated and installed locally. Any
failure preserves the retained review; no host operation is automatically
replayed. The ordinary Apply validation still handles invalid intermediate
text, such as an empty name, and Apply and Save stay separately explicit.

The envelope stores only the supported edited fields and exact parent
choice, not a duplicate full record or inline media/candidate JSON. Opaque
accepted JSON, artwork, unrelated records, public/private projection and
historical links remain untouched. The existing 4 MiB private-field and
112 MiB aggregate snapshot bounds still apply.

## Repeatable actual input

Use exact sibling binaries and new synthetic evidence directories:

```sh
/usr/bin/python3 apps/campaign-native/scripts/verify-local-draft-recovery-x11.py \
  /path/to/pinned/campaign-native /tmp/location-dossier-recovery \
  --dossier-rehydrate location
/usr/bin/python3 apps/campaign-native/scripts/verify-local-draft-recovery-x11.py \
  /path/to/pinned/campaign-native /tmp/faction-dossier-recovery \
  --dossier-rehydrate faction
```

Both modes independently seed a disposable saved package, use actual local
X11 input to Apply one unsaved B public-description edit and leave later C
name/private note (plus tags and parent for Location) unapplied, abruptly
terminate the owned GUI/host, confirm recovery, rehydrate exact local values,
and make another local edit. The private automatic checkpoint must retain
exact B records and separate C. Explicit Apply and Save then produce a new
detached package, with the original source independently read back unchanged.
Fresh public card fields must exclude GM-only notes and Live must be null.

## Observed exact synthetic acceptance

Both actual no-proxy modes passed sequentially on the combined development
pair in `/tmp/native-parity-second-pair`. Each report binds the same before
and after executable hashes, exact sibling host process identities and
screenshots. No user campaign packages were used.

| Artifact | SHA-256 |
| --- | --- |
| General host | `647603eab6e113dff1515f3a6cbe1c221b37db5b5475df9da17c27b9335e00c9` |
| Native GUI | `33daafd7e1313c14a19ea57271df7a154e5c11ec94dce5cc51407d837fd166d7` |
| Verifier | `3871dfde49a0f0bc670825a73fa33473103ab779b324cbe21d214bda33d8f4e7` |
| Shared X11 helper | `ca12e58800f15d6a01472f107510e41a740cf52d06ca729611ce4fc1abed993e` |
| Location report | `ef08ad90d9e831892aec3759570c29dd9623bcd6d502e9a6fd6508df2d552b28` |
| Faction report | `b411d5ff364c4eca54f59e41e95cd436159e58b6a3faf363893c0f2901fb553d` |

Evidence directories:
`/tmp/native-parity-location-dossier-recovery` and
`/tmp/native-parity-faction-dossier-recovery`. For each case the source
readbacks before and after detached restore/save are byte-identical:
Location SHA-256 `a70fcd6b7b16393f1f16c35fa70eb0e54c4d25cb27e4ba1b3e46c035b78dca5b`;
Faction SHA-256 `dc764fb99aba630cf4cf5eca0d72c3e3b16680c79efab372e3edab87b1948454`.
The reviewed C checkpoints retain the exact accepted B records; their
SHA-256 values are respectively
`10fd5befc5356060e7dc8e71a3c171fd446a8af038cb8d3e8daa4085b1700b88`
and `6d8710767b8d65a39d658e096cb2ce9c13543bafe8b76b2a00c6d85e11f928ff`.
Independent fresh detached readback confirms exact intended changes,
only public name/description/image fields on the public card, stopped/null
Live and no leaked GM note. The actual rehydrated-field and explicit
Apply-before-Save screenshots are bound by each report.

The corresponding full default native suite passed **483 tests** with two
opt-in tests ignored (`/tmp/native-parity-build/second-native-default-full.log`),
including all six new strict-envelope, editor and scoped integration tests,
the existing IME test with the additional capture-denial assertion, and
the earlier NPC recovery regressions. This is virtual-X11 and synthetic
qualification, not physical hardware or whole-editor recovery parity.
