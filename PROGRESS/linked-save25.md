# Can the GM save linked drafts together?

[Progress](README.md) · [Q05](../docs/architecture/matrix.md#q05) · [J1-G.2](../docs/architecture/journeys.md#j1-mac-editing)

**One Save, six changed rows.** The [mounted window](../tests/gm/linked_save.blood)
left Before sunrise dirty when the owner saved a private note, its new
Brass compass, a membership and three derived rows. The first attempt
omitted the compass. The GM saw the item and note IDs, could follow
the link to the unsaved compass and return without retyping. The
[driver](../tests/native/linked_save.blood) checked the unchanged
owner state and all four drafts before the successful Save.

## Linux result

Debian 13 x86-64, Blood 0.0.25, mounted offscreen Rune at 1180 × 760.
Use [matched CLI and owner](joined25.md#build-identity) and the
adapter from `03278e90`. Run
`scripts/test.sh --trial gm-offscreen --case linked-save` on a
disposable synthetic campaign. See `dec28/studio/linked-save25-` logs
and `gm-flow25/build/evidence/native/`.

- `first4` passed, `run-Vao7fdUt`. `proof4` checked 283 source files,
  the driver, six binaries, release manifest and 214 events including
  76 interactions and 20 PNG hashes. The trusted data link verified
  one revision 2 receipt. Both ordinary receipt reads were denied.
- The ordinary CLI renamed Mara at revision 3. The GM followed all
  five original session links and returned to the draft. A fresh
  release owner reopened the same records with empty reversal stacks.
  Only Mara appeared on Bridge Watch’s roster. Ash remained an enemy.
- `return2` repeated the Save with record review and all nine
  [motion cases](motion25.md). The bound receipt reader is shared.
  All 11 passed (`run-r4Yu7qu6`). `proof5` checked 286 sources and
  121 image hashes across those cases.
- `driver4` passed 10/10. The [visible Mac route](../tests/native/README.md#visible-private-editing)
  refused Linux as expected. Verify the same sequence with
  `scripts/test.sh --trial gm-visible --case linked-save` on an awake
  Mac. No native appearance or projector result follows.
