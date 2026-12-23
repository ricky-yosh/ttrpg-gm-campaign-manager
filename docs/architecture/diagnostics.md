# What can a GM safely copy into an issue?

[Architecture](README.md) · **CLI first, GUI Copy later. Both unverified.** Require offline preview of one local failure through the regular CLI even with the owner down. The GM decides whether to share it. No automatic upload, issue creation or clipboard write.

## Record only what support needs

Record operational failures such as open, save or recovery. Skip routine edits. Construct a versioned record at the failure site from bounded build metadata and closed codes. Allow only the emitting build ID, OS family and major, architecture, operation, phase, [stable error kind](rpc.md#error-identity) and outcome. Distinguish confirmed rollback from an unknown outcome. Keep a coarse time and fresh random incident reference local for selection.

Never accept free text, raw errors, paths, arguments, SQL, RPC payloads, keys, user or campaign IDs, names, notes, unpublished material, maps, frames, dumps or screenshots. Apply [exclusions](https://github.com/OWASP/CheatSheetSeries/blob/4d7a5dbd3868a5b3155194461b2a421e5ce69d1f/cheatsheets/Logging_Cheat_Sheet.md?plain=1#L182-L211) before any diagnostic sink. [Activity and receipts](history.md) answer edit questions. [Generated test traces](presenter-checks.md#actions-and-oracle) reproduce tests. Neither supplies log data.

## Bound the local log

Use private, persistent app state for the [GM account](owner.md#lifetime-and-authority), outside packages and temporary runtime files. Coordinate rotation across owners. Expose only complete records. Omit torn, corrupt or unsupported records from listings and reports. Flag detectable gaps without copying rejected fields. [Logging failure](https://github.com/OWASP/CheatSheetSeries/blob/4d7a5dbd3868a5b3155194461b2a421e5ce69d1f/cheatsheets/Logging_Cheat_Sheet.md?plain=1#L233-L259) must never change a save result or delay player safety actions. A crash can lose the last event. Absence cannot establish a crash cause.

Whether to enable failure recording by default [remains open](../research/debug-and-diagnostics.md#what-should-a-gm-share). The proposal captures minimal failures to explain the first incident. Even these records reveal operation and platform details to someone with account access. Run the recording checks with capture enabled and record that setting.

**Trial limits, open to measurement.** Try the newest 32 failures of at most 1 KiB each, plus one bounded write in progress. Evict oldest first. Omit records older than seven days and prune on owner start or write. Inactive files can remain until then. [Size and count rotation](https://github.com/python/cpython/blob/0a7b594a249cfdc23d17544d2faea0ee1c84b37b/Doc/library/logging.handlers.rst?plain=1#L320-L335) bounds bursts even on one day.

## Offline export

These read-only commands are illustrative. `campaign diagnostics list` shows local references and safe summaries. `campaign diagnostics export REF` revalidates the selected record against its closed schema and prints the entire issue text to stdout. No package, owner, network or Debug required. Never substitute another incident. Validate before listing or exporting. Allow only known fields, versions and codes. Never echo unknown input, incident references or times in issue text. Use the original emitter’s metadata. A missing, expired, invalid or unsupported selection yields a safe nonzero error. In machine mode return the same text inside JSON.

### Example GitHub issue text with fictional values

```text
Campaign GM build 104 on macOS 15 (arm64)

The save failed before commit with `storage.write_failed`. The edit rolled back.

- Steps to reproduce (omit private details)
- Expected result
- Observed result
```

## Later GM window

In the native Blood GUI, preview the same frozen text in **Copy Diagnostics**. Cancel writes nothing. Explicit Copy writes exactly the preview, even after rotation. Keep previews and errors on a confirmed GM display and hide them if routing becomes uncertain. Copy never stages or publishes. Check the [window and physical output](diagnostic-checks.md#copy-in-the-gm-window) separately from CLI qualification.

Next → [Report checks](diagnostic-checks.md#offline-report) · [Matrix](matrix.md#debug-and-diagnostics) · [Options and sources](../research/debug-and-diagnostics.md)
