# How does an agent discover and commit an edit?

[Architecture](README.md) · **JSON-RPC is the accepted default.** Ordinary CLI and Blood GUI data requests share the same owner, including reconnects. A [typed catalog](../../pkg/catalog) supplies discovery and machine schemas. See [CLI examples](../../cmd/campaign/README.md) and [framing checks](service-checks.md). [Binary alternatives](../research/codec-wire.md) remain research.

## Wire contract

**Beta framing, limits under evaluation.** The [private local socket](../../pkg/ipc/stream.blood) carries bounded LF-delimited UTF-8 JSON-RPC 2.0. A stdio bridge forwards to that same owner. In machine mode put the JSON result or structured error on stdout, including requested [diagnostics exports](diagnostics.md#offline-export). Send only ancillary messages to stderr.

The [Language Server Protocol](https://github.com/microsoft/language-server-protocol/blob/gh-pages/_specifications/lsp/3.17/specification.md) documents a typed JSON-RPC 2.0 profile with Content-Length framing. Trial one compact object per line for script inspection on both platforms. Escape embedded newlines, reject oversized frames before parsing and move large media through bounded chunks. Reject duplicate field names after unescaping at every nesting level. [RFC 8259 §4](https://www.rfc-editor.org/rfc/rfc8259.html#section-4) describes inconsistent parser behavior. Bound depth and collection sizes before dispatch.

[JSON-RPC 2.0](https://www.jsonrpc.org/specification#response_object) defines correlation and errors. It supplies neither application types nor reliable delivery. After the [peer check](owner.md#lifetime-and-authority), negotiate contract major, minor, campaign ID, epoch and capabilities in `hello`. Reject incompatible majors and wrong package or epoch bindings before data access. A stale *cursor* on a correctly bound session follows [watch recovery](sync.md#subscribe-without-a-gap). Within a major, tolerate optional result fields, reject unknown command fields and require negotiated capabilities. Publish parameter/result/error schemas using [JSON Schema 2020-12](https://github.com/json-schema-org/json-schema-spec/blob/2020-12/schema.json). Validate both ends. Use strings for opaque IDs, canonical decimal strings for revisions and versions, and bounded integers for page sizes and counts.

## Catalog boundaries

Gate discovery and dispatch on negotiated capabilities and current authority. Specify guards, limits, side effects and error outcomes in the catalog. Recheck access before returning [receipts](save.md#commit-protocol), including on exact retry. Distinguish confirmed absence from an unavailable owner. Neither an operation key nor a claimed role or actor grants authority.

A [history query](audit.md) alone grants no access to raw changes, subscriptions, snapshots, global head or writes. Raw catch-up requires authorization for every included historical and current value. Deny incomplete authority before disclosure. Filtering out a revision would break the cursor contract.

### Trusted GM calls

The [inherited GM control channel](owner.md#lifetime-and-authority) uses the same bounded JSON-RPC framing with a [separate method list](../../pkg/runtime/policy.blood). Only that channel carries [Presenter controls](presenter.md#serialized-transitions), [puzzle controls](puzzles.md#private-play), [Settings clears](history.md#settings--campaign--history) and proposed structural confirmations. Check its trusted GM instance, owner nonce, package and epoch on every call. Bind interactive requests to the current [private host lifetime](windows.md#window-lifetime-and-restart). Neither a reported window ID nor focus proves trust. Ordinary discovery omits these methods and direct requests fail even from campaign editors. Neither a role field nor a data reconnect upgrades a caller. Player acknowledgements grant no campaign access.

**Target additions.** Order [deliberate Blank](presenter.md#serialized-transitions) and other presentation decisions on the trusted channel. Bind each to its generation and a monotonic control sequence. Retry the same decision with the same identity. Reject stale or conflicting reuse without effects. A Blank fences earlier work, including delayed Stage, approval and publication. Never accept a duplicate as a new Blank. An ambiguous fence stops output. JSON-RPC reply IDs alone cannot provide this guarantee.

Bind [Live Play](live-delivery.md) controls and portrait choices to the trusted path. Validate current data authority separately for durable releases. Bound and order samples independently of journal traffic. Authorize neither a player nor an ordinary editor to begin, advance or end a public gesture. Never let a control payload nominate private pixels. Check [direct denials](live-checks.md#ordering-and-loss) before widening the catalog.

The ordinary [setup record](../../cmd/campaign/README.md#start-an-empty-campaign) uses the regular read, write and history grants. A full editor can read its private values. Setup discovery and edits grant no control methods. Start checks the campaign-local setup version and exact installed release. Press and Stage bind to the active game and turn. Finish names the active session.

### Private editing access

**Accepted, pending.** The current [catalog](../../pkg/catalog/catalog.blood)
checks method grants. A complete local `state.read` grant covers current
private records, including material that cannot be shown to players.
It grants no access to the proposal store. A declared actor, a shared
history field and a public label confer no permissions.

For [link previews](link-previews.md#resolve-against-one-committed-state) and
[ordinary proposals](record-proposals.md#who-may-act), derive effective access
from the bound connection and the owner's current policy. Require each
method's grants. For narrower access, require a versioned owner policy
covering the operation, campaign, target, each field and referenced endpoint.
Intersect with the recorded policy for retained values. Omit inaccessible
optional context. Refuse a comparison or mutation if any required permission
is missing or unverifiable. Never hand a partial reader a raw watch or row
to filter locally. Revoke cached views, pages and reviews on scope change.
The [local account boundary](owner.md#lifetime-and-authority) still applies.

Reserve review decisions for the inherited GM channel with matching live
GM data authority. Bind both connections to the same trusted GM client, owner and epoch.
An ordinary writer may still submit a direct guarded edit. It cannot mark
an offer accepted. Never route proposals through structural Apply.

Use [operation-specific access](map-access.md) on the ordinary data path
for private layers, paint, assets, map edits and their reversals. Apply
the same policy to GM data calls. Keep artwork **eligibility** on trusted
GM control with current data rights. Ordinary membership, label,
`publicImage`, digest, receipt and history writes can confer no clearance.
Test [each command](map-access.md#scoped-map-checks) including grouped edits.

## Proposed map tools

Describe the [site, asset search and proposal](map-tools.md) schemas in ordinary CLI help and machine discovery under their own capabilities. Map and CLI send the same typed intents. A proposal returns a private review reference and authorized effects, never a commit receipt. Check access on read, replacement and discard. Reject invented part IDs, arbitrary file paths, unbounded areas and raw record patches.

Reserve structural [Apply and reversal](map-apply.md#apply-once) for GM confirmation under the proposal. Deny them on the ordinary socket, even with a valid plan ID. The regular CLI keeps its [direct live edits](map-edits.md). No Debug, puzzle or Presenter access follows from authoring.

## Private image replacement

The [distribution failure trial](diagnostic-checks.md#offline-report) uses the ordinary [`map.replaceImage` operation](../../pkg/catalog/writes.blood). Require the [specific replacement rights](map-access.md), including media-write and state read/write authority, map ID, expected image digest, new bounded content or a prior upload with matching digest, and the usual [key and version guards](save.md#commit-protocol). Check inside the transaction that the map is still private and unlinked, with identical dimensions, unchanged calibration and no dependent parts, registration or patches. Only the image reference changes. Return the normal receipt on success. Require reviewed Apply for structural changes.

Once layers are supported, reject ordinary replacement under a dependent
stack. Preserve the existing path on independent flat maps. A replacement
can never retarget another use of the old digest. Verify [source format](source-art.md), exact version, use rights and digest independently.

## Local CLI boundaries

List [diagnostics](diagnostics.md#offline-export) in ordinary help as a read-only local command. It must work without `hello` or a campaign. Expose no log reader through campaign RPC. Keep [Debug setup](debug.md) out of regular help, schemas and dispatch.

## History discovery

List `history` in authenticated GM CLI help. `campaign --package "$package" describe history.query --json` exposes the [canonical query contract](audit.md#one-method) as a read-only catalog entry with authority, parameter and result schemas, limits and failure outcomes. Never advertise it on the player surface.

## Example exchange, illustrative only

Use a disposable [CLI fixture](../../cmd/campaign/README.md#edit-with-version-checks). Substitute its actual identifiers and versions for the sample values.

1. `campaign --help` and `campaign describe npc.update --json` give the static reference. Add `--package "$package"` to discover authorized methods and their versions, guards, schemas, examples, authority, effects and errors. For this example `campaign --package "$package" head --json` gives campaign c1, epoch e1, revision 20 and cutoff 0. `campaign --package "$package" npc get n7 --json` gives row `npc:n7` at version 4.
2. `campaign --package "$package" npc update n7 --campaign c1 --epoch e1 --expect 4 --name Willow --key k9 --json` sends the following [guarded rename](../../pkg/catalog/catalog.blood) on the bound session.

```json
{"jsonrpc":"2.0","id":"q1","method":"npc.update","params":{"campaign":"c1","epoch":"e1","key":"k9","expected":{"npc:n7":"4"},"patch":{"id":"npc:n7","name":"Willow"}}}
```

3. The [commit](../../pkg/engine/commit.blood) assigns revision 21 to the changed row. The result for q1 includes `{"key":"k9","revision":"21","versions":{"npc:n7":"21"}}` and an `undoable` flag. The subscribed GM receives a [hint](../../pkg/runtime/transport.blood) without a request ID, `{"jsonrpc":"2.0","method":"state.changed","params":{"campaign":"c1","epoch":"e1","revision":"21","cutoff":"0"}}`. Arrival relative to the CLI reply is unspecified.

A request ID correlates one exchange. The operation key survives retries. Require request IDs for writes, ignore mutation notifications and reject batch envelopes in this profile. Use one domain command for atomic groups. Never expose arbitrary SQL or an agent publication verb.

## Error identity

Keep standard parse, invalid params and unknown method errors distinct. Use the application `error.data.kind` as the stable error ID across RPC, CLI, GM messages and [reports](diagnostics.md). Keep kinds in a versioned catalog. Never repurpose one or derive it from localized prose. Only explicitly approved codes may enter a report. [PostgreSQL error codes](https://github.com/postgres/postgres/blob/b4f18db9746cd74f859bec90f823c18dda8a7063/doc/src/sgml/errcodes.sgml#L12-L21) illustrate the benefit. A local incident reference selects one occurrence. Neither identifier authorizes access or replaces a receipt.

Return permitted current versions and retry guidance to the caller (conflict → reconcile, busy → reattach, ambiguous → query receipt, forbidden → stop). Exit zero for success, nonzero with structured error otherwise.

Next → [Observe revision 21](sync.md) · [Commit semantics](save.md) · [Read-only history](audit.md) · [Service checks](service-checks.md) · [Codec research](../research/rpc-codecs.md)
