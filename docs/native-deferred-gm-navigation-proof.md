# Deferred exact GM navigation during elapsed-only Presenter checkpoints

The native shell now accepts a single explicit clean GM Back or Forward
gesture (toolbar or the existing keyboard shortcut), active typed NPC link,
or active Location hierarchy/detail-card link even while the existing
serial host worker owns the exact elapsed-only Presenter heartbeat. It shows
**Navigation waiting…** in the GM shell and disables further eligible
navigation buttons until that slot resolves. The pending navigation is a
typed intent, not a queued callback, and never replaces or automatically
retries an earlier intent.

Admission and dispatch each require the same accepted campaign, package
path, host/mode generation, campaign and workspace revisions, exact focused
layout/pane/tab/destination, and the current history direction or active
typed private link. Link admission also checks the existing accepted record
owner, page/section, mount epoch and exact ID. Both retained heartbeat
attempts and the serial worker ticket must match. The worker repeats the
model-level campaign, path, revision, focus, history or linked owner/edge,
and clean draft checks before issuing the ordinary typed workspace action.
Elapsed metadata is the only heartbeat adoption; a successful
matching elapsed ACK is necessary, never merely a worker becoming idle.

A dirty or changed local input incarnation, changed scope, active modal,
gesture, pending position/camera/resize, changed row or unavailable edge
cancels the slot instead of carrying intent into a different view. Opening
the local search/layout modal cancels synchronously, even if it closes
again before the next poll. Explicit
Stop clears the player and cancels the slot immediately, before waiting for
authoritative Stop. Exit, reconciliation, retired submissions and uncertain
or rejected heartbeat outcomes do not dispatch pending navigation. Ordinary
nonelapsed workers, general directory actions, record mutations, Save,
Presenter navigation and other controls are not queued. No new schema or
public content/publication behavior is introduced.

## Reproduce

With a locked compatible host/native pair and private Linux X11 tooling
(Xvfb, xdotool, a window manager, D-Bus/AT-SPI and ImageMagick):

```sh
CAMPAIGN_HOST=/absolute/path/to/campaign \
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
/usr/bin/python3 apps/campaign-native/scripts/verify-deferred-gm-navigation-x11.py \
  /tmp/new-deferred-gm-navigation-proof
```

The verifier creates its own synthetic package and private X11 session.
Its local proxy forwards the original heartbeat request once to the real
host and withholds only the corresponding real response for a bounded
interval. A physical press occurs while that specific response is held.
The actual visible waiting indicator must appear while no workspace write
has been sent and both history controls are disabled. Upon release, each
successful checkpoint ACK must be immediately followed by exactly one
workspace action. No retry or arbitrary delay is used to manufacture a
successful gesture. Ten navigation/cancellation phases and independent
fresh CLI readback check exact typed IDs, revision sequence, complete
workspace state and historical records; a second private player window
must retain pixel-identical held output with no private canaries. The dirty
draft phase retains exact local name text; the local search modal invalidates
another pending intent and is closed while the same ACK is still held,
requiring the shell to report cancellation rather than merely hiding its
pending indicator in the modal accessibility tree; sticky Stop clears the
player before releasing its heartbeat and sends only the ordinary read-only preflight and authoritative
Stop afterwards. No owner/campaign save, relationship/asset mutation or
incidental position checkpoint is admitted.

## Verified Linux evidence

Final standalone private actual proof exited 0 in
`/tmp/native-deferred-gm-nav-final3` on the exact executable pair:

- Native SHA-256:
  `7377f33a1a192870c29d1b32438cfbf032fbb79c18d3f2d12cbd07604c4ec97d`
- General v27 host SHA-256:
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`
- Report SHA-256:
  `785664043d7b437bbac5256b6e38cf4809e9b77451bd6fca96a07b4370782a43`

Native formatting, locked default/all-feature tests (404 passed each,
one pre-existing opt-in test ignored), both strict all-target Clippy
configurations and locked default build passed. Root formatting, 299
locked all-feature tests including 64 actual CLI journeys, and strict
Clippy passed. Selected regression runner tests passed 4/4.

Independent source and final actual evidence review approved. All 65 actual host requests paired with successful ACKs. After one
baseline Open, seven physical deferred gestures were admitted (Back,
Forward, NPC relationship Open, exact duplicate-name Location Open,
Location child Open, Back, Back). Each issued precisely one typed workspace
action immediately after the corresponding real heartbeat ACK; one exact
workspace revision increment per action, with no position write. Three
additional waiting gestures canceled (dirty retained input, local search
modal, sticky Stop); none dispatched a navigation. The Stop transcript
retains the two ordinary read-only status preflights followed by the
explicit guarded Stop; the separate player window had already closed
prior to release. The independent fresh CLI readback matched the entire
unchanged synthetic campaign and final raw workspace status exactly,
except for the expected stream-local workspace revision reset from 9 to
1; stopped Live is null. The two actual paused player PNGs are identical
(SHA-256 `375010462123936a0e4726be47b7ee55f776e11d7707cca558b142de3357f417`)
and no private canary appears in the player accessibility tree.

Earlier proof `/tmp/native-deferred-gm-nav-first` completed seven
successful delayed navigations, dirty cancellation, identical held pixels,
and Stop before ACK, but exited 1 on the incorrectly overconstrained
expectation of immediate Stop wire following the heartbeat ACK. The
second proof `/tmp/native-deferred-gm-nav-final` passed on native
`1e21a7fb16f93ed7f4c78e210f0911feebcef13774dd6ae5205f8241801dc111`
(report SHA `7a235f58fc4e35e71a8bb6d51a53278e71c658a4c5827baa3f6ccb8827069336`),
with corrected exact two read-only preflight pairs, full fresh-stream
workspace comparison, and an additional search-modal cancellation.
Visual review found the modal's accessibility tree could hide the
underlying waiting indicator rather than prove immediate cancellation
before the ACK. The final source explicitly cancels at modal opening and
the final verifier closes the modal while the same response remains held,
then checks visible cancellation before release.

Synthetic actual screenshots:

- [Back waiting during real withheld ACK](../apps/campaign-native/evidence/deferred-nav-back-pending.png)
- [Forward waiting](../apps/campaign-native/evidence/deferred-nav-forward-pending.png)
- [Typed NPC private link waiting](../apps/campaign-native/evidence/deferred-nav-npc-link-pending.png)
- [Exact Location child link waiting](../apps/campaign-native/evidence/deferred-nav-location-child-pending.png)
- [Dirty local edit canceled navigation](../apps/campaign-native/evidence/deferred-nav-dirty-canceled.png)
- [Local Search modal opened during held ACK](../apps/campaign-native/evidence/deferred-nav-stale-modal.png)
- [Modal closed, pending navigation still canceled before ACK](../apps/campaign-native/evidence/deferred-nav-stale-canceled.png)
- [Sticky Stop before heartbeat ACK](../apps/campaign-native/evidence/deferred-nav-stopped-before-ack.png)
- [Held player before navigation](../apps/campaign-native/evidence/deferred-nav-held-before.png)
- [Held player after navigation](../apps/campaign-native/evidence/deferred-nav-held-after.png)

The selected scope does not claim arbitrary controls remain actionable
during background work, broad automatic replay, hardware/Wayland or other
platform acceptance, or release parity.
