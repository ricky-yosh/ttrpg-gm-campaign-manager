# Campaign CLI

[Campaign GM](../../README.md)

Keep `campaign` beside `campaign-owner`. Use `campaign --help` for a local
reference. Add `--package PATH` for the commands the connected owner grants.
Add `--json` for a machine-readable result or error. Connected help and descriptions reflect the permissions on this
connection. Local descriptions are static. The owner checks each target,
field, reference and version again when it handles the request.

## Private map permissions

A normal local campaign gives one shared account access. Clients running
under that account can request fewer capabilities, but this choice does
not isolate them from other processes on the account. In restricted mode
a new ordinary connection can discover commands and launch the GM app.
Only inherited GM control can change this policy or delegate additional
access. Restricted mode survives restart. Delegations expire on revocation,
owner restart or a policy change. Keep the binding private.

### Issue and use a grant

1. In the private GM window, open **Settings → Manage CLI access**.
   Choose **Restrict access** and confirm. Existing ordinary connections
   close immediately. The GM connection stays open.
2. Enter a grant request, choose **Review grant**, check each operation,
   target, field and version, then choose **Grant access**. For example,
   this request permits inspection of one map's name across versions.

   ```json
   {"capabilities":["catalog","state.read","record.read","record.inspect"],"rules":[{"operation":"record.read","target":"map:gate","field":"name"},{"operation":"record.inspect","target":"map:gate","field":"name"}]}
   ```

3. The GM window gives the path of a private, one-use pipe. Read it within
   two minutes. Any process on this account can read the pipe first, so use
   a trusted machine. The example below uses a local shell variable with
   tracing off. Never export the variable or include a binding in command
   arguments, a saved request or a transcript.

   ```sh
   set +x
   IFS= read -r campaign_grant < "/path/shown/in/Settings"
   printf '%s\n' "$campaign_grant" | campaign --package "$package" \
     --proof-stdin --capability catalog --capability state.read \
     --capability record.read --capability record.inspect \
     record inspect '{"id":"map:gate","fields":["name"]}'
   unset campaign_grant
   ```

   Supply every granted capability exactly once. Reuse the binding only on
   the same package, campaign, owner and epoch. For `stdio`, the first
   private stdin line carries the complete binding. Send subsequent requests
   over that same connection when an upload must stay pinned for attachment.
4. Use **Refresh access** to check active caller IDs. Choose **Revoke** for
   the intended caller and confirm to disconnect it. **Restore shared access**
   ends all delegations and enables shared local access again.

For workspace layout alone, choose **Review workspace summary access…**
in restricted mode, then **Grant access**. Use the one-use pipe shown
in Settings within two minutes.

```sh
campaign --package "$package" --capability workspace.inspect \
  --proof-stdin workspace summary < "/path/shown/in/Settings"
```

The summary includes the workspace number, pane layout and destination
kinds. It excludes names, drafts and campaign content. Shared access and
ordinary data grants do not permit workspace inspection.

Use `record list '{"kind":"map"}'`, `record version '{"id":"map:gate"}'`
or `record inspect '{"id":"map:gate","fields":["name"]}'` for bounded
reads. Full snapshots, feeds, search and broad activity require complete
access. A narrow grant can read only its permitted fields and link targets.
`media metadata '{"id":"map:gate","version":"3"}'` returns the digest,
dimensions and byte length. Pixel reads and export require separate grants.
Give the record ID and version on each scoped upload or read.

Use connected `describe map.rename` or the corresponding action to find
its guarded JSON input. Each map, pin, token and fog edit has an independent
permission. An `edit` batch also needs the permission for each operation
it contains. Recalibration guards the map, its incoming-link collection
and each dependent. Undo and Redo need the corresponding history permission
and current authority over every affected operation, retained image,
reference and media source. A retry must preserve the exact request and
binding. Private edits never publish or change eligibility. See
scoped map access.

## Start an empty campaign

```sh
package="$PWD/Table.campaign"
campaign create "$package"
campaign --package "$package" types
```

`types` shows the campaign, epoch, revision and a count for each ordinary
record type, including empty types. Copy the displayed campaign and epoch
into `C` and `E` below. A restore changes the epoch.

```sh
C=your_campaign_id
E=your_epoch
campaign --package "$package" put npc:oak '{"name":"Oak","text":"Knows the ford"}' \
  --campaign "$C" --epoch "$E" --expect 0 --key add-oak
campaign --package "$package" list --type npc
campaign --package "$package" search ford
campaign --package "$package" get npc:oak
```

`list` and `search` show live IDs, versions and short labels from one authorized
snapshot. Search matches text, labels, IDs and links without regard to case.
Use `--type TYPE` to narrow either command. Use `get` for the complete record.

Authorized campaign editors can list, read and edit private puzzle setups
using `puzzlesetup:<slug>`. The body requires `name`, `packageId`, `packageVersion`,
`digest` and the zero-based `setting`. Copy the exact release from the
[lock](../../scripts/puzzles.lock.json). A trimmed name can use up to 128 UTF-8
bytes. Optional `clue` and `answer` can use up to 2,048 UTF-8 bytes each.
Search omits their contents. JSON Schema `maxLength` counts characters, so
check UTF-8 byte lengths separately for multibyte text. A setup cannot carry
public fields, links or live progress. The ordinary CLI cannot start a game,
stage a still or publish.

## Edit with version checks

`put` replaces the full body. Keep fields you want to preserve. Expect `0` only
for a never-used ID. Use the version from `get` for an existing or deleted ID.
For a rename alone, `npc update` preserves the other fields. In the fresh
campaign above Oak starts at version 1.

```sh
campaign --package "$package" npc update oak --name Willow \
  --campaign "$C" --epoch "$E" --expect 1 --key rename-oak
campaign --package "$package" get npc:oak
```

`put` and `delete` capture the versions of referenced records and affected
collections together. Use a fresh operation key for each new edit. On a
conflict, read the current records and reconcile first.

To inspect a deletion at version 2, save the complete guarded request without
submitting it. Submit the saved JSON with `edit` only when ready.

```sh
request=$(campaign --package "$package" delete npc:oak \
  --campaign "$C" --epoch "$E" --key remove-oak --expect 2 --prepare --json)
printf '%s\\n' "$request"
campaign --package "$package" edit "$request"
```

After an uncertain write, check `receipt remove-oak` in the original campaign
and epoch. For an exact retry, reuse the saved JSON unchanged. The owner
checks all guards and permissions at submission. A standalone `put` that
created a record with `--expect 0` and no other guards can also be repeated
unchanged. The owner checks the exact command, caller and epoch before
returning its receipt. A new key still conflicts with the existing record.
For edits with dependencies, retain the original prepared JSON.

## Offer a private record change

Use record proposals to leave
one change for later GM review. These commands require `record.propose`,
`state.read` and `record.read`. A proposal grants no direct editing rights.
Full local clients on this installation and OS account share one author.
A narrower client needs its original proof and the same running owner.

Try this after the rename above, before deleting Oak. The example assumes
version 2 and no links. Substitute the versions from a single snapshot.
Use a new key for each command.

```sh
offer=$(printf '{"campaign":"%s","epoch":"%s","key":"oak-offer","actor":"agent","target":"npc:oak","expected":{"npc:oak":"2"},"changes":{"text":"Knows the north ford"}}' "$C" "$E")
campaign --package "$package" proposal submit "$offer" --json
campaign --package "$package" proposal receipt oak-offer
campaign --package "$package" proposal get OFFER_ID
```

The receipt repeats the original result after a lost reply. Only `null`
confirms absence. Use `proposal get` with the returned offer ID for current
status. A GM can accept or reject on the trusted control channel.

Use `proposal replace JSON` for a fresh complete change against current
versions. Include the same target, `offer` and pending `version`. Omitted
fields keep their base values. Empty text or an empty ordered links list
clears that field. Notes can also change `session`. Submit affiliations as
one `affiliation` object with `npc`, `faction`, `kind` and `role`.

Guard the record, all old and new references and any affected
`links<id>` and `members:<faction-slug>` collections. Inspect the schema with
`describe proposal.submit`. To withdraw a pending version, use
`proposal withdraw JSON` with `campaign`, `epoch`, a fresh `key`, `offer`
and `version`. Pending and withdrawn proposals leave content unchanged.

## Attach artwork to a new map

```sh
campaign --package "$package" media import "North Gate.png" --json
```

The result gives the stored `digest`, `width`, `height` and byte `size`.
For the 384 × 256 PNG above, use its returned dimensions and digest to
create the map and export a separate PNG copy.

```sh
digest=the_64_character_digest_of_the_imported_png
body=$(printf '{"name":"North Gate","width":384,"height":256,"image":"%s"}' "$digest")
campaign --package "$package" put map:gate "$body" \
  --campaign "$C" --epoch "$E" --expect 0 --key add-gate
campaign --package "$package" media export "$digest" "North Gate.png"
```

- Import requires `media.write`. Choose a regular PNG, JPEG or canonical P6
  file up to 64 MiB, 4,096 pixels on either axis and 8,388,608 pixels in total.
  Static PNGs with up to 8 bits per sample retain their alpha. Import strips
  metadata and zeros the color at fully transparent pixels. JPEG keeps its
  stored orientation and converts locally to RGB8 P6. Canonical P6 bytes
  stay unchanged.
- Import stores private artwork. Unreferenced artwork can be collected after
  import. For an existing private map, check `describe map.replaceImage --json`
  and omit `hex` to use a previously uploaded digest.
- Export requires `state.read`. Choose a new filename outside campaign folders
  on a local filesystem that supports hard links. The CLI verifies the bytes
  and creates an owner-only file. PNG sources export losslessly as PNG.
  JPEG and P6 sources export as P6 PPM. Choose a `.png` suffix for a PNG
  import and `.ppm` for a JPEG or P6 import. Changing the filename does
  not convert the file. The JSON result reports the stored digest and exported file
  size. PNG results also include `"format":"png"`. Existing entries remain untouched.

A previously flattened P6 stays opaque.
To recover alpha, import the original PNG and explicitly replace each intended use.

Paths stay in the CLI. Each command transfers all parts on one connection.
For raw JSON-RPC, use one
`campaign --package "$package" stdio` connection for the whole transfer.

## Edit private map art

Use connected `--help` and `describe layer.create --json` to check the
available operations, schemas and required grants. Each command accepts
the same guarded JSON as its RPC method. Read only authorized targets with
`record list`, `record inspect` and `record version`. Keep the original
versions while preparing the edit. The owner checks each target and
dependency again at submission.

For example, start with a fresh 256 × 128 map `map:mill` at version 1 and
no layer stack. Use your campaign and epoch from `hello`. This example
assumes no other writes and a drawing up to 248 × 120 pixels. Substitute
versions from your receipts when they differ.

```sh
base=$(printf '"campaign":"%s","epoch":"%s"' "$C" "$E")
campaign --package "$package" source import \
  "{$base,"'"key":"scan","id":"source:red","expected":{"source:red":"0"}}' "Red.png"

campaign --package "$package" layer create \
  "{$base,"'"key":"mill","map":"map:mill","id":"layer:mill","name":"Watermill","kind":"artwork","expected":{"map:mill":"1","stack:mill":"0","layer:mill":"0"}}'

campaign --package "$package" placement place \
  "{$base,"'"key":"place","map":"map:mill","id":"placement:red","parent":"layer:mill","source":"source:red","x":8,"y":8,"expected":{"map:mill":"1","stack:mill":"3","layer:mill":"3","source:red":"2","placement:red":"0"}}'
```

- `source import JSON FILE` and `source reimport JSON FILE` read the file
  locally and add its digest and dimensions. Omit these three fields from
  the JSON. Import requires an addressed upload grant for the new ID at
  version `0`. Reimport also names the previous ID in `source` and guards
  its exact version. Existing copies keep the old drawing until an explicit
  `placement adopt`. The CLI uploads and admits the new version on one
  connection. For direct RPC, keep all parts and admission on a single
  `stdio` connection. A prior `media import` has already disconnected.
- The stack ID shares the map suffix. `stack:mill` lists the front row first.
  Omit `parent` to insert at the root and `after` to insert at the front.
  Guard both paths, the insertion sibling, carried layers and all affected
  placements and sources. Use whole map pixels from the top left for
  placement coordinates. Hiding or locking a row changes the private editor.
- `terrain paint JSON` takes a visible, unlocked terrain leaf and an admitted
  texture. `terrain erase JSON` omits `source`. Both require media write
  and access to retained textures. Supply ordered points in 1/256 map
  pixels, a diameter of 1–512 whole pixels and softness of 0–100 percent.
  Guard the map, stack, path, texture versions and each footprint tile,
  including empty space. Use the version of a cleared tile and `0` only
  for one never painted. See stroke limits.
- After a lost response use `receipt KEY` before retrying the identical
  request in its original campaign and epoch. Keep the same file for a
  file-based retry. `undo KEY` takes a fresh key. `redo` targets that Undo
  key. Both require the original rights, their own history permission and a
  running owner that still retains the change. Undo also needs the paired
  layer or placement action on each affected row. For example, reversing
  `layer lock` requires `layer.unlock` as well as `layer.lock`. Reversing a
  placement or duplicate requires `placement.detach`, and restoring a
  detached drawing requires `placement.place`.

Only the GM can clear art for the player display. These commands never publish.
