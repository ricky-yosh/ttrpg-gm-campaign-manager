# Native archive, restore and permanent map deletion lifecycle

This focused M7 journey exercises the existing generic native record lifecycle
on an imported map with one attachment and an incoming map shortcut.
No backend schema or product behavior changed in this slice; the verifier is
new. Archive is the normal reversible action, and permanent deletion
requires an exact impact preview plus explicit confirmation.

A synthetic campaign holds a public source-map frame while the GM searches
for and archives the exact private target map, saves, searches the archived
target, restores, and saves again. Both saves preserve the exact map records,
including incoming historical links and the attachment; only lifecycle state
changes. A first delete preview reports exactly one incoming shortcut and one
attachment removal, no pins/tokens removed. Cancel sends no delete. A second
fresh preview and explicit Confirm remove the target and clear only the
incoming destination link and its now-inapplicable visibility entry.
Campaign Undo and Redo each act on the single authoritative Delete map history
entry. A third explicit Save persists the redo result. The source survives
with its independent private pin/location record, and the unrelated map
remains exact. Held Player output stays unchanged until Stop; fresh reopened
campaign history is empty under the session-only history decision.

## Exact verification

Synthetic private Linux X11 run with host
`115cff5a0e224da6478324e3e3388ebd7b49f676d21a5cd4d4e4554dc733d770`,
native `8f61d56ae78c125b00f2773b80f575f41ebea0ab239419d213d6e3e6b3dd7109`,
verifier `6a23db834e0d198191408182c185407e4078c59f49cbf2556ab1d89d041025d9`,
exit 0. 30 admitted semantic actions; 119 closed successful pairs with globally
unique matching request IDs. The exact eight workspace navigation actions
are search-directory then exact map dossier, repeated for target/archived
target/restored target/source. Search scope is All; current result row and
ACK identity/status are validated before one dispatch.

The authoritative mutation chain starts at revision 1 and advances exactly
through Archive 30 → revision 2, Save 37 → 3, Restore 54 → 4,
Save 60 → 5, Delete 77 → 6, Undo 91 → 7, Redo 99 → 8, Save 106 → 9.
Each new mutation and Save correlates its exact sent/ACK pair and expected
revision; Saves are clean at the exact package path. Both delete previews
return unchanged current revision, and no permanent delete occurs on Cancel.
Undo cursor 2 and Redo cursor 3 have length 3; fresh open resets session
revision to 1 and history cursor/length to 0 with no Undo or Redo.

Independent fresh raw readback matches the exact saved final campaign.
The target is absent, the source pin destination/visibility cleanup exact,
survivor map unchanged, and no unrelated authoring change. Retained
Presenter checkpoint remains stopped with null live output; held public
frame and staged Next are independently checked against acknowledged
state. All held Player trees and PNGs satisfy private canary and exact raster
assertions.

Report `fd60eba1d417e63d89ec4b0f622efaf3f5d8439ed464602eb2539b9b5382d3de`;
wire `7744730a292501479dfb1657283b6b1626d858135a6fa905b40c29a043c1fd00`;
fresh final campaign
`3d15f03b9caa2b8ea3eb27edc26a0e4f5c93092c63aa4ba0391031382728435b`.
Evidence `/tmp/native-parity-map-record-lifecycle-v13-actual/evidence`.

Earlier isolated attempts remain failures, including prelaunch permission/
readiness errors, empty field and selected scope assumptions, result label
collisions with mounted tabs, incorrect revision increments and final
method-schema/session-history assumptions. Two earlier journeys completed
all actual GUI actions but failed final verifier oracles. The final verifier
checks exact current input and actual closed ID evidence rather than retries,
and preserves every privacy, record lifecycle, history, and raw readback
assertion. No original campaign, physical display or release qualification
claim is made.

The tracked and registered verifier also passed a fresh selected-case run
from clean `1062a8f` source against the newer tested native product pair
`f2c6f97829ffae5c8f60723c2a376492dbfb3b0e6f15620b064c526efa1cea0f` /
`115cff5a0e224da6478324e3e3388ebd7b49f676d21a5cd4d4e4554dc733d770`.
The wrapper selected only `map-record-lifecycle`, exit 0 in 47.78s, and
the inner verifier passed all 30 semantic actions and 121 closed pairs.
Wrapper report `e0e0fbd52391885a2e074c9509957d8d502aec1bd152b2ddd40c30d8400ab0db`;
inner report `42f5e18012fb383e1b1e729e6fb09467033d27b4b058a7f69ca38f5e6a37b34a`;
wire `257ad25bface4f94e1f0e369bbcb792d2252c52a53ba1f091c660574c6822513`.
Evidence: `/tmp/native-parity-1062a8f-map-lifecycle-registry/evidence`.
This verifies registration and the newer product, not the full registry.
