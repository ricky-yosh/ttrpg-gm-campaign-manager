# First session in Campaign GM

[Download](builds.md#download-a-build) · [Build from source](../README.md#build-from-source) · [CLI examples](../cmd/campaign/README.md) · [Coverage and limits](../PROGRESS/README.md)

This guide describes the [current application](audit/README.md). [Workspaces](architecture/workspaces.md), detached editors and [public gesture feedback](architecture/live-play.md) are future changes.

## Open a new table

Start with one private display and a disposable campaign on local storage.
Open the installed **Campaign GM.app** or your local `build/Campaign GM.app`.
Choose a writable folder, type a name such as
**River Crossing** and click **Create and open**. To return, browse to that
folder and select **Open** beside the package. Keep the entire app together.

A campaign is a directory. The manifest, database, lock, assets and database
sidecars belong together. Leave retired campaigns closed. No legacy importer
is enabled. The beta uses the local OS account as its trust boundary. Use a
private account and avoid shared or synchronized storage.

## Prep a scene

1. In **Records → New record**, create a session. Name it and write the opening
   scene. **Save** or **⌘S** commits a draft. Enter starts a new line.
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
- Choose **Reveal** or **Conceal** and add a concealed fog layer if needed.
  Release commits the changed cells as one stroke. Check the fog at the
  intended zoom. A revealed cell can expose anything painted into the image.
- **Show notes** keeps a session or note editable beside the map. You can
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
map and view when still available. An inline inspector is available.
Detached inspectors are unsupported. **Follow** starts off. Turn it on for
in-place emphasis or a quiet command-bar cue during typing. **Reduce motion**
keeps the cues static. Changes still arrive with Follow off.

## Share only a reviewed view

**Physical output awaits manual QA.** Rehearse with synthetic content and no
audience. Use the main display for the GM and exactly one independent external
display in extended mode. Turn off mirroring and notifications. Leave a neutral
desktop underneath the player window. The beta refuses ambiguous routing,
including mirrored and extra displays, even during setup. It assumes the main
screen is private. Verify that yourself before opening a package. The beta
cannot confirm physical black or shield a private desktop under the player.
[Three-display routing](architecture/audience-route.md) is pending.

1. In **Presenter**, check the display arrangement and choose **Start blank**.
   Visually confirm black on the actual receiver. Stop if the route is wrong.
2. Select a saved record or map with eligible public content. Choose **Stage
   saved selection**. Inspect **Next** for private text and baked-in map
   details. If anything is wrong, change the source and stage again.
3. Choose **I reviewed these pixels**, then **Publish Next** to queue the
   approved image. Wait for **Awaiting player** to clear and check the
   receiver. A [GM thumbnail](audit/presentation.md#follow-a-reveal) can change before delivery.
4. In this beta **Pause** holds the last acknowledged image. Prepare a new Next, review it and **Resume with Next**.
   **Continue current** discards Next. If a source edit makes Next stale,
   stage and review a fresh copy.
5. **Stop** ends output. The planned [**Blank** control](architecture/presenter.md#serialized-transitions) will keep the session open and require fresh review and Publish. [Loss of a trusted route, control or player](architecture/presenter.md#idle-and-reconnect)
   clears Live, Next and approvals, even during Pause. After a stop, reopening
   or reconnecting leaves the player blank. Restore GM control if needed,
   check the displays and repeat steps 1–3.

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
