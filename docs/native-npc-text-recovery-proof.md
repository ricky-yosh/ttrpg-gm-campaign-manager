# Explicit NPC text draft rehydration

## Scope

Automatic recovery remains separate from explicit campaign Save.
The saved package (**A**), accepted unsaved authoring (**B**) and
unapplied private local editor input (**C**) remain distinct. Restore of an
inspected, digest-bound snapshot creates a fresh detached campaign identity,
preserves stable record identities and the recovered GM workspace, and resets
the Presenter to stopped/blank. The original file is never opened or
overwritten by restore.

The native editor now has one deliberately bounded in-place rehydration path
inside that restored **detached** working copy. A single exact focused NPC
draft containing only raw name and/or player-description text can carry a
versioned, GM-only rehydration envelope in the existing private v2 draft-field
array. This adds no campaign schema, presenter field, host mutation, or RPC
method. The ordinary human-readable C fields remain available for review;
the typed envelope replaces the redundant whole-record candidate JSON for this
scope so unrelated private note/artwork bytes are not duplicated.

After explicit recovery confirmation, **Restore NPC text draft** is offered
only when:

- The complete field array is canonical and agrees exactly with its typed
  envelope, including raw intermediate values.
- The current campaign is the verified unsaved detached recovery fork, with
  the same exact focused active NPC ID and accepted name/description baseline.
- There is no host uncertainty, local conflict, other dirty editor,
  composing text, pending owner transition, or player output.

The action enters the ordinary local NPC Edit mode and restores the text
buffers only. A stale UI gesture, changed owner, incomplete/mixed/unknown
envelope, or oversized input does not consume the retained data; existing
explicit review/copy/discard remains available. Empty intermediate name text
is retained exactly and must pass ordinary validation before Apply. Apply
and Save remain separate explicit actions; no persistent Undo/Redo history is
restored by this path.

The narrow envelope retains descriptions of at most 256 KiB per text value
and the ordinary NPC name input bound, subject to the existing 4 MiB private
field and 112 MiB aggregate recovery budgets. Mixed rich notes, artwork,
specialized editor state and IME preedit remain review-only; this is not
complete serialized editor/hardware power-loss recovery.

## Repeatable acceptance

The actual synthetic, private X11 verifier runs against the exact sibling
host and native executables, without a proxy or development fixture:

```sh
/usr/bin/python3 apps/campaign-native/scripts/verify-local-draft-recovery-x11.py \
  /path/to/pinned/campaign-native /tmp/npc-text-recovery-proof \
  --npc-text-rehydrate
```

It captures an accepted unsaved NPC and its separate local name/description,
abruptly terminates the owned application and host, verifies unchanged
original saved data, restores a fresh detached copy, rehydrates exact local
fields, makes another local edit, and verifies that the automatic checkpoint
still contains unchanged accepted B records and distinct C fields. Only then
does it invoke explicit Apply and Save and verify the detached package with an
independent host, including stopped/null Live and unchanged original data.
Run the same verifier without the option to retain the mixed/private-note
manual review and explicit discard proof.

## Observed exact synthetic acceptance

The actual no-proxy run passed on the combined development pair in
`/tmp/native-parity-first-pair`. Both executable hashes were identical before
and after the test:

| Artifact | SHA-256 |
| --- | --- |
| General host | `87e65686fa363a135aaeb6f7741524761861803be3d93fa06e283d3ea59f5c8d` |
| Native GUI | `8fdb3466f2775c0682c6dfb0a605ac68f57b560d0d126a2d0b46b4a3804be9e9` |
| Verifier | `2ce6e2cdc867e4c2de5e8752ae2891c5e7965ce1303e77703ed23f533d1d76c4` |
| Shared X11 helper | `5b73689861b88d448988df01c19831a4996f73a8abc2308bc21a20e9ff53c259` |
| Actual report | `0dcd67b166f2556ae8425d6c28ac25d4ab7d7c3c3444531d94f59996f1c5b59a` |

Evidence directory: `/tmp/native-parity-npc-text-recovery`. The report records
each exact sibling `campaign serve` launch, process identities, screenshots,
and executable checksums. `first-readback.json`, `unchanged-source.json`
and `source-final.json` have identical SHA-256
`734d7837680ab65501f5ba0732d7e6ef4feea812c21accd41d06acdf0f8f0750`.
`rehydrated-checkpoint.json` SHA-256
`79be70813109b2cd09a90fa2622540675f6973623033d08f3ab96a48612d7dac`
preserves exact B NPC records with the subsequently edited C description
separate. The actual rehydrated field and pre-Save Apply screenshots are
recorded in the report. Fresh detached-package readback confirms the accepted
name/description only after explicit Apply and Save and stopped/null Live
(`detached-public-readback.json` SHA-256
`bc526d08ea77dcb4d3d7a28c10ef1e7d5f934c05a4a92b2bac09db825d6ece4c`).

This is focused synthetic virtual-X11 qualification, not physical hardware
or whole-editor recovery parity.

The initial native unit-test run exercised the envelope and successful
rehydration tests, then exhausted the default test-thread stack in an adverse
test that held many large `State` fixtures simultaneously. The test-only
correction separates independent adverse cases and uses one fixture per
helper call without removing assertions. The focused recheck passed all five
`npc_text` tests (`/tmp/native-parity-build/npc-text-recovery-focused.log`);
the two strict envelope/canonical-array and serialized-budget tests passed
in the original run.

A separate default-mode private-note/manual-review rerun on the same pair
failed early while waiting for exact NPC-name input focus, before entering
the name or reaching recovery. The original failure is retained at
`/tmp/native-parity-npc-text-recovery-fallback/report.json`, SHA-256
`6afcae5134f33832ef531b11ea6d31d9b37c27c7084b4cb8a1e99c43f982da3f`.
It does not qualify that separate current journey or invalidate the completed
text-only rehydration journey; no submitted action was retried.

The later [second combined pair](native-dossier-recovery-proof.md) passed
the default/manual private-note recovery journey independently, including
explicit discard of retained C, a detached B-only save, no NPC text-only
restoration offer for the private-note C, and unchanged original data.
`/tmp/native-parity-manual-recovery-fallback-rechecked/report.json` SHA-256
`128e98a87ff47af81aafb84fc805a24797f9a66518b2aae417726c98aedbde29`.
The original and final source readbacks are byte-identical, SHA-256
`1d0adcd6c4be61fac06fe3f2c8a81d531cc86c9add6b895e643da25a6828af2b`.
This superseding actual receipt is separate from the earlier failed run.
