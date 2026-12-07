# Native private Location atlas navigation (Linux)

Read-only Location dossiers now separate **Maps of this place** (Open, exact
accepted map attachment) from **Appears on** (Locate, exact accepted map/pin
placement). No map or location record is modified, no player-link authorization
is read or granted, and no presenter stage, visibility or publication action is
issued. These cards are mounted only in read mode after exact accepted owner
resolution, with bounded exact identities, visible historical disabled archived
maps, and explicit unavailable state for unsupported or absent identities.
Missing maps/pins are not fabricated from a label or from player permissions.

The typed workspace Open requests the origin pane; the existing workspace core
reuses an exact already-open destination in its existing pane. The worker
checks the returned layout, pane, tab and destination, reads `map.get` at the
accepted campaign revision and verifies exact attachment/pin/owner identity.
Locate independently verifies the loaded map raw record, centers the GM camera
on the accepted normalized coordinates without changing zoom, and checkpoints
the camera and exact selectedPinId together. The raw position-only verifier
reconstructs complete working tree, semantic visits, recently closed visits,
layout dirty/persisted flags and revision; saved named arrangements and all
unrelated metadata remain unchanged. ACK must equal expected and independent
`workspace.status`. A later map mount restores the exact accepted existing
pin and camera; missing former pin stays unselected. Ordinary map selection
gestures remain their existing local behavior. No tactical tool is activated.
The same exact deferred navigation guard handles elapsed-only checkpoints,
without replaying a sent mutation.

## Checks and independent review

Native nested workspace: formatting, locked default and all-feature tests
(406 passed each, one opt-in ignored), strict default and all-feature Clippy
and locked native build passed. Root workspace gates (parent-run) passed: 299
including 64 CLI, fmt and strict Clippy,
`/tmp/root-location-map-nav-gates-1796645060.log`. Independent source and actual
evidence review approved the final exact raw transition, restored selection,
privacy constraints and screenshots.

## Synthetic actual proof

- Runner: `apps/campaign-native/scripts/verify-location-atlas-navigation-x11.py`
- Evidence: `/tmp/location-atlas-final-1`, exit 0 PASS, private Xvfb/AT-SPI
  with actual GM and held Player windows. No user data.
- Host SHA-256
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`;
  native SHA-256
  `a505d6a9bb14e9c1ef415f415a8f920b1548807953b4751a5982c1a4ef787855`.
- 80 exact successful wire request/ACK pairs, wire SHA-256
  `547f3a02d4e09d6d13ccda9a83572c0ebb48992a0b77500a6299567aeaa7b238`.
  Fourteen workspace actions: one Focus, nine Open, one Back, three
  position-only. Distinct same-name maps and same-label pins, exact accepted
  pin IDs gate-b, gate-a on the second map, then gate-a on the first map
  centered at (.73,.64), (.81,.21) and (.2,.3). The unrelated location pin
  does not appear. Archived map attachment and placement remain disabled.
  Actual dirty dossier edit mounts no atlas actions; Cancel restores read
  actions. Open does not issue a position write; reopening after Locate
  restores selected pin and camera. Each raw position transition independently
  reconstructed by the verifier, including semantic visit history and saved
  arrangement; independent fresh CLI status matches live persisted workspace
  except its deliberately reset workspace revision stream (fresh revision 1).
- No record mutation, map edit, campaign save or player authorization occurred.
  Fresh campaign inspect raw equals accepted baseline. Paused typed Live and
  Next identical and held before/after PNG byte-identical SHA-256
  `9c693bb0086a5bc5d360292284aec85f3ee0085682b5d028006c89c89a260370`.

Actual screenshots:

- [Private exact atlas cards](../apps/campaign-native/evidence/location-atlas-cards.png)
- [Dirty location dossier without map navigation](../apps/campaign-native/evidence/location-atlas-dirty.png)
- [Map Open without changing its position](../apps/campaign-native/evidence/location-maps-of-open.png)
- [Locate exact gate-b with selection](../apps/campaign-native/evidence/location-pin-gate-b.png)
- [Locate exact pin on second same-name map](../apps/campaign-native/evidence/location-pin-containing.png)
- [Locate gate-a on first map](../apps/campaign-native/evidence/location-pin-gate-a.png)
- [Reopened map exact saved position and selected pin](../apps/campaign-native/evidence/location-pin-restored.png)

The cards use private names and exact map/pin IDs, not thumbnail previews.
Bounded previews, attach/import and place-location authoring directly from the
dossier and full additional-link paging remain separate parity items. No
physical display, other OS, release, tactical behavior or public projection
change is claimed.
