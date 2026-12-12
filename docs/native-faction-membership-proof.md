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

## Exact 22671de development-replay fresh Player retest

The original frozen 133-case run passed its full actual canonical
affiliation/structure authoring and raw check before failing when the
fresh Player replay attempted a clipped NPC roster row. The selected
Player capture size does not resize its separate default 1200×760 GM
viewport. The isolated corrected verifier explicitly resizes only that
GM viewport to the established 1600×1800 size before the original
single roster selection; all further assertions remain unchanged.

The complete exact nonshipping replay retest passed independently:
163 ordered matched method pairs (one expected dropped response),
three exact canonical affiliation and two structure mutations, one
explicit Save, exact directed/private roles and historical links,
computed active/all membership pages, no reciprocal edit, byte-identical
held Player raster, fresh public Guild card and all three adverse
response flows without automatic retry or implicit Save. Independent
fresh raw and stopped/null Player readback passed. The existing proxy
records ordered methods but not all request IDs or the selected
fresh workspace parameters; proof of fresh owner is the single keyed
selection and accepted method, not a separate recorded NPC ID.

- Host `586b3fa090f6dd42223746cca044489c352e64c72564b99a73259d3a4b2b5e24`; nonshipping replay native `74ada87303c6597b97d32080ce6ad53d59708f1c8c0bb65b9bcfd19b8bd45929`.
- Corrected verifier `1ed48918e0e862533eaf6959dfa9c708eeee8077a67991f23806ac74407f4538`; evidence `/tmp/native-parity-faction-membership-final-retest/evidence`; successful output hash `c1a48acfdd8309920f57e0732aee3e05ed8e842d333bf3f3534b411993921117`.
- Full wire `c4044f8194b0745f34185656679fe680d77a3e943e82fe28274bedd94a32ca74`; fresh wire `a69bdd09aa03d5b0c5773e433145a261aa054d27cac6222139492cc86b942d20`.
- Held raster `56e8b90f06a0ef2f7349cf099166a24105d780739f4c969570d733f313858d74`; fresh Player `128b65dad31795b503819cfd219ebb70214ab8d8fff8e0a24e37503d075cdea1`.

The main debug trace separately reports a canonical-faction root
unkeyed-sibling identity warning; this verifier-only viewport
correction does not fix or reclassify it. Original frozen failure
retained. The result is synthetic actual X11 plus nonshipping replay,
not whole aggregate or physical display qualification.
