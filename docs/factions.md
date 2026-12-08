# Factions

## Approved relationship ownership

NPC faction affiliations are the canonical relationship source. Membership
is one shared value editable from either an NPC or faction page, and a
faction's members are computed from those affiliations rather than stored
independently. Friendly/enemy affiliations are not membership. Faction
hierarchy, ally and rival links are separately authored relationships, not
inferred from NPC labels or membership. These decisions settle ownership;
the following historical prototype is not production persistence evidence.

## Native core and CLI (v23)

The [canonical faction contract](headless-development.md#canonical-faction-affiliation-and-structure)
persists explicit classification and optional roles on the NPC's existing
affiliation vector; old labels remain verbatim, and only an unambiguous old
Member label supplies legacy membership. Typed shared actions support edits
from either page and the faction members query computes a bounded ordered
view. Independently authored parent, ally and rival fields persist on the
source faction, reject parent cycles, retain historical missing targets and
participate in ordinary campaign history. No private relationship data is
projected. Native GUI integration follows separately.

## Native private GM banner (v28)

The optional `gmBanner` is a separate managed image from the existing
player-card-eligible `image`. The focused native faction page offers
Prepare/Apply artwork as part of the single local dossier draft, followed by
Apply to campaign and explicit Save. Removing one slot does not alter the
other. Player projections never read the GM banner. See
[native artwork acceptance](native-private-artwork-v28-proof.md).

## Frontend design prototype

The faction dossier now follows the NPC/location layout, stacking its columns in narrow panels. It adds an optional GM banner, type, headquarters, parent faction, tags, Members & roles, Allies & rivals, and an expandable organization chart. The directory supports name search.

New fields and relationships are deliberately session-only: **Save changes** applies them in memory, **Cancel** restores the prior values, and reloading or switching campaigns resets them. Existing name, public image, description, and GM notes continue to save to the campaign package. No database changes or live player-window publishing are included.

Existing NPC faction links seed the Members list. Prototype edits do not modify those NPC links. Members and subgroup nodes have independent **Part of** or **Reports to** connections; parent choices reject cycles. Removing a node reconnects its children to its parent. Subgroups can be named divisions or links to existing factions. **Try sample structure**, available while editing an empty structure, stages sample connections using existing campaign records.

**Known to players** and individual connection visibility control the local public preview. It excludes GM notes, the GM banner, and hidden connections. Revealed nodes whose parents are hidden appear directly beneath the faction without exposing the private reporting connection. These settings remain experimental until the relationship and player-knowledge models are finalized.

## Saved faction records

Faction records contain a name, optional image, description, and private GM notes. Open **Factions** in the GM sidebar, choose **New faction**, and enter a name. Use **Edit** in its tab to add details; Save changes applies the draft and Cancel restores saved values. Images use the Rust WebP importer, and unfinished imports are ignored when editing is canceled.

## NPC affiliations

The NPC Factions card sits beneath Locations in the statblock column. Link an existing faction and add an optional affiliation label, such as “Member,” “Friendly,” or “Enemy.” Links are directional from NPC to faction and store the faction ID. Each NPC can link to a faction once. Missing targets remain visible as unavailable and can be removed in edit mode.

Link edits share the NPC's Save changes / Cancel flow. Clicking a row opens or focuses the faction's tab in the current workspace. Navigation enters Back/Forward history; it does not save the NPC draft. Shared campaign edit undo remains planned. Factions and affiliation details are not published to the player window in this pass.

## Structure and persistence

- `campaign-data.ts`: Faction records, create/save functions, and NPC affiliation links.
- `faction-panel.tsx` and `factions-directory.tsx`: record editor and sidebar directory, following the Locations pattern.
- `npc-record-links.tsx`: shared link cards with per-kind labels, icons, and navigation commands.
- Workspace commands and session state: faction tabs, saved scroll positions, and history destinations.
- Rust `campaign.rs`: record validation, managed image assets, and faction JSON stored in a dedicated SQLite table within the campaign save transaction.

Database version 3 adds the `faction` table. Versions 1 and 2 remain readable and upgrade on save. Missing faction collections and NPC faction-link lists default to empty. Older builds reject version 3 packages to prevent data loss. The campaign JSON schema version remains 1.

Tests cover faction records/images/links/history after save and reopen, moved packages, upgrading version 2 without losing locations, invalid records, duplicate links, and navigation past unavailable records. Hierarchies, deletion UI, and player presentation are future work.
