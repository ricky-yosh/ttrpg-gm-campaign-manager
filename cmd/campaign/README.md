# Campaign CLI

[Campaign GM](../../README.md) · [RPC and permissions](../../docs/architecture/rpc.md)

Keep `campaign` beside `campaign-owner`. Use `campaign --help` for a local
reference. Add `--package PATH` for the commands the connected owner grants.
Add `--json` for a machine-readable result or error. Current help groups
some methods under representative grants. Verify individual methods with
connected discovery. See [current gaps](../../docs/audit/maps.md#where-access-can-leak).

**Target only.** [Scoped map access](../../docs/architecture/map-access.md)
includes private layers, paint and each authorized inverse. These new
commands are pending. Never use broad grants to emulate limited access.
An ordinary editor cannot publish, direct public gestures or approve a
structural change.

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

Authorized campaign editors can list, read and edit [private puzzle setups](../../docs/architecture/puzzles.md#private-play)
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
checks all guards and permissions at submission.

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

A [previously flattened P6](../../docs/architecture/source-art.md) stays opaque.
To recover alpha, import the original PNG and explicitly replace each intended use.

Paths stay in the CLI. Each command transfers all parts on one connection.
For raw [JSON-RPC](../../docs/architecture/rpc.md), use one
`campaign --package "$package" stdio` connection for the whole transfer.
