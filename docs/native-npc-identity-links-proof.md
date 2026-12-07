# Native NPC identity and accepted linked-record cards

The focused NPC read/Edit page now includes the existing NPC name in the
same explicit local draft as public description, private notes and GM
reference/artwork. There is no independent alias, epithet or schema change:
the name is already the saved player card's name, and its Edit field labels
that boundary. The native input accepts a nonempty single-line name up to
4,096 UTF-8 bytes; existing over-limit or unsupported stored names remain
unchanged/read-only. The ordinary core trims a changed name. The exact raw
input and accepted owner scope must still match on acknowledgment, including
late input and IME; a mismatched response retains the draft for explicit
review or discard, never automatic retry. Cancel restores the accepted name
and whole page. Apply submits one ordinary `npc.update` for the exact
changed whole owner and separate Save persists it. Unchanged name is omitted
from the existing update wire so ordinary legacy-compatible edits retain
their prior contract.

The statblock column now displays private accepted Relationships, Locations
and Factions cards. Each bounded page uses exact kind and target ID with the
current accepted record name and original authored label; equal display
names never resolve an identity. Archived targets show a disabled historical
row and unavailable targets show an explicit unavailable row with their
retained label/ID. Missing rows are never silently discarded or inferred.
An active row uses typed same-pane `workspace.apply` Open only after the
exact owner, host/package/revision, mode and visible pane/row scope are
revalidated; the worker rechecks accepted owner and target identity and
ordinary workspace draft admission. Dirty drafts cannot navigate. The cards
do not publish links, grant party knowledge, infer reciprocity or write a
relationship; the existing relationship and canonical faction-affiliation
editors remain separately explicit transactions. The Location/Faction
directory hierarchy, inline editable links, alternate public aliases and
other broader dossier behavior are separate work.

## Reproduce

Build the locked native executable and compatible host, then run with Xvfb,
xdotool, an X11 window manager, D-Bus/AT-SPI and ImageMagick available:

```sh
CAMPAIGN_HOST=/absolute/path/to/campaign \
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
/usr/bin/python3 apps/campaign-native/scripts/verify-npc-identity-links-x11.py \
  /tmp/new-npc-identity-proof
```

The verifier creates only disposable synthetic records and opens a private
X11 display and session bus. It starts from a source NPC with same-name
linked/unlinked NPC, Location and Faction pairs, an archived NPC link, and a
historical missing Location link. The archived/missing rows cannot navigate.
It opens the exact linked NPC, stages the saved card and holds the real
separate player window paused. Actual name/public description/private note
input exercises blank validation, mixed Cancel, dirty navigation refusal,
one mixed Apply, campaign Undo/Redo, explicit Save, saved Next and Resume;
the paused player pixels remain identical before Apply through Save. The
old/new name and public description are checked in the actual player tree,
with private note/reference/link canaries absent. Returning to the source
resolves the renamed linked target by immutable ID; exact Location and
Faction rows navigate with Back to the source, and the final linked NPC
reopens after persistence. The verifier audits raw whole owner/campaign
receipts and an independent fresh CLI package readback, unchanged other
records and historical links, exact workspace actions, stopped/null Live
and the public allowlist. No new relationship, asset, lifecycle or knowledge
mutation occurs during the native proof.

## Verified Linux evidence

The final standalone actual verifier exited 0 in
`/tmp/native-npc-identity-final` on the exact executable pair:

- Native SHA-256:
  `6656e19e6d37d36ab6beadcfba86135d013ce659f0138da2f1afbfa051774dc4`
- General v27 host SHA-256:
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`
- Report SHA-256:
  `955042e6a2b7b56bc73c41389732238fd1fba16d29c694bf60263cbb86fafcdb`

Root formatting, locked all-feature workspace tests (299, including 64
actual public CLI journeys) and strict all-target/all-feature Clippy passed.
Native format, locked default/all-feature tests (397 passed each, one
pre-existing opt-in test ignored), both strict Clippy configurations, and
locked default build passed. The earlier narrow unscrolled Runtime fixture
was made tall enough for the new name/card rows without weakening its
existing exact late-description/note assertions; the test also checks late
name input retained after a valid earlier owner acknowledgment.

Independent source and final actual evidence review approved. All 85 host
acknowledgements succeeded. The exact workspace trace contains
four typed Open actions to the intended NPC/Location/Faction/NPC with the
source pane ID, and three Back actions, with zero incidental position
changes. One mixed `npc.update` was independently bracketed by whole
campaign inspect and exact owner readback, followed by one Undo, one Redo
(with independently exact original and updated owner reads), and one
campaign Save. No unrelated campaign record changed. Actual held-before,
held-after-Apply, and held-after-Save screenshots are pixel-identical;
held-before and held-after-Save SHA-256:
`375010462123936a0e4726be47b7ee55f776e11d7707cca558b142de3357f417`.
Resume deliberately shows the changed saved card without private data.

Actual synthetic screenshots:

- [Accepted inline cards with duplicate-name choices, archived and unavailable rows](../apps/campaign-native/evidence/npc-identity-source-links.png)
- [Canceled mixed name/description/note draft](../apps/campaign-native/evidence/npc-identity-cancel-draft.png)
- [Mixed local name, public text and private note draft](../apps/campaign-native/evidence/npc-identity-mixed-draft.png)
- [Held player before editing](../apps/campaign-native/evidence/npc-identity-held-before.png)
- [Held player after Save, unchanged](../apps/campaign-native/evidence/npc-identity-held-after-save.png)
- [Resumed saved renamed card](../apps/campaign-native/evidence/npc-identity-resumed-renamed.png)
- [Original source's exact link resolves the new name](../apps/campaign-native/evidence/npc-identity-source-renamed-link.png)
- [Fresh native package reopening](../apps/campaign-native/evidence/npc-identity-fresh-reopened.png)
