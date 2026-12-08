# Native canonical factions and directed structure

The Rune NPC dossier and faction dossier expose a separate **Faction
affiliations / structure…** mode. It is GM-only and uses the same Rust
host-owned canonical affiliation record from either page. Selecting a
faction/NPC or editing a role is only a local form change; it does not create
reciprocal relationships, save, or stage player output.

## Workflow

- From the NPC dossier, choose an active faction or an existing historical
  affiliation. The original label is preserved exactly; a legacy label
  `Member` (case/outer-whitespace-insensitive) is effective membership, but
  the UI distinguishes legacy links from explicitly authored classifications.
  Choose Member, Non-member or Unclassified explicitly, optionally author
  the exact member role, then **Apply canonical affiliation**. Friendly/enemy
  labels cannot be classified as membership. Existing archived/missing links
  remain visible and can be removed explicitly, never silently discarded.
- From the faction dossier, **Active members / Archived / All** queries the
  computed bounded member page from the host. It is not a second persisted
  roster. Exact continuations, IDs, names, role and archive flags are
  verified against the current accepted catalog. An active member row or
  any active NPC choice loads the exact NPC record read-only; edits use the
  same `faction.affiliation.set` mutation as the NPC page. Archived NPC rows
  are read-only.
- Faction structure is independently directed. Select an active other
  faction, explicitly choose/clear parent, set directed ally or rival with
  an exact label, remove a selected retained link, or explicitly clear the
  structure. Self/descendant/cycle and archived new targets are rejected.
  Existing historical links are preserved unless explicitly removed.
  No reciprocal or inferred membership is created.
- Ordinary Save/navigation cannot implicitly apply the dedicated form.
  Apply or cancel it first. Local IME input survives elapsed-only Presenter
  heartbeat; uncommitted composition cannot submit. A late input or
  uncertain result is retained for explicit copy/discard and reconciliation.

The catalog includes all accepted exact retained faction/NPC identities
(including archived) and binds host generation, campaign, package and
revision. A future unsupported optional canonical structure disables only
this dedicated panel, not the ordinary GM dossier. Active choices are
paginated; duplicate names are disambiguated with bounded quoted IDs.

The serial worker submits immutable guarded requests, verifies exact
whole-record acknowledgements and immediately adopts accepted revision/dirty
state. Independent same-revision changed-record readback (including the NPC
when initiated from a faction page), unchanged focused-owner readback and
campaign registry validation must agree before clearing local draft.
Unsupported or dropped mutation acknowledgements require explicit
reconciliation; mutations are never replayed. Canonical relationships, roles
and structure never enter the player projection. Save is separate and
Presenter retains its existing held Live/Next flow.

## Reproduce

```sh
cargo build --locked -p campaign-cli
cargo build --locked --manifest-path apps/campaign-native/Cargo.toml --features development-fixture
python3 apps/campaign-native/scripts/verify-faction-membership.py
```

The verifier generates a temporary synthetic package with legacy Member and
Friendly NPC affiliations, an archived NPC, and retained archived factions.
Actual Rune GM input authors a role from the NPC page, explicitly removes
one historical affiliation while retaining another, rejects ordinary Save
and navigation with a dirty canonical form, and uses a faction-page computed
roster and active NPC choice to author a separate explicit role. A directed
parent and ally are authored from the faction page. Host wire logs verify
three exact canonical affiliation operations, two directed-structure
operations, and one explicitly requested Save. Independent CLI reopen checks
exact record IDs, labels and roles, all/active membership, unchanged
reciprocal target and a stopped public checkpoint. A fresh actual independent
player window shows only the saved faction title/description, with private
role, retained-link, treaty and notes canaries absent.

Synthetic worker-proxy runs cover unsupported accepted mutation
acknowledgement, dropped acknowledgement and altered same-revision changed
NPC readback. No operation retries or implicitly saves; independently reopened
saved packages retain their original legacy links.

Scope: this implements the canonical v23 affiliation and directed
relationship contract, not the old frontend's independent organization chart,
automatic subgroup generation, automatic reciprocal relationships or
public disclosure of private affiliation data.

Real Rune evidence: [computed member page with roles](../apps/campaign-native/evidence/native-faction-members.png),
[directed structure](../apps/campaign-native/evidence/native-faction-structure.png),
and [independent public output](../apps/campaign-native/evidence/native-faction-player.png).

The locked native default and development-fixture suites passed 190 tests
each, including real host canonical mutation, Rune input/heartbeat IME,
late acknowledged mutation retention, and unsupported optional structure
availability regressions. Strict Clippy, locked build, legacy lint and the
full actual native verifier passed. A final fresh GUI reopen verified the
computed All page on the exact final build.
