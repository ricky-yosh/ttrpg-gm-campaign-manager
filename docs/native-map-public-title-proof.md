# Explicit native map public title editing

The host already supports `map.visibility.setTitle` and requires an
explicit saved public map title before authorized Location-map links
are eligible for public summaries. The native GM map tools now expose
a scoped **Edit public map title** draft with Apply and Cancel.
An empty or whitespace-only title clears the explicit public title;
the safe generic Player title is `Map`, never the private GM map name.

The draft binds the exact active campaign/package/revision, map,
layout/pane/tab, owner generation and editor epoch. Invalid/stale
callbacks retain private input for review; there is no replay. The
GM-only private automatic recovery snapshot includes bounded title
and detached text/composition buffers, including an exact empty
clear draft. This is review data, not automatic restore or publication.
Apply validates and reconciles the exact accepted full map and
campaign before/after; only the explicit title changes. No implicit
Save, stage, or playback mutation occurs. An accepted title edit
must still be separately saved before ordinary publication; Pause
keeps the held Live frame.

The existing historical link authorizations remain intact on clear:
public eligibility depends on an explicit saved title; the host
prunes only missing links, not temporarily ineligible existing links.
The public summaries omit ineligible map edges and are never
derived from the private name. The UI does not authorize new links.

## Verification

Four focused controller/state tests, 656 native all-feature tests
(zero failures, two ignored), formatting, strict all-target/all-feature
Clippy and locked default-off build passed. The headless workspace
passed 332 tests (including 70 actual CLI journeys), formatting and
strict Clippy. Independent source review covered exact scope,
private recovery, detached input budget, no implicit publication
and retained historical authorizations.

The exact actual private X11 synthetic v3 passed with host
`a5e6dc61e44f3137d15c2e8b2532f61586dbbeba3e8d245ce3033dacd6375ea4`
and default-off debug native
`9874a01c54e91dc5143caf808af33da7f954667b98d12c14f9616f200e19dca2`.
The verifier tests the real local title draft Cancel and refused
premature Save, explicit trimmed Apply and separate Save while paused,
unchanged held Player and changed Next, Resume, explicit clear
and separate Save, safe generic Map next/resumed title, and
retained authorizations with suppressed ineligible public links.
Independent fresh raw readback checks the complete saved campaign,
stopped state and null Live.

The first verifier had an uncertain Apply admission across a
background checkpoint (no title RPC or mutation). The second
completed the first Apply/Save/Resume and cleared the input, but
the empty accessible entry omitted its Text and EditableText
interfaces. Its exact private automatic recovery receipt nonetheless
captured the empty string. The final verifier qualifies each Apply
only after exact private recovery and a fresh acknowledged heartbeat,
stable exact enabled entry/action and closed wire; no semantic
replay. It accepts the pinned adapter's empty-entry representation
only for the exact requested empty value and still requires the
acknowledged empty recovery receipt. Nonempty input must match exactly.

Evidence `/tmp/native-parity-map-title-v3-actual/evidence`;
result `9338ed10951dc2c482eacb11a18e5403b1727a310d0cae7628cfe7c414454ce9`;
wire `7e9dd40e3d0624e17887425ccf35f694b4088197cb9b4929b71b9228b43bd17f`;
first Apply admission `6b6fca0f38082d3300710b5406d920ba2350755bd9841fd265fab25b49e88a4c`;
clear Apply admission `31aee51869d91c9833bb9cd82c02f9b152fa2f18488a4dea797503c90e7f3c6e`;
fresh raw readback `2b8b0542cd545f81881764030f0b457b82c04a6f75cff55905aa910084aff663`;
verifier `3c60e553eb33a96432556c80734bf116c674ffb5aff859f8c8f48630f60af5f3`.
The earlier failed verifier attempts remain retained. This is bounded
synthetic Linux X11 proof, not whole-current release or physical
projector qualification.

Independent actual audit verified 85 successful exact unique RPC
pairs. The two private qualified recovery/heartbeat anchors were
27/28 and 57/58; exact title requests 31/61 used canonical
`Lantern Passage` and null. Complete accepted raw map/campaign
transitions rev1→2 dirty→3 saved→4 dirty→5 saved differ only
by intended title and Apply timestamp. All seven actual Player
trees and every wire public projection excluded private canaries;
held pixels were byte-identical across each draft/Apply/Save,
Next changed only after Save, and Resume published the new
title or safe generic title. Exact prior authorizations remain
in raw even when the two public Location edges are ineligible.
Fresh independent host raw matches saved and stopped/null endpoint.

## Exact 22671de optimized final-registry targeted retest

Frozen case 102 failed before its second Apply dispatch: the empty draft's
private recovery and fresh heartbeat were acknowledged, but a one-shot full
accessibility DTO comparison changed before dispatch. No clear-title request
was emitted. The exact paired-ref verifier now reacquires two independently
qualified read-only samples inside the bounded admission window, comparing
semantic identity and the complete action list; it still dispatches once,
outside that window, with unchanged wire and the same heartbeat. No product
or campaign change was made for this correction.

The separately run synthetic X11 retest **passed** on the exact release pair
from [the 22671de stage](native-22671de-optimized-stage-proof.md). Independent
review checked all 82 closed, successful RPC pairs, exact private canceled
recovery and two qualified Apply receipts, title normalization then explicit
null clear, exactly two separate saves, raw map/campaign preservation and
historical links, stopped/null fresh host reopening, and identical held
Player rasters until Resume. The actual resumed generic Map Player and all
captured Player trees excluded private canaries. This is not a separate fresh
Player GUI launch or physical projector qualification, and the original
frozen case remains failed in its historical aggregate.

Evidence `/tmp/map-public-title-predispatch-reacquisition/evidence`:
- verifier `7ffd4716bea056a86107e7c17a7c4e860fcd68ffff4aaa20ba760a83ec2c9be6`
- result `7c5acf18195bf5e98a6199389e1b3a6e52b9c7a6c76d72c131f4bc0feafa922c`
- wire `80eb99f91d77962fb1ce8bbb541cd8dfd29a6a2f3307e6f7921a791c6b671e04`
- first and clear admission `1c906fb0013611b50f5eb7d5891f8821cc6467dade0219f2a6d2c01a9891e02e`, `4c74c7b1f6e89462001136fa6c5dbcbfd63c585f7869016dfd5c7c2a81f819df`
- independent raw readback `efa2d9be6a4e7ae428817098678389b30d2e71be4d77468aa28080629d03a3f4`
