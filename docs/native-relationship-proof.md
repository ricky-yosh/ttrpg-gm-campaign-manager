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
