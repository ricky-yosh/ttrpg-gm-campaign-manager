# Native private relationship authoring

The active focused NPC, location, session or story thread has a dedicated
**Private record links…** panel. It edits explicit owner-side directed links,
not inferred relationships or any player-facing selection. The panel uses the
same accepted campaign/revision and exact record identity as the dossier.

| Owner | Editable relationship fields |
|---|---|
| NPC | Relationships to NPCs, associated locations |
| Location | Associated NPCs and factions |
| Story thread | People, locations and factions |
| Session | Ordered mixed typed NPC, location, faction, thread and item links |

NPC canonical faction affiliation is intentionally not included: use the
canonical Membership panel. There is no reciprocal write; a connection belongs
to the record that authors it. New edges require an active exact target and
cannot duplicate an existing identity in the same field. Existing historical
archived and missing edges remain visible, relabelable and removable. Target
identity is kind-qualified and lossless, including whitespace in legacy IDs;
labels preserve whitespace and Unicode.

Editing is a local private draft. Apply sends one revision-checked owner
update; Save separately. Navigation and ordinary Save cannot implicitly
submit a dirty link draft. The worker checks the exact mutation response and
independent raw campaign and owner readbacks, including non-link fields.
Uncertain replies are never retried automatically. Late Rune input is retained
for copy or explicit discard, rather than accepted under a new owner.

## Linux acceptance

The test uses only freshly created synthetic packages, including an on-disk
historical fixture with distinct item IDs `same` and ` same `. It uses the
actual Rune input engine, real host and separate player renderer, then an
independent fresh CLI process to verify the saved exact record arrays.

```sh
cargo build -p campaign-cli --locked
cargo build --manifest-path apps/campaign-native/Cargo.toml --locked
CAMPAIGN_HOST="$PWD/target/debug/campaign" \
  apps/campaign-native/scripts/verify-relationships.py /tmp/native-relationships
```

The test checks the four owner updates are explicit, the single Save is
separate, canonical faction metadata and unmodified targets survive, archived
and permanently deleted target edges survive except the explicitly removed
link, and the paused public NPC frame does not change or expose private labels.
The same script exercises altered update acknowledgment, dropped response and
altered independent readback; none may retry or save the changed working copy.

Screenshots (Linux, actual Rune render, synthetic records):

- [GM session links: archived, unavailable, and exact distinct item IDs](../apps/campaign-native/evidence/native-relationship-session.png)
- [Independent reopened player renderer](../apps/campaign-native/evidence/native-relationship-player.png)
- [Private draft retained after an unsupported acknowledgement](../apps/campaign-native/evidence/native-relationship-uncertain.png)

The parity branch replaces the normal journey's fixed-time authoring with
observed enabled X11 actions, exact field focus/readback, one sent mutation
and its matching acknowledgement before each next action. The independent
fresh player and original uncertain-acknowledgement journeys remain intact.
The integrated synthetic candidate passed all four owner mutations, exact
persisted directed relationships, held public output and adverse receipts
in 264.32 seconds. Evidence SHA-256s: normal RPC ledger
`882cf2d148c5c4f2be1e16170ac87e32462a615065b20383600fb884c1f784f3`,
final GM tree `616cf3c08c7636aee6227d493254cbdbbc155a10aa85a1aacbcc95e6690ef16b`,
independent player ledger
`0e673b3137f1cf2ba36a68d6fcda5ce61de7e2ee6340320d18f95d48b5addaca`.

## Exact 22671de development-replay fresh Player retest

The frozen 133-case relationship journey reached the full actual
four-owner authoring and raw readback but failed in the later fresh
Player replay before selecting its NPC. The selected-window size
argument applies to Player, leaving its separate default GM at
1200×760; the added directory rows clipped NPC-0 below the GM sidebar
viewport. The corrected verifier performs one ordinary scoped
GM resize to 1800×1900 prior to the original single NPC selection,
retaining the full main actual journey and all fresh Player,
record, historical-link and adverse-response assertions.

The complete corrected exact nonshipping replay pair passed, with
independent review of 187 ordered matched method pairs (one expected
dropped acknowledgment in the adverse test), exact four owner writes
and one explicit Save, fresh stopped/null readback, exact held Player
raster equality, fresh public Player labels, and all bad-ack,
drop-ack and bad-readback cases preserving the private local draft with
no mutation retry or implicit Save. Wire format for this existing
verifier records ordered methods, not all response IDs.

- Host `586b3fa090f6dd42223746cca044489c352e64c72564b99a73259d3a4b2b5e24`; nonshipping replay native `74ada87303c6597b97d32080ce6ad53d59708f1c8c0bb65b9bcfd19b8bd45929`.
- Corrected verifier `3c17273e4c74a44d961e6a018dde769286ecd2e178f6e9c610f1bf4c53d58283`; evidence `/tmp/native-parity-relationships-final-retest/evidence`; successful output hash `a073e60c0127ad7efee16dcad8c37517183df2c4ea1d7b686737886adb4550dd`.
- Full wire `19b0f077d5c0f01a9f12eae921f4ec6bc69e0d2e747dd2d00b998178ae02a4c8`; fresh wire `b2602abd75e25bd46c3c0f98b1048f5b4a6416fcc2dbe3e560c1fa9163463d46`.
- Held PNG `2bfc7dadc2967fc03ef4fef672cb5c762f278a1ca6facc40826c846d85f57c53`; fresh Player PNG `6b9c5078e2c6ff397d2782da9db70e6abaa16799bc0e08dbcde051a79f2774b6`.

The actual main debug trace also reports a dynamic relationship
root unkeyed-sibling warning; its separate product identity correction
is not implied by this verifier-only viewport correction. Original
frozen failure retained; not a whole aggregate pass or physical display
qualification.
