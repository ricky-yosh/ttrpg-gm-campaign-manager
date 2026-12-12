# Bounded private NPC descriptive traits

The existing tagged dnd-5.5e version 1 NPC statblock now supports the exact
legacy descriptive data shape data.features.traits: an ordered array of
name/description strings. This is stored entered descriptive prose, not
derived rules, calculations, encounter automation or a new custom ruleset.
Names are single-line (all four Rune hard-line separators rejected);
descriptions are literal multiline text. Each local row has a monotonic
nonpersisted identity, with exact owner, revision, generation and mount
admission. Duplicate names never resolve by display name.

The editor supports at most 32 rows, 1 KiB UTF-8 name, 16 KiB description,
the existing combined 256 KiB changed-field and whole-section budgets.
An absent container stays absent on edit-free/add-remove no-op; existing
empty stays empty. Malformed, oversized, multiline-name or unknown-tag
containers/rows remain lossless and read-only. A row with supported
descriptive fields plus unknown members may edit only those exact fields
and cannot be removed; other unsupported rows/feature groups remain raw.
No schema or public projection change. All row edits are part of the same
ordinary explicit NPC owner draft; one Apply, separate Save, Cancel retains
the accepted record. Composition and stale callbacks cannot mutate a newer
row or owner.

Generic private recovery review now includes exact changed trait fields,
removal descriptions, and detached private reference input/composition.
The GM-only retained conflict panel shows copyable exact values and
separate composition under unique keys. This is informational recovery
review, not automatic trait-editor rehydration or replay. No private data
is added to Player projection.

## Verification

Independent source and final actual evidence review approved the exact
legacy shape, stale/composition/budget and retained-review guards,
focused/full test receipts, pinned pair, and bounded GUI acceptance.

- Native all-feature locked suite **604 passed, zero failed, two intentional
  opt-in ignores**; eight focused model/Rune/State tests, format, strict
  all-target all-feature Clippy, and locked default-off build passed.
  Initial Clippy failed only a collapsible nested if in the opaque feature
  summary; the mechanical let-chain correction was followed by the full
  rerun, all passing. Original logs and status retained at
  /tmp/native-parity-npc-traits/attempt1-clippy. Final receipts:
  /tmp/native-parity-npc-traits.
- Root/headless all-feature locked suite **327 passed** including 70 actual
  public CLI journeys; format and strict Clippy passed.
  Receipts /tmp/native-parity-npc-traits-root-check.
- Exact native SHA-256
  a451665ba959ab8dd80f0e44c4d9f2810f1e5710f47e064b8c9b0a6debbbacf0,
  exact sibling host
  977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf.
  Both pinned files and their hashes remain unchanged. Synthetic exact
  legacy seed preflight passed on the sibling host.

Actual private X11 journey uses two same-name traits with distinct local
row identities, one row with unknown future member, a removable clean
row, malformed object/null and multiline historical row. It also has
opaque other feature groups/data, exact unrelated private notes and a
second NPC, and an independent explicitly public character description
held on the paused Player. The first ordinary draft edits an existing
description, removes the supported duplicate row and adds a transient
trait, then explicit Cancel restores the accepted exact list without
owner mutation. The second draft edits the intended first row's multiline
description, explicitly removes the exact clean duplicate, adds a new
distinct named multiline trait, and retains every unsupported/unknown
entry and other value. Fourteen exact UI trait witnesses and 31 recorded
dispatches prove the two separate drafts and final fresh read mode.
No additional owner mutation or Save occurred during the canceled/local
operations.

The fresh full actual journey passed, 56 ordered matching successful RPC
pairs, one exact whole-NPC Update id38 (rev1→2), explicit Save id44
(rev2→3), final Stop id53, exact fresh matching heartbeat/action admission
for both writes. Entire raw campaign after Stop/fresh reopen equals the
baseline with only the intended changed trait array and expected updatedAt;
other owner, private and public reference fields, notes, artwork and
workspace remain exact. The actual five held Player PNGs are byte-identical
9f98b74279343381c7bc236fac782ee56e1db7d2980de45c0b13252494f5b2d1;
the separately retained public accessibility trees and paused public
projection contain no private trait canary. Fresh direct-sibling GUI
reopen shows exactly the accepted rows; independent stopped/null-live raw
readbacks are byte-identical (saved public checkpoint retained).

| Artifact | SHA-256 |
|---|---|
| Actual verifier | c0463d93f2c5c0be73c383e6780908dd43c2871988f5d814745cd6f07c6ad52c |
| Report | 44838f81f9f3a26c7b9392b4d808f89c0b3c87ecd33dbc9d0cb801fe5c144bc7 |
| Wire | d924d5ed00f3daaca4e9365395adf87b96e355bd849978f1a234a0096985d6c4 |
| Apply admission | a9fd4b2e894a622eb545b3b94e0085928667116f6f94a33885444e80d0d7c9ba |
| Save admission | fed2a44abb9563af62b3031fa9ab264dca699cf88606485707e8d492516db753 |
| Exact stop/reopen raw | eee719305fff40b2486274cb561353b6c7840229d33a09a2ed3f4c396027c983 |

Evidence /tmp/native-parity-npc-traits/evidence. Initial actual synthetic
launch uses a tracing pass-through relay to the exact sibling; fresh
reopen is direct. Both debug logs are empty in this journey, not a global
warning-free claim. Generic retained recovery tested in State/Rune,
not full cold crash/recovery of trait editing. No other feature groups,
arbitrary field sets, rule automation, physical projector, representative
owner package, or release readiness qualification implied. Preserve
legacy and original data.

The clean exact `a15afc3` frozen registered selection independently passed all
three cases on the same pair: NPC reference (170.74s), private Traits (69.54s),
and prior literal metadata (103.36s), aggregate exit0. The full immutable
wrapper report SHA-256
`7b235b33b813597c79bd25afbb954d1d280f4a1f814504a84d022fd23b45d739`
is at `/tmp/native-parity-npc-traits-registered/evidence/report.json`.
It is a selected actual regression pass, not the whole-current registry.
