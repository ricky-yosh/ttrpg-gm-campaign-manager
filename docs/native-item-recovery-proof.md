# Explicit Item typed draft rehydration

This extends the verified detached [NPC](native-npc-text-recovery-proof.md)
and [Location/Faction](native-dossier-recovery-proof.md) recovery paths.
Saved A, accepted unsaved B and unapplied private local C remain separate;
no host authoring mutation, public reveal, Apply, Save or inventory award
is implied by recovery. The restored fork has a fresh campaign identity,
stable record identities and stopped/blank Presenter.

## Closed local Item payload

A sole exact mounted Item editor with a dirty local authoring draft may
capture its raw metadata and existing custom-field input buffers in a
versioned, canonical complete private recovery-field array. Metadata covers
name, private description and GM notes, with exact accepted baselines.
Existing property changes are bound to the exact definition ID, label, full
canonical definition digest (including ordered choices), typed accepted
value presence and definition ordering. Absent and explicit accepted null
are distinct baselines. The local set/unset flag is independent from the raw
typed text, numeric literal, boolean or choice ID; empty string, false and
zero are set values. Raw invalid intermediate inputs such as an incomplete
number are retained for ordinary Apply validation. A retained dormant buffer
for an unset value is restored as well when another semantic dirty edit
qualified this owner snapshot; re-enabling the value does not lose that
input. Dormant-only state that the normal editor treats as semantically clean
does not independently trigger automatic recovery.

Incomplete/mixed/over-budget payloads, unfinished or staged new definitions,
artwork, composing text, detached/stale owners and other editor drafts remain
explicit manual review. That manual review also retains the exact unset flag
and dormant raw input (with separately retained composition where present)
when another semantic owner edit triggered the snapshot. This is not
whole-editor or staged-schema recovery.
The envelope replaces the redundant full-record candidate for this precise
scope; no unrelated private artwork or public-card content is duplicated.
The 512-field/4 MiB and 112 MiB aggregate limits remain.

Only after explicit detached recovery is **Restore item draft** offered. The
current exact accepted focused Item and field catalog, fresh revision/mount,
complete envelope and review-field digest, clean editor and stopped/blank
Presenter must all qualify. The action enters the ordinary new Item Edit
epoch, prevalidates all buffers again, and then restores local inputs only.
Any mismatch preserves the retained review array. No draft or RPC request is
replayed; ordinary explicit Apply and Save are still required.

## Repeatable actual input

```sh
/usr/bin/python3 apps/campaign-native/scripts/verify-local-draft-recovery-x11.py \
  /path/to/pinned/campaign-native /tmp/item-recovery-proof --item-rehydrate
```

The no-proxy verifier uses only synthetic packages. It seeds saved Item
metadata and existing text/number/checkbox/choice definitions, including
missing and null values, and a separately authored approved public card.
Actual local X11 input first Applies a private B description edit without
Save. Then a private C name/notes and typed values remain unapplied. After an
abrupt exit and explicit recovery, the exact raw incomplete number and
dormant hidden unset inputs must be restored. Re-enable dormant inputs to
verify their exact retained text, unset them again, correct the number to
zero and make another local private edit. The new C checkpoint must still
contain exact B Item records and authoring field catalog. Only then does
the verifier Apply and Save explicitly, verifying exact fresh detached data,
unchanged separately approved public card, stopped/null Live, and the
original source unchanged.

The integrated synthetic candidate passed this actual X11 journey, including
exact local recovery of the incomplete number and dormant inputs, independent
fresh detached readback and an unchanged original package. The original automatic
checkpoint was verified byte-identical through explicit restore; subsequent
local edits legitimately evicted it under the bounded five-file private store.
The verifier independently confirmed five newer verified snapshots, including
the detached campaign, with exact agreement between the API list and files.
Report SHA-256: `db58fc3c656aa2d55d7484f13b6c81ac3a33c06ce37ef5fd2a13a91fc2f04939`.
This is synthetic, not owner backup or physical output qualification.
