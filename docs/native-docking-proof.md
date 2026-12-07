# Native cross-pane pointer docking

The GM workspace uses Rune TabStrip's actual tear-move and tear-out
events. A detached tab remains within this single GM window: there
is no detached document window and no docking into the independent
player or Presenter workspace.

Each pointer event reads the full current presented viewport geometry
of every accepted GM pane. The gesture is scoped to exact campaign,
package, host generation, campaign/workspace revision, named layout,
pane/tab/index and geometry generation. Incomplete, overlapping or
changed measurements cancel. Hover paints a local highlighted pane
and a concise directional or center dock label only. It does not
change the persisted workspace tree, GM focus, campaign records, or
Presenter.

A release must match the exact shown preview and unchanged measured
layout. Center drops append the existing tab to another pane.
Left/right and top/bottom edge drops request the corresponding
horizontal/vertical split Before/After. The existing host workspace
operation alone commits the move or split. Same-strip reordering
remains the existing TabStrip route; docking does not also reorder or
clone the tab. A source pane may collapse under the host's existing
tree rules. Escape, leaving a valid target, reattach, window focus
loss, geometry/scale change, dirty state, modal or busy transition
cancel without a host write. A held drag defers elapsed heartbeat and
other ordinary scheduled work until release/cancel.

## Actual X11 proof

Run `apps/campaign-native/scripts/verify-docking-x11.py <new-output>`
against the built native application and stable host. It uses a fresh
synthetic package, isolated Xvfb display and separate AT-SPI bus;
AT-SPI discovers exact pane/tab screen extents and real xdotool
pointer travel enters the docking target. It checks:

- a same-strip reorder uses exactly one guarded Move;
- right-edge split from one pane with two tabs;
- cross-pane center move back into the other pane, with source collapse;
- Escape cancels an edge preview without any host mutation;
- resizing the native window during a shown edge preview cancels;
- left-edge split uses Before, with exact persisted first/second order;
- only the two deliberate initial record opens, one same-strip reorder and three valid drops
  send `workspace.apply`; no preview/canceled gesture sends one;
- no campaign Save, record mutation or Presenter Stage/Play/tab
  operation; independent CLI reopen verifies exact layout and a
  stopped blank Presenter checkpoint.

This is an actual isolated Linux/X11 input proof, not an assertion
about physical multi-monitor pointer docking or other platform
window managers.

- [Right edge preview](../apps/campaign-native/evidence/dock-edge-right-preview.png)
- [Right split](../apps/campaign-native/evidence/dock-split-right.png)
- [Cross-pane center preview](../apps/campaign-native/evidence/dock-center-preview.png)
- [Merged pane](../apps/campaign-native/evidence/dock-merged.png)
- [Left split](../apps/campaign-native/evidence/dock-split-left.png)
