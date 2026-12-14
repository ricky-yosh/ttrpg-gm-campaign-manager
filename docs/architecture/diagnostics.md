# What can a GM safely copy into an issue?

[Architecture](README.md) · **Proposed, unverified.** The regular CLI can export one local failure while the owner is down. The GM decides whether to share it. No automatic upload, issue creation or clipboard write.

## Record only what support needs

Record operational failures such as open, save or recovery. Skip routine edits. Construct a versioned record at the failure site from bounded build metadata and closed codes. Allow only the emitting build ID, OS family and major, architecture, operation, phase, [stable error kind](rpc.md#error-identity) and outcome. Distinguish confirmed rollback from an unknown outcome. Keep a coarse time and fresh random incident reference local for selection.

Never accept free text, raw errors, paths, arguments, SQL, RPC payloads, keys, user or campaign IDs, names, notes, unpublished material, maps, frames, dumps or screenshots. Apply [exclusions](https://github.com/OWASP/CheatSheetSeries/blob/4d7a5dbd3868a5b3155194461b2a421e5ce69d1f/cheatsheets/Logging_Cheat_Sheet.md?plain=1#L182-L211) before any diagnostic sink. [Activity and receipts](history.md) answer edit questions. [Tear traces](tear.md#actions-and-oracle) reproduce tests. Neither supplies log data.

## Bound the local log

Use private, persistent app state for the [GM account](owner.md#lifetime-and-authority), outside packages and temporary runtime files. Coordinate rotation across owners. Expose only complete records. Skip partial writes and flag detectable gaps. [Logging failure](https://github.com/OWASP/CheatSheetSeries/blob/4d7a5dbd3868a5b3155194461b2a421e5ce69d1f/cheatsheets/Logging_Cheat_Sheet.md?plain=1#L233-L259) must never change a save result or delay player safety actions. A crash can lose the last event. Absence cannot establish a crash cause.

**Trial limits, open to measurement.** Try the newest 32 failures of at most 1 KiB each, plus one bounded write in progress. Evict oldest first. Omit records older than seven days and prune on owner start or write. Inactive files can remain until then. [Size and count rotation](https://github.com/python/cpython/blob/0a7b594a249cfdc23d17544d2faea0ee1c84b37b/Doc/library/logging.handlers.rst?plain=1#L320-L335) bounds bursts even on one day.

## Offline export

Illustrative `campaign diagnostics list` shows local references and summaries. `campaign diagnostics export REF` revalidates the selected record against its closed schema and prints the entire issue text to stdout. No package, owner, network or Debug required. Never substitute another incident. A missing, expired or invalid selection yields a safe nonzero error. In machine mode return the same text inside JSON.

### Example GitHub issue text with fictional values

```text
Campaign GM build 104 on macOS 15 (arm64)

The save failed before commit with `storage.write_failed`. The edit rolled back.

- Steps to reproduce (omit private details)
- Expected result
- Observed result
```

## Later GM window

When Rune is available, preview the same frozen text in **Copy Diagnostics**. Check that explicit Copy writes exactly the preview even if logs rotate. In a separate trial, cancel with a seeded clipboard and require it unchanged. Repeat the [physical privacy check](display.md) during both actions. The CLI can qualify independently.

Next → [Report checks](diagnostic-checks.md#offline-report) · [Matrix](matrix.md#debug-and-diagnostics) · [Options and sources](../research/debug-and-diagnostics.md)
