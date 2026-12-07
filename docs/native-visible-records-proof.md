# Native visible GM record comparisons (E1)

The explicitly focused pane remains the only owner of an editable record and
its draft. A visible active nonfocused NPC, Session or Map tab now displays a
bounded immutable GM-only comparison instead of requiring promotion merely
to read its content. NPC comparisons show accepted private GM reference
fields and rich notes; Session comparisons show metadata, private prep,
prior/current events and GM-draft summary documents; Map comparisons show
static artwork fit without altering its source and basic accepted metadata.
No comparison renders player controls or consumes a player projection/cache.

## Scope and admission

- The dedicated serial worker reads only supported active nonfocused tabs of
  the accepted GM layout, up to eight. It never scans hidden tab records
  or mounts a second editable owner. The exact immutable key includes host
  generation, package path, campaign identity/revision, active layout,
  pane/tab and destination identity, and archive status.
- The worker verifies the exact typed record identity and revision, an
  independent canonical `campaign.inspect` record comparison, and the
  current `workspace.status` scope/revision before returning the whole
  comparison batch. A mismatched or rejected batch cannot supply partial
  cache data. Changed record/layout/path/host scopes invalidate stale
  records; the mode generation and exact serial ticket also guard adoption.
- Query-only outcomes never use generic model adoption, scroll/camera
  checkpoint preflush, publication or draft mutation. Local focused text
  and IME remain usable during the pending exact read; authoritative commands
  retain their normal admission checks. Stop still clears the actual player
  window immediately. Local shell trigger/keyboard routes may open Search,
  Layout, Mode or Help without queuing an authoritative command.
- Unchanged scopes do not reread on typing, rendering, or resize. Local
  input is not part of the cache key. A failed same-scope comparison does
  not auto-retry; focus explicitly to inspect that record or change scope.
  Background reads remain available beside a dirty focused draft; dirty
  focus, tab close/move/drag and history guards still apply.
- Accepted rich-note structure uses the existing bounded read renderer,
  not an editable lens. Individual note documents above 512 KiB and
  private note image content use explicit placeholders. Metadata excerpts
  are bounded, as are the first twenty beat/pin labels. Static comparison
  artwork is restricted to the existing verified GM asset decoder with a
  one-million-pixel comparison limit. Larger artwork and the interactive
  map canvas require focusing the map.

This is a first comparison slice, not full independent per-pane editing,
image-rich private note parity, map overlay/camera/gesture parity, or
general per-tab scroll restoration. Other record kinds retain existing
focused editors or placeholders. No simultaneous multi-owner draft is
introduced.

## Actual Linux X11 / Rune / CLI proof

Run `apps/campaign-native/scripts/verify-visible-records-x11.py <new-output>`
or select `visible-records` in the native regression runner. The verifier
uses a fresh synthetic package, two same-name NPC identities, a session,
a decorative three-color map, a private Xvfb/AT-SPI bus, real native
pointer and keyboard input, and a transparent owned stdio host relay.

Verified 2026-12-06 against the immutable v27 host and final native build:

- Host SHA-256:
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`
- Native SHA-256:
  `c2aa11a28aafc5dbdc8ccc9278b66d8833f11fdf44c949f303c888aa5061980a`
- The initial three-pane layout has a focused NPC, private session prep
  and static GM map comparison. The hidden duplicate NPC is not queried.
- Actual keyboard Quick Capture input occurs while an exact background NPC
  read is held at the real relay. It remains focused and exact on completion,
  while the accepted private GM note and secret are read side by side. Dirty
  tab/close/move/Back attempts and a real pointer tear-out send no workspace
  mutation or private-record reread. Explicit discard, not auto-focus,
  releases the draft.
- Actual promoted same-name sibling identity, Back/Forward, physical divider
  resize (ratio 0.5 to approximately 0.5453), explicit tab move, promotion and
  confirmed named layout save result in exactly ten workspace actions.
  Seven adjacent readback batches (two visible active record reads, canonical
  campaign inspection, independent workspace status) verify exact identities,
  full same-revision records and no hidden tab reads within the comparison
  batches. All 101 host acknowledgements succeeded; no campaign Save or
  record mutation was sent.
- An actual public NPC player preview is held paused throughout. Real
  nonoverlapping X11 windows prevent capture occlusion; before/after held
  pixels compare exactly (absolute error 0). Player accessibility excludes
  the private note/reference/session/duplicate/campaign canaries, package
  path and record IDs. Fresh independent CLI open verifies unchanged
  campaign records and campaign history, exact final saved workspace, and
  stopped/null player endpoint with the retained held checkpoint selections.

Native 356 passed + one opt-in ignored in default and all-feature suites;
strict all-target Clippy passed in both configurations; fmt and diff check
passed. Headless root fmt, 299 all-feature tests (including 64 real CLI
journeys), and strict Clippy separately passed. Independent source/actual
artifact review performed. No original/user campaign was accessed.

- [Initial private session/map comparison](../apps/campaign-native/evidence/visible-records-initial.png)
- [Dirty focused session beside private NPC and map](../apps/campaign-native/evidence/visible-records-dirty-session.png)
- [Exact same-name duplicate promoted](../apps/campaign-native/evidence/visible-records-duplicate.png)
- [Moved/resized and saved layout](../apps/campaign-native/evidence/visible-records-moved-resized.png)
- [Unchanged held public-only player](../apps/campaign-native/evidence/visible-records-held-player.png)
