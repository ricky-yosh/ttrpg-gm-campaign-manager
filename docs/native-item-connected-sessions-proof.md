# Native Item-side Connected sessions

The accepted focused read-only Item page can now explicitly load **Connected
sessions · GM only**, extending the existing NPC/Location/Faction/Thread
browser to the existing typed `session.backlinks {kind:"item", targetId}`
query. It is not an Inventory award, a new relationship owner, or player
publication. Generic rows retain exact session identity and label, ordered
bounded results (same existing 512-session / 1,024-fact / 2 MiB limits and
16-row UI page), and archived historical rows disabled for navigation.
An active row independently reads the exact current Session, checks unique
kind+targetId+label provenance and accepted revision, and only then opens
the whole exact Session workspace destination. No reciprocal relationship,
automatic query, place/visit/origin inference, or authoring Save occurs.

The focused Item has its own editor viewport and is deliberately excluded
from the ordinary directory scroll mount list. The original implementation
attempt showed the successful exact read receipt but no rows: ordinary
scroll render retention dropped the Item pane epoch each frame, invalidating
the accepted browser cache. The final implementation uses the exact
accepted Item editor incarnation only for Item, preserving the existing
host/path/campaign/revision/mode/layout/pane/tab/owner/draft/browser scopes.
It is stable across ordinary render cycles and revokes across editor
mode, callback revocation, and exact owner remount. Both clean and dirty Item
Edit hide the browser; Cancel or a later explicit navigation requires a
fresh exact load. No changes to the directory scroll architecture or other
record-kind bindings.

## Actual synthetic Linux X11 acceptance

`apps/campaign-native/scripts/verify-item-connected-sessions-x11.py`
passed on the combined development candidate (including independently
tested Rich Cut changes; not a separate isolated Item-only build):
`/tmp/native-item-connected-isolated-1796683725/report.json`, SHA-256
`f0daba11ca5dd9867f08eee9634623d6e4658bcddcf3cff547e6d5cbb437ac36`.
Exact immutable binary pair:

- Native: `b05a60efc474fa0fbc9f699f0995564b0f1a2c09a1ad646cc02356068c74a5b1`.
- General v30 host:
  `a14ca5654306eec0e6680e659ca8dcd4dd4e7d1c4be81f897d22d456104f428b`.

The verifier uses private X11/display/DBus/HOME/XDG runtime and state, an
owned synthetic host relay, a disposable campaign only, and actual Rune
rendering, input, and accessibility.

1. Two same-name catalog Items and three same-title Sessions have distinct
   exact IDs and private labels. Load on the first Item returns only its
   two linked sessions, including one archived historical row with Open
   disabled. Neither the other same-name item's label nor the NPC link
   label is displayed. There is no automatic backlink query.
2. Explicit Item Edit hides the browser already in clean mode; actual
   keyboard input creates a private dirty draft without a query or
   workspace action. Explicit Cancel returns to the unchanged accepted
   Item. Fresh Load returns the exact two rows again.
3. Click the active row; independently verified raw `session.get` immediately
   precedes exactly one workspace Open for the exact target Session.
   Back restores Item; no stale result rows remain. Selecting the second
   same-name Item and explicitly Loading resolves only its own session.
4. Exactly three successful explicit backlink reads, four exact workspace
   actions (focus, Open, Back, other Item focus), and 59 successful
   acknowledgements overall, including one normal private isolated
   automatic recovery checkpoint for the local dirty draft; no item or
   session mutation, campaign Save, inventory award, or unexpected public
   publication. Fresh independent CLI campaign/history/workspace and
   stopped/null retained Presenter checkpoint match exact expectations.
5. Separate NPC player window remains paused during all the Item
   browsing/edit/cancel and Session navigation. Held PNGs byte-identical
   (pixel AE zero; SHA-256
   `b2263e82dc8e3008a3fd9a288150a23936b33ca35c4161b17943ca389837c78e`).
   Player accessibility contains none of the private labels, note/draft
   canaries, exact record IDs, campaign ID or package path.

Local retained artifact hashes (all synthetic; no raw campaign package or
private screenshots committed):

| Artifact in `/tmp/native-item-connected-isolated-1796683725` | SHA-256 |
| --- | --- |
| `item-connected.png` | `86c516391ec05dbfb19255cc7f5818cab538eb17668a6b1b80caca73f3744813` |
| `item-edit-guard.png` | `5a71b0fbbf492830fba455284c3d347d27d429f9dfdd98816c9c1f829809655b` |
| `exact-session-open.png` | `5ef9b0cf9c32f99a6d6a008e1e22805c19bd1a0fb8c656ac4d9414236c6ff251` |
| `same-name-other-item.png` | `479903ed081db67b9d32d81d0c3067df6c53bedf10ffeb47183fde850afcfd8a` |
| `wire.jsonl` | `de5bc4d25b5d2011d3711249455c1f881960163ad923db3c17b9339998243e40` |
| `readback.json` | `33491d2b929cb3b1d003615c7274aecd7313c40e7ff331c75295e27024bb2a1e` |

## Retained earlier failures

- Initial implementation and independent diagnostic runs
  `/tmp/native-item-connected-1796682912` and
  `/tmp/native-item-connected-diagnostic-1796683018` used the original
  native SHA `5f91ab8f85f539b698854975dc9b1fdeac2e7eafd6d95886a749c0d2590359a8`.
  Both successful exact backlink acknowledgements did not mount rows.
  Diagnostic screenshot `item-load-receipt.png` SHA
  `f2ff1a8385fd91b6f59f4040f7412bb50ae06d804f27758ef33a4c74dbba4e85`
  records the product scope bug, since fixed rather than bypassed.
- Corrected source on the new pair mounted actual active/archived rows
  and dirty edit guard in
  `/tmp/native-item-connected-fixed-1796683544` and
  `/tmp/native-item-connected-final-1796683645`; both stopped before
  Cancel because the legacy copied harness used an inappropriate settling
  observation and a passive recovery receipt was rejected without an
  isolated writable state root. The final independent run supplies a
  private HOME and XDG_STATE_HOME, waits for the actual local Cancel
  control and retains the all-success wire assertion. It is not a replay
  of an acknowledged authoring mutation.

## Source and verification

- `connected_sessions::tests::item_exact_kind_and_session_identity_remain_private_and_historical`
  tests exact whitespace twin Session IDs, archive state, duplicate and
  cross-kind links, label bytes, wrong target/kind/revision and rejection
  of non-Item optional place/origin receipts.
- `state::tests::item_connected_scope_survives_render_but_revokes_on_edit_and_reselect`
  tests actual Model/State accepted Item scope and cache stable through
  three ordinary render cycles; Edit/Cancel revokes, another same-name Item
  and exact reselect rotate the mount incarnation.
- Independent source review (including corrected incarnation scope) and
  actual artifact/wire/readback review approved. Both nested configurations:
  **453 passed, one opt-in ignored**; nested
  formatting, strict all-feature Clippy and locked default build passed
  as part of the exact coordinated candidate. No new headless source,
  schema, protocol, storage or public model change. Scope limited to
  Item-side private Connected sessions, not a full combined release
  or physical monitor qualification.
