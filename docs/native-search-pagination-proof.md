# Native Search directory bounded pagination and keyboard results (Linux)

The GM Search directory now places First / Previous / Next controls above
and below its independently scrollable, bounded result page (100 max), with
the exact total and visible range. Previous walks accepted server offsets
rather than subtracting a fixed page length; the typed core can return fewer
rows due to its 1 MiB page budget. One explicit query per action; no automatic
retry, no search per keystroke.

The exact accepted offset chain stores prior page SHA-256 fingerprints and
exact kind/ID fingerprints, bounded to 4,096 prior offsets and 65,536
visited identities. The Next control is disabled with a concise notice at
that budget; First or narrower filters remain available. A continuation
must match the prior total/revision/filter/nextOffset, have no duplicate
identity anywhere in the visited chain, and Previous must match the exact
accepted prior page and lead to the current offset. Failed or malformed
responses retain the last valid page and do not consume the accepted stack.
Fresh query, kind/scope, accepted campaign revision and package/host
replacement invalidate the appropriate previous state; ordinary Back to the
same Search tab retains its still-accepted page.

Callbacks and worker submission/reply adoption are bound to campaign ID,
accepted revision, active package, host/mode generation and exact GM
workspace revision/layout/pane/tab. Stale input is redirected to a bounded
private sink. Search/filter/paging/open actions refuse composing, busy,
dirty or pending-confirmation state. Query IME and text caret operations
remain editor-owned. Up/Down shifts focus between exact accepted result
Open buttons, scrolling that local child list; Enter opens the exact
current row after rechecking owner, generation, query, kind/ID and lifecycle
status. No global key interception. The worker requests the exact origin
pane through typed workspace Open, honors core existing-destination reuse
and checks accepted post-Open focus/layout/tab/record. Archived results
remain read-only; no permission, public card or projection change.
The compact active-only top-bar command palette is unchanged.

## Validation

- Linux native locked build, formatting, nested default/all-feature
  tests (422 passed each, one opt-in ignored), strict default/all-feature
  Clippy; runner tests 4/4; root 299 incl64 CLI, strict Clippy/fmt parent gate
  `/tmp/root-search-pages-gates-1796649484.log`.
- Focused tests exercise actual Rune IME preedit/commit, exact keyboard
  result, variable-length accepted offsets, previous fingerprints, rejection
  retention, nonadjacent duplicate and stale owner/path/workspace/mode guards.
- Private actual synthetic X11 + AT-SPI with two real GM/Player windows:
  `apps/campaign-native/scripts/verify-search-pagination-x11.py`,
  `/tmp/search-pagination-final-1` exit0 PASS.
- Exact native SHA-256
  `12b98cd5da5519d4ef416ebb4df3e1330dfb9db5d1ff6414f9edf1aa091b2cd2`;
  exact host SHA-256
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
  63 exact successful paired wire ACKs; wire SHA-256
  `c4abd6873dde6687a98b0fb278a51ed279d647940754e5b4d594ecb721fa228e`.
- 215 same-name matching synthetic Locations (212 active, 3 archived),
  plus distinct parent paths and a held NPC. Active query returns exact
  contiguous pages 0/100/200 with 100/100/12 unique records; exact Previous
  and First revisit prior page values; top and bottom controls both used.
  All scope returns 100/100/15 and exactly three archived; Archived returns
  three read-only. Metadata-only private-note canary produces empty results.
  Exact 16 search requests with offsets
  `0,100,200,100,0,100,200,0,100,200,0,100,200,0,0,0`,
  each limit100 and kind Location, expected lifecycle scope and revision.
- Actual physical Down moves focus from North to South duplicate-name
  record on page 3; Return opens exact Southern-path ID, not the label.
  Local edited name retained while Search navigation unavailable; Cancel
  restores read mode, Back retains exact last accepted page. Archived open
  has no edit or stage action enabled. Only four typed workspace actions
  (Focus Search, Open exact active, Back, Open exact archived); 16 read-only
  search queries; no campaign mutation or Save/public action.
- Fresh CLI exact raw campaign equals first accepted campaign and persisted
  workspace equals live status except fresh revision stream 1. Held paused
  typed Live and Next identical; before/after player PNG SHA-256
  `9c693bb0086a5bc5d360292284aec85f3ee0085682b5d028006c89c89a260370`
  exactly equal.

Actual screenshots:

- [First page, top and bottom Next](../apps/campaign-native/evidence/search-first.png)
- [Middle page, First/Previous/Next](../apps/campaign-native/evidence/search-middle.png)
- [Last active page, duplicate paths](../apps/campaign-native/evidence/search-last.png)
- [Keyboard focus on exact Southern result](../apps/campaign-native/evidence/search-keyboard-focused.png)
- [Retained dirty draft guard](../apps/campaign-native/evidence/search-dirty-guard.png)
- [All lifecycle final page](../apps/campaign-native/evidence/search-all-final.png)
- [Archived-only read-only results](../apps/campaign-native/evidence/search-archived-results.png)
- [Exact archived read-only destination](../apps/campaign-native/evidence/search-archived-open.png)

Independent source and actual evidence reviews approved final exact owner,
pagination, keyboard, archive, and held privacy behavior.

No full-text note/body search, command-palette pagination or archived
palette expansion, wider shortcut changes, physical display, other OS case,
or release claim is included.

## Selected exact pinned regression batch

Completed clean checkout `06df9d204a0fae696142663a27e3cc06e33d4a19`, exact
immutable native/host SHA pair above, all 75 recorded verifier hashes,
existing software Vulkan ICD. Runner exit 0 **6/6 PASS**:

- command-palette 146.52s
- records 121.94s
- search 45.05s
- search-pagination 48.59s
- deferred-gm-navigation 93.62s
- hierarchy-navigation 64.23s

Report `/tmp/search-pagination-selected/report.json`, SHA-256
`d7270f1fcf63642c99785585446b16bcbc0c9733aa1944f27688d2077bde1e14`.
Independent review approved exact selected script hashes and report provenance.
No verifier modifications or automatic retries during the runner. This
selected batch is not an entire release-suite claim.
