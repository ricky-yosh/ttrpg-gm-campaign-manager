# What can a GM safely copy into an issue?

[Architecture](README.md) · **Offline reports in the regular CLI and native Settings.** The GM chooses whether to record and share a failure. The [CLI](../../cmd/campaign/run.blood) can read reports with the campaign closed. Previewing a report never opens an issue, uploads it or writes to the clipboard.

## Record only what support needs

Report `rolled_back` only after a successful database rollback. An unknown commit needs receipt recovery. [Remove unused artwork](history.md#old-map-images) can delete files before the directory flush fails. Its `storage.write_failed` incident uses `artwork / cleanup / unconfirmed`. Settings and the issue text both warn that some artwork may already be gone. [Exercise both outcomes](diagnostic-checks.md#offline-report) without retrying removal.

Record operational failures such as open, save or recovery. Skip routine edits. Construct a versioned record at the failure site from bounded build metadata and closed codes. Allow only the emitting build ID, OS family and major, architecture, operation, phase, [stable error kind](rpc.md#error-identity) and outcome. Distinguish confirmed rollback from an unknown outcome. Keep a coarse time and fresh random incident reference local for selection.

The [release builder](../../scripts/build.sh) stamps the [build number](../builds.md#build-numbers) into a private source copy and the release manifest. Direct development builds use 1. Export preserves the emitter’s number across upgrades. Source revisions and file hashes stay in the manifest.

Never accept free text, raw errors, paths, arguments, SQL, RPC payloads, keys, user or campaign IDs, names, notes, unpublished material, maps, frames, dumps or screenshots. Apply [exclusions](https://github.com/OWASP/CheatSheetSeries/blob/4d7a5dbd3868a5b3155194461b2a421e5ce69d1f/cheatsheets/Logging_Cheat_Sheet.md?plain=1#L182-L211) before any diagnostic sink. [Activity and receipts](history.md) answer edit questions. [Generated test traces](presenter-checks.md#actions-and-oracle) reproduce tests. Neither supplies log data.

## Bound the local log

Use private, persistent app state for the [GM account](owner.md#lifetime-and-authority), outside packages and temporary runtime files. Coordinate rotation across owners. Expose only complete records. Omit torn, corrupt or unsupported records from listings and reports. Flag detectable gaps without copying rejected fields. [Logging failure](https://github.com/OWASP/CheatSheetSeries/blob/4d7a5dbd3868a5b3155194461b2a421e5ce69d1f/cheatsheets/Logging_Cheat_Sheet.md?plain=1#L233-L259) must never change a save result or delay player safety actions. A crash can lose the last event. Absence cannot establish a crash cause.

The beta starts with recording **off**. In Settings, open **Copy Diagnostics** and toggle local recording. This [private preference](../../pkg/diagnostics/recording.blood) covers owners for the same account. An explicit `CGM_DIAGNOSTICS=1` on the owner process enables recording for that launch. Other explicit values disable it. The preference control is read-only during an override. The [long-term default](../research/debug-and-diagnostics.md#what-should-a-gm-share) remains open. Even minimal reports reveal operation and platform details to someone with account access.

**Trial limits, open to measurement.** Try the newest 32 failures of at most 1 KiB each, plus one bounded write in progress. Evict oldest first. Omit records older than seven days and prune on owner start or write. Inactive files can remain until then. [Size and count rotation](https://github.com/python/cpython/blob/0a7b594a249cfdc23d17544d2faea0ee1c84b37b/Doc/library/logging.handlers.rst?plain=1#L320-L335) bounds bursts even on one day.

## Offline export

`campaign diagnostics list` shows local references and safe summaries. `campaign diagnostics export REF` revalidates one record against its closed schema and prints the complete issue text. Append `--json` to obtain the same text inside JSON. Neither command needs a package, owner, network or Debug. Missing, expired, invalid and unsupported selections give safe nonzero errors. Reports omit selection references and times. They use the original emitter’s metadata. See the [media denial and owner-down check](../../tests/native/mac_incident.blood).

### Example GitHub issue text with fictional values

```text
Campaign GM build 40000001 on macOS 15 (arm64)

Operation `save`, phase `before_commit`, error `storage.write_failed`. The edit rolled back.

- Steps to reproduce (omit private details)
- Expected result
- Observed result
```

## Later GM window

The [GM implementation](../../pkg/gmactivity/reports.blood) exists. [Q49](matrix.md#q49) defers clipboard and display qualification.

In the native Blood GUI, preview the same frozen text in **Copy Diagnostics**. Cancel writes nothing. Explicit Copy writes exactly the preview, even after rotation. Keep previews and errors on a confirmed GM display and hide them if routing becomes uncertain. Copy never stages or publishes. Check the [window and physical output](diagnostic-checks.md#copy-in-the-gm-window) separately from CLI qualification.

Next → [Report checks](diagnostic-checks.md#offline-report) · [Matrix](matrix.md#debug-and-diagnostics) · [Options and sources](../research/debug-and-diagnostics.md)
