# Native Sessions and Story Threads grouped directory browsing (Linux)

The GM Sessions and Story Threads directories now browse accepted campaign
summaries privately, without issuing a host search per keystroke, creating
visits, mutating records, or changing Presenter.

- Sessions show **Upcoming** (number ascending, stable for ties) and
  **Previous** (descending), accepted number/title/date and exact identity.
  Search matches the full accepted number/title using case-insensitive
  substring matching, not a truncated display label.
- Threads show **Active**, **Ideas**, **On hold**, and **Resolved** using the
  canonical accepted status; Resolved is collapsed initially, locally
  expandable, and automatically expanded for an active title/written-origin
  query without changing the remembered manual collapse state. Private
  written origin is searched in full and shown only in the GM row.
- Archived entries are excluded from these active directories, preserving
  existing Archive/global Search behavior; no reclassification from labels.
  Exact metadata/identity validation and bounded query (128 chars), registry
  (4,096 rows/8 MiB), and rendered rows (240) fail closed or present a
  continuation notice to use global Search. No new schema or public fields.
- The two local browsers retain independent query/collapse state during the
  campaign and reset with host/package/campaign replacement. Rows retain
  exact IDs, not names or their sorted position. The existing ordinary
  directory scroll checkpoint owns view position; filtering/collapse does
  not submit a workspace operation.
- Callback and worker admission bind host generation, package path,
  campaign/revision, mode, active layout/pane/tab, focus, mount incarnation,
  exact filter/collapse state and workspace revision. Input leases retain the
  same mount across position-only receipts; stale inputs go to a bounded
  sink. Busy/dirty/IME/confirmation guards refuse navigation. Physical Return
  on a focused row follows the exact typed Open path, without intercepting
  text entry. Existing core tab reuse is honored and checked after ACK.
  Create admission uses the same focused source guard. No implicit Save or
  player publication.

## Verification

- Final Linux native locked build, fmt, nested default/all-features tests
  (430 passed each, one opt-in ignored) and strict both Clippy; root parent-run compact 299 incl64 CLI, fmt/strict
  Clippy passed `/tmp/root-story-directory-gates-1796654365.log`.
- Five focused tests cover stable session group sorting/date/search,
  full long-origin search despite bounded label, status grouping/default
  collapse, archived exclusion, memory/registry bounds, exact stale scope/
  worker rejection and actual Rune title IME preedit/commit against retained
  local Resolved toggle.
- Exact direct private X11 actual UI journey
  `apps/campaign-native/scripts/verify-story-directory-x11.py`,
  `/tmp/story-directory-final-1`, exit 0 PASS.
  Host SHA-256
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`;
  native SHA-256
  `da0bf45c1f2a5d25c6d5473c7de1846c3148131415e1a046deba1d17851204ee`.
  56 exact successful paired wire ACKs; wire SHA-256
  `bceb23aff9624cb5ab1f7c3f92416b49c549c8a3cce3bf6a5182bf20b209440a`.
- 44 active synthetic sessions (42 Upcoming, 2 Previous), one archived
  duplicate-number/name omitted; sorted accepted dates and four same-name
  active rows. Number+title query returns exact session 3 and physical Return
  opens its exact ID. Dirty session title local draft blocks navigation and
  remains intact; explicit Cancel then Back returns retained query.
  Clear query and actual direct wheel produce accepted Y539.0; lower
  filler 30 row extent [305,1096,626,24] restored within ±2 px after exact
  Open/Back and after independent Threads browsing.
- Four active thread statuses with an archived same-name resolved record
  excluded. Actual Resolved expand/collapse; distinct private written-origin
  filters find same-title Idea or Resolved exact record, query opens
  Resolved temporarily, clear restores collapse. Physical keyboard Return
  opens exact resolved thread; Back retains its query. Session browser
  filter/position remain independent.
- Ten typed workspace operations: three Focus, three exact origin pane
  Open, three Back, one position-only checkpoint. The completed direct
  run passed full raw fresh campaign/workspace readback (new workspace
  revision stream 1). The strengthened new verifier's retrospective
  `--audit-existing` completed exit0 PASS on the same exact actual UI
  evidence: reconstructed exact raw position-only transition including
  working tree, semantic history/recentlyClosed and unchanged named saved
  arrangement, independent exact status receipt.
- No record edit, Save, knowledge/permission action or new publication
  occurred; paused typed Live and Next identical. Held before/after PNG
  SHA-256 byte-identical
  `9c693bb0086a5bc5d360292284aec85f3ee0085682b5d028006c89c89a260370`.

Actual screenshots:

- [Sessions numbered Upcoming rows](../apps/campaign-native/evidence/story-sessions-grouped.png)
- [Exact number/title search](../apps/campaign-native/evidence/story-session-number-search.png)
- [Retained local dirty session title](../apps/campaign-native/evidence/story-session-dirty.png)
- [Direct wheel and Previous group](../apps/campaign-native/evidence/story-sessions-scrolled.png)
- [Exact lower row restoration](../apps/campaign-native/evidence/story-sessions-restored.png)
- [Thread status groups, Resolved collapsed](../apps/campaign-native/evidence/story-thread-groups.png)
- [Resolved expanded](../apps/campaign-native/evidence/story-thread-expanded.png)
- [Private written origin search](../apps/campaign-native/evidence/story-thread-origin-search.png)
- [Resolved auto-expanded during search](../apps/campaign-native/evidence/story-thread-resolved-search.png)
- [Sessions position restored after Threads](../apps/campaign-native/evidence/story-sessions-after-thread.png)

Independent source and direct actual/retrospective evidence reviews approved.

No new story dossier authoring, full-text note search, dedicated
session-side relationship cards, new public content or puzzle policy,
physical hardware or release claim is included.

## Stable editor identity candidate: separate story replay retest

The first focused replay after the semantic Rune root-key changes at
`0969955` stopped before the dirty NPC navigation Cancel: the fixed 0.5 s
navigation-to-Cancel interval found no prompt, and the worker trace recorded
no navigation disposition or NPC mutation. The cause is not established as a
product regression. The corrected offscreen verifier retains exactly one
navigation and Cancel, allows a longer idle before each, and shifts the
complete later event suffix while preserving its action intervals and all
original assertions. It never repeats a semantic action.

The separate retest passed on the same exact nonshipping debug pair (host
`586b3fa090f6dd42223746cca044489c352e64c72564b99a73259d3a4b2b5e24`, native
`a565fe4c8e34c6ae766ce8ce66db4f33969ac5c8a3a10ddbec8d6a4659e7ba89`).
Independent review checked 14 dirty and 125 complete ordered method/ACK
pairs, no dirty mutation, exactly one NPC/Session/Thread update, one of each
story creation, five explicit saves, original full fresh raw readback
assertions, exact reopened Session and Thread content, and the Player tree
without private canaries. All four rendered tree/raster pairs were captured
and the target identity warnings were absent. The older pass-through trace
records method/ACK order, not JSON-RPC IDs or full payloads; whole-record
readback was checked in-process. This is timing-only offscreen synthetic
proof, not physical X11 or a clean current aggregate.

Evidence `/tmp/native-parity-stable-root-keys-check/story-editors-timing-only/evidence`;
verifier `92843bf774f8075ead5414c55485ee830221ef402dd57f345ede4f86436c82b8`;
dirty wire `53f0f29c8a0a925154accae347a03210fcd91aa7441407b7c0223f0c011286b7`;
full wire `69ea54c13d8a6b77bd3eb08ff119869a73c4d457a4efce4fcdaa1705a3f947f7`;
retained exit log `dbefc2204d1238171e8d460446126587393b7a31d7085c96221cde64b837392a`.
The original focused failure remains recorded separately.
