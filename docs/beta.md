# First session in Campaign GM

[Download](builds.md#download-a-build) · [Build from source](../README.md#build-from-source) · [CLI examples](../cmd/campaign/README.md) · [Coverage and limits](../PROGRESS/README.md)

Use only made-up records and artwork in a new disposable campaign. Leave
real campaigns and backups closed. Keep the projector disconnected for
your first session. Visible Mac behavior, accessibility, physical routing
and [release checks](../PROGRESS/README.md) still need separate verification.

## Open a new table

Start with one private display and a disposable campaign on local storage.
Open the installed **Campaign GM.app** or your local `build/Campaign GM.app`.
Use **Tab** and **Shift-Tab** to move through the chooser, including rows
outside the visible area. Press **Space** to open a focused folder.
In a writable folder, enter a **New campaign name** such as
**River Crossing** and click **Create and open**. To return, browse to that
folder and select **Open** beside the package. Keep the entire app together.

A campaign is a directory. The manifest, database, lock, assets and database
sidecars belong together. Leave retired campaigns closed. No legacy importer
is enabled. The beta uses the local OS account as its trust boundary. Use a
private account and avoid shared or synchronized storage.

## Prep a scene

Open **Records** to see the directory. Select a row to open an existing
record. For an empty campaign, start with **New record**.

1. Name a new session and write its opening scene. **Save** or **⌘S**
   commits a draft. Enter starts a new line.
2. Add an NPC, a faction and an affiliation between them. Choose membership
   to put the NPC on the roster. Link the session to the NPC. Add a note to
   the session for information the players should never see.
3. Use **Include in group** on related drafts and **Save group** to commit
   them together. A version conflict keeps the draft for comparison. Review
   the incoming version before choosing whether to keep, duplicate or discard
   your draft.
4. Create an encounter and add participants. Select a [map](#run-a-map)
   to assign its tokens. Update conditions and use **Next turn**. Save the
   encounter to commit the new turn and conditions together.

Use **Add statblock** above the notes on any NPC, including a character or enemy. Fill
only the [D&D 2024 fields](architecture/statblocks.md) you need. **Save**
commits the whole record. **Cancel** in the statblock keeps other edits.
Saved statblocks open in Read. **Edit statblock** changes the reusable
creature. **Read record** and **Edit record** switch the narrative view.
**Expand** and **Compact** change only the portrait view. **Edit portrait**
is a separate action.

To run two guards, add the saved NPC twice. Use **Show initiative** to
change the current guard’s HP, initiative or conditions. Use **Next turn**
to check each guard. **Starting stats** shows the current guard’s copy
if the NPC had a statblock when added. Select the linked name to inspect the
template, or select a linked token on Map and use **Inspect NPC** in its
options. These actions stay on the GM display.

To arrange your [private workspace](architecture/workspaces.md), press
**⌘K**, type **New workspace** and press Enter. Use the same search for
**New tab**, **Split right** or **Detach tab**. Keep detached editors on a
private GM display. **Workspace navigation** takes you back to other workspaces.

**Undo** and **Redo** offer the newest edit whose [versions](architecture/history.md#which-reversal-does-the-gm-confirm)
still match. Check the target before confirming. Closing the last client
can end the session and its reversal stacks. Recent Activity can survive reopening.
In **Settings → Campaign · History**, clearing Activity hides past entries
and keeps the reversal stacks. Clearing Undo/Redo releases those stacks.
Neither action erases backups.

## Run a map

Use **Map → Import image**, choose a PNG, JPEG or binary P6 PPM, then choose
**New map**. The original stays untouched. The [image limits and conversions](../cmd/campaign/README.md#attach-artwork-to-a-new-map)
also apply in the GM window. PNG preserves [transparency](architecture/source-art.md). Previously flattened images stay opaque until you import the original again and replace the image. For an existing, unlinked private map, **Replace
image** requires matching dimensions. Save any intended attachments before
using **Settings → Remove unused artwork**. That permanent operation can
remove imported files that were never attached.

- Use **Details** for map settings. Create pins and tokens in **Records**.
  Choose their map, position and linked record. **Move** previews a drag.
  The drag preview stays private. Release commits the move. Escape cancels a pending gesture.
- In **Layers**, select an artwork layer and choose **Edit artwork**.
  Select a source and choose **Place image**. In a short window, focus
  **Left · map pixel** and press **Page Down**. Tab to **Preview** and
  press Enter to see the private copy. **Cancel** leaves the drawing
  unchanged. **Place image** confirms the edit.
- Choose **Reveal** or **Conceal** and add a concealed fog layer if needed.
  Release commits the changed cells as one stroke. Check the fog at the
  intended zoom. A revealed cell can expose anything painted into the image.
- **Notes** keeps a session or note editable beside the map. You can
  switch between drafts and return to them in Records.
- **Author** opens tools for parts, roads and sites. Choose an operation,
  fill its fields and use **Add to draft**. Propose the steps and inspect
  the comparison in **Plans**. **Apply to campaign** accepts the edit.
  A conflicting edit can require replanning. This [authoring workflow](architecture/map-authoring.md)
  is available for feedback. Its design and interchange format remain open.

## Try the CLI alongside the GM

Keep a session draft open. Use the [downloaded bundle's CLI](builds.md#macos)
or run `export PATH="$PWD/build/release:$PATH"` in your source checkout.
Set `table` to the new package path and inspect what the CLI can access.

```sh
table="$HOME/River Crossing.campaign"
campaign --package "$table" types
campaign --package "$table" list --type npc
campaign --package "$table" describe npc.update --json
```

Use the [guarded rename](../cmd/campaign/README.md#edit-with-version-checks)
with the displayed IDs and version. Add `--actor agent` to identify an agent
edit. Actor labels affect attribution only. On a lost response, check the
original operation key with `receipt` before attempting another edit.

Press **⌘K**, type **Agent Activity** and press Enter. Filter by actor,
pin the panel or inspect a change. **Show on Map** replays a retained
movement privately when geometry allows it. **Back** returns to the previous
map and view when still available. Inspect changes in the Activity
panel. From a detached editor, the command focuses Activity in the home
window if the panel is already open there. Otherwise it opens Activity in
the detached editor.

**Follow** starts off. Turn it on for in-place emphasis or a quiet command-bar cue during typing. **Reduce motion**
keeps the cues static. Changes still arrive with Follow off.

## Share only a reviewed view

**Physical output awaits manual QA.** Rehearse without an audience. Use a
private GM display and one independent external display in extended mode.
Turn off mirroring and notifications. Leave a neutral desktop underneath
the player window. Check the [actual route](architecture/audience-route.md)
yourself. The app cannot confirm physical black or shield the desktop.

1. In **Presenter**, check **Private GM display**. For the unassigned external
   screen choose **Use for players**, then **Confirm blank fullscreen destination**.
   Choose **I checked the displays · Start blank**. Confirm black at the
   receiver. Stop if the route is wrong.
2. Select an eligible saved record or map. Choose **Stage saved** (**Stage**
   in compact layouts). In **Presenter**, inspect **Next** for private text
   or details painted into the map. If needed, **Discard Next**, correct
   the source and stage again.
3. Choose **I reviewed these pixels**, then **Publish Next**. Wait for
   publication to finish and check the receiver. A [GM thumbnail](audit/presentation.md#follow-a-reveal)
   can change before delivery.
4. **Pause** holds the last publication. Stage and review a fresh image,
   then **Resume with Next**. **Continue current · Discard Next** keeps
   the existing image instead.
5. **Blank** clears the player view and keeps the session open. Stage,
   review and publish again. **Stop** ends the session. [Loss of a trusted
   route, control or player](architecture/presenter.md#idle-and-reconnect)
   clears Live, Next and approvals even during Pause. Reconnecting leaves
   the player blank. Restore GM control, check the displays and repeat steps 1–3.

**Portraits** start private. To make one available, select **Allow review**
and save the NPC. **Show portrait** opens a private preview with **Image only** selected.
Check any optional caption before **Stage for review**, then review and publish.

**[Live map gestures](architecture/live-play.md)** can show intermediate
movement or revealed ground. On a map with fog, select a visible token for
movement. In **Player preview** (**Preview** when compact),
choose the token and distance option or **Allow public reveal**, then **Stage
for review**. **Approve initial image**, inspect all ground and controls
players could see, then choose **Approve exposure and controls** and **Publish Next**.
On the approved map, deliberately choose **Live move** or **Live reveal**
before each drag. Escape cancels the gesture. Players may already have seen it.

## Run a private puzzle

1. In **Puzzles**, choose a preset and **Start private game**. In **Nine
   Lanterns**, light all nine by toggling a lantern and its neighbors above,
   below, left and right. In **Rune Pairs**, turn over cards to match all four
   pairs. A mismatch stays visible until the next press.
2. To prepare a game ahead of time, choose **New setup**. Add a name, private
   clue and answer, then **Save setup**. Choose **Play** to start it fresh.
   Make another setup for a different room or campaign. Each holds its own
   preset and text. Authorized local campaign editors can read these records.
3. **Edit setup** changes a saved setup. If another editor saves first, use
   **Keep as new setup** or **Discard draft**. An edit to a setup in play
   closes its game. If a release is missing, the entry stays saved. Restore
   the [exact package](puzzle-authoring.md#share-and-update) to play it.
4. To show the table a board after a move, use **Stage puzzle still**.
   Inspect **Next**, then [review and publish or resume](#share-only-a-reviewed-view).
   Only the board goes to the player. More moves leave Next and Live alone.
5. **Cancel** stops startup. **Finish game** clears this game's unpublished
   still. After a move, edit the optional result and choose **Save note** for
   a session or **Discard result**. No moves are saved. Closing or losing
   the [Mac helper](architecture/puzzles.md) discards the game.

## Close, back up and troubleshoot

Save or discard drafts, stop presentation and close clients before copying a
campaign. Choose unused destinations for backup and restore.

```sh
campaign backup "$table" "$HOME/River backup.campaign"
campaign restore "$HOME/River backup.campaign" "$HOME/Recovered.campaign"
```

Restore starts a new epoch. Use fresh versions and operation keys. If a write
is unconfirmed, preserve the complete package and consult the [recovery rules](architecture/save.md#failure-semantics).

If a large fog edit returns `limit.exceeded`, check the [snapshot limits](architecture/sync.md#large-replies).
For an older package that cannot open a full view, keep the original closed
and inspect known IDs on a restored copy. A new edit must fit as a whole.
If the CLI reports `ipc.identity`, stop and check the [owner and package](architecture/owner.md#hold-ownership).
Keep both lock files intact. Reconcile any uncertain edit before retrying.

**Settings → Copy Diagnostics** offers opt-in local failure recording and a
preview. Only **Copy** writes to the clipboard. Reports contain limited
operation and platform details. The owner can be closed when you run
`campaign diagnostics list` and `campaign diagnostics export REF`. No automatic
upload occurs. Review the text before sharing it.

## Building and checking changes

For source changes, [prepare a development checkout](builds.md#development-checkout).
[Build dev and release](builds.md#build-and-run) before running a
[process trial](../tests/native/README.md). The build guide covers
[build numbers](builds.md#build-numbers) and [reproducing the checks](builds.md#reproduce-the-checks).
Keep the [Mac comparisons](../tests/native/mac-comparison.md) until results agree.
Physical output, power loss and performance still need [manual QA](../PROGRESS/log.md#deferred-and-manual-checks).
