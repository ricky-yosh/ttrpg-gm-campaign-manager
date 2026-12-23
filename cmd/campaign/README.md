# Campaign CLI

[Campaign GM](../../README.md) · [RPC and permissions](../../docs/architecture/rpc.md)

Keep `campaign` beside `campaign-owner`. Use `campaign --help` for the local
reference. Add `--package PATH` to see the commands the connected owner grants.

## Import map artwork

```sh
package="$PWD/Table.campaign"
campaign --package "$package" media import "North Gate.png" --json
```

The result contains the image `digest`, `width`, `height` and stored byte
`size`. Use the digest as the `image` of a map with matching dimensions.
Import stores private artwork. Creating or updating a map takes a separate
guarded edit. Unreferenced artwork can be collected after the command exits.

- Import requires `media.write`. Choose a regular PNG, JPEG or canonical
  binary P6 PPM file up to 64 MiB. Each axis is limited to 4,096 pixels,
  and the whole image to 8,388,608 pixels.
- PNG transparency is composited onto white. JPEG uses the stored pixel
  orientation. Both are converted locally to RGB8 P6. A canonical P6 keeps
  its exact bytes.
- Run `campaign --package "$package" describe map.replaceImage --json`
  for the guards on replacing private map artwork. Omit `hex` when using
  an uploaded digest.

## Export a copy

```sh
campaign --package "$package" media export "$digest" "North Gate.ppm"
```

Set `digest` to the 64 lowercase hexadecimal characters returned by import.
Export requires `state.read`. Choose a new filename outside campaign folders
on a local filesystem that supports hard links. The CLI verifies the stored
bytes, then creates an owner-only P6 PPM. Existing files, directories and
symlinks are left in place.

File paths stay in the CLI. Each command transfers the bytes on one owner
connection. For a custom client using [JSON-RPC](../../docs/architecture/rpc.md),
keep all parts on one `campaign --package "$package" stdio` connection.
