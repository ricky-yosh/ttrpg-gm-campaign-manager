# First session in Campaign GM

[Download](builds.md#download-a-build) · [Build from source](../README.md#build-from-source) · [CLI examples](../cmd/campaign/README.md) · [Coverage and limits](../PROGRESS/README.md)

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
4. Create an encounter and add participants. Assign tokens from its map,
   update conditions and use **Next turn**. Save the encounter to commit
   the new turn and conditions together.

**Undo** and **Redo** offer the newest edit whose [versions](architecture/history.md#which-reversal-does-the-gm-confirm)
still match. Check the target before confirming. Closing the last client
can end the session and its reversal stacks. Recent Activity can survive reopening.
In **Settings → Campaign · History**, clearing Activity hides past entries
and keeps the reversal stacks. Clearing Undo/Redo releases those stacks.
Neither action erases backups.

## Run a map

Use **Map → Import image**, choose a PNG, JPEG or binary P6 PPM, then choose
**New map**. The original stays untouched. The [image limits and conversions](../cmd/campaign/README.md#attach-artwork-to-a-new-map)
also apply in the GM window. For an existing, unlinked private map, **Replace
image** requires matching dimensions. Save any intended attachments before
using **Settings → Remove unused artwork**. That permanent operation can
remove imported files that were never attached.

- Use **Details** for map settings. Create pins and tokens in **Records**.
  Choose their map, position and linked record. **Move** previews a drag.
  Release commits the move. Escape cancels a pending gesture.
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
including mirrored and extra displays, even during setup.

1. In **Presenter**, check the display arrangement and choose **Start blank**.
2. Select a saved record or map with eligible public content. Choose **Stage
   saved selection**. Inspect **Next** for private text and baked-in map
   details. If anything is wrong, change the source and stage again.
3. Choose **I reviewed these pixels**, then **Publish Next**. The separate
   player process receives the approved image.
4. **Pause** holds Live. Prepare a new Next, review it and **Resume with Next**.
   **Continue current** discards Next. If a source edit makes Next stale,
   stage and review a fresh copy.
5. **Stop** blanks output. Loss of a trusted route, control or player can also
   stop output during Pause. Check the displays and start blank again. Reopening
   a campaign or reconnecting cannot restore a player picture.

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

Use the [pinned Blood wrapper](../scripts/blood). The build scripts put all
dependencies and outputs inside the checkout. Linux x86-64 and ARM64 target
headless work. Use an Apple Silicon Mac for the native windows and helper.
The Mac build uses an ad hoc signature for local use. It requires no
account key and has no Developer ID signature or notarization. The build
verifies the assembled app and its nested executables before replacing the
previous outputs. See [Apple's code signing note](https://developer.apple.com/library/archive/technotes/tn2206/_index.html).
The embedded manifest identifies the build. `build/release/manifest.json`
records the standalone binaries and the separately sealed app launcher.
Keep that manifest for each distribution. The [workflow](../.github/workflows/campaign.yml)
assigns a distinct number below 40000000 per run and attempt, shared by both platforms.
For a manual distribution, set `CGM_BUILD_NUMBER` to an unused decimal number
from 40000000 to 49999999 and reserve it against reuse. A local release without
an assigned number gets a source and compiler fingerprint in 50000000–99999999.
Those fingerprints can collide. Use assigned numbers for distribution.

```sh
scripts/test.sh pkg/presenter
scripts/build.sh dev
scripts/build.sh release
scripts/test.sh --smoke
```

The development build adds the [Debug CLI and lab owner](architecture/debug.md).
Keep them separate from release files. Choose a [focused process trial](../tests/native/README.md)
after both builds. On a Mac, `scripts/test.sh --trial gm` exercises the hidden
GM window. `scripts/test.sh --trial puzzle` checks the shipping helper and
headless player. `scripts/test.sh --trial gate-h` probes isolation. Use
`scripts/test.sh --integration` for the [full process suite](builds.md#reproduce-the-checks).
These use disposable campaigns. Keep the [Mac comparisons](../tests/native/mac-comparison.md)
until the results agree.
See [manual QA](../PROGRESS/log.md#deferred-and-manual-checks) before drawing
conclusions about physical output, power loss or performance.
