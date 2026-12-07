# Guarded native draft navigation

The owner chose one unsaved local editing draft at a time, with explicit
Save, Discard or Cancel before leaving its owner. The current focused
ordinary editor remains the owner during confirmation. Tab focus and close,
reopen, workspace toolbar actions, roster selection, GM history and mode
buttons use one typed local transition. Keyboard tab/history/mode navigation
outside focused text/IME uses that same boundary; unrelated global commands
remain inhibited. Roster requests capture the exact record ID, not its
changing list index.

Save is deliberately two separate serial host operations: apply the exact
candidate to accepted working state, then explicitly save to the active
package. Only the matching worker tickets can advance the phase. Save
requires a clean matching campaign ID, exact destination (canonical first
Save destination when pathless), and expected next authoring revision before
navigation. Failure never silently retries; local draft or accepted unsaved
work remains reviewable. Cancel leaves input and focus owner unchanged.
Discard before ordinary workspace/mode navigation discards only local editor
input; accepted unsaved campaign changes remain. Campaign close/open/new/exit
uses the campaign-wide explicit Discard behavior. An invalid first-Save path
or specialized draft candidate cannot be implicitly applied.

A separately tracked read-only Presenter-history worker now permits the
local mode gesture without admitting another authoritative command. Its
validated navigation snapshot is adopted only for an exact current scope
and ticket; returning to GM drops the stale Presenter read. An elapsed-only
heartbeat can likewise coexist with the local clean mode gesture; no
presentation/playback mutation is implied. Independent review identified
and the implementation addressed reconciliation lockout, dirty shortcuts,
exact first-Save acknowledgement and the passive history-read admission.

## Actual private X11

`apps/campaign-native/scripts/verify-draft-navigation-x11.py` uses an actual
native binary with the exact sibling host (no proxy), private HOME/XDG
directories, independent CLI fixture and fresh readback. It tests two
synthetic NPCs by editing, Cancel/retention, Discard, Save and exact tab
navigation, dirty mode Cancel and Save, physical return-to-GM click, and
Close/Save followed by fresh CLI verification of both saved owners and
absence of discarded text. It never uses an original package.

The first three attempts passed the record navigation steps but failed
return to GM; their reports are retained at `/tmp/v30-draft-proof`,
`/tmp/v30-draft-proof-physical`, and `/tmp/v30-draft-proof-final`.
The independently reviewed passive Presenter-history read fix passed the
complete journey in `/tmp/v30-draft-proof-readfix` (report SHA-256
`91415b6bd2091ce6a4a9842b7676137640b84ff0245a956ac835022daed159b8`;
native SHA-256 `09cb589cd1e5fa39649279501c2a522d5d0eafa63fd831cfe8e8d2b286a246e8`;
host SHA-256
`bdcb57f4221db9cbc774899cac760e2c95850242ffb659bfe2e3f46359fcee01`).
This is virtual X11, not physical monitor acceptance.

## Remaining boundaries

Not every direct linked-record/directory/search surface yet enters this
prompt; those retain their existing dirty-navigation guard. Specialized
independent authoring transactions (e.g. explicit artwork subeditor,
relationships, faction membership, map placement tools) may require
Cancel followed by their own Apply/Confirm before navigation Save;
do not conflate the two transactions or silently discard them. The
existing local editor buffers are not persisted across a process crash;
the automatic recovery slice snapshots accepted unsaved authoring only.
Full one-draft parity and exact current broad GUI qualification therefore
remain open.

The exact final development pair, after ordinary dossier/Item/Thread close-Save
candidate admission and defensive passive-read guards, passed the same complete
journey again: `/tmp/v30-draft-proof-releasecheck`; report SHA-256
`28ffc46bf5af324d23a51aacf99c761db8ee3be56e3d4f7acf119d699fddf9a5`,
native SHA-256
`6f0cbf2ad578c36c25249608c1940c4ffc42f6f617ed18383f513a63fa79dda0`.
The host is unchanged. Additional focused unit tests verify unmatched
tickets cannot advance either phase and unsuccessful receipts return to the
prompt. Root v30 all-feature suite 309/309 and strict Clippy pass; nested
default/all-feature strict Clippy and format pass.

### Follow-up: local NPC Cancel during passive heartbeat

The exact NPC edit mount may now perform its explicit local Cancel while
the serial worker is processing an accepted elapsed-only presentation
heartbeat. No Apply/history/authoritative command gains this admission.
The generic discard helper retains its busy guard; only the scoped NPC
Cancel uses the private reset helper. Unit coverage holds the worker and
checks stale owner/ticket and sticky Stop rejection, generic discard
rejection, exact local Cancel, and no second task. Independent review
passed.

The v30 native candidate
`5f3ff9b2594f99603c823e99d1c5e582e1cdea1e3a31b48c54a75f0b373db6f6`
passed 446 tests each in nested default/all-feature configurations, strict
Clippy in both and formatting. The strict nonfocused scroll rerun
`/tmp/v30-nonfocused-cancel-reveal` verified the retained dirty draft,
real independent scroll and held playback, physically revealing and
clicking Cancel, exact clean mode round-trip and identical directory
pixels. Its subsequent instantaneous layout-confirm enabled assertion
failed; the complete scroll journey is not claimed as passing.
