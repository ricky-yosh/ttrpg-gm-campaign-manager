# Can the owner change codecs without changing the contract?

[Codec research](rpc-codecs.md) · **Experiment only, unverified.** Vary the private CLI/GM data socket. Keep the [owner and authority](../architecture/owner.md#lifetime-and-authority), trusted Presenter channel, player delivery, package, journal and receipt formats fixed.

## Negotiate once per connection

After peer checks, use the proposed bounded JSON/LF `hello` for all arms. Check identity, epoch, contract major, minor and capabilities first. Offer optional profiles through capabilities. No selection means J. An incompatible major, required but unsupported feature or unoffered selection fails before access. Wait for the complete JSON response before switching either direction. Never sniff, pipeline across the switch or retry a bad frame as another format.

| Profile | After hello |
| --- | --- |
| J | [JSON-RPC default with proposed LF framing](../architecture/rpc.md#wire-contract) |
| F · framing control | One kind byte (0 JSON) and a four-byte big-endian unsigned payload length, then one compact JSON object without LF |
| S · selective v1 | F with kind 1 (CBOR) required only for owner → GM snapshot parts of `state.watch`, including [continuation results](../architecture/sync.md#large-replies). Check direction, request, part and fixed head before accepting. |
| C · CBOR v1 | Same five-byte header, kind 1 throughout. Encode the same envelope fields, including `jsonrpc`, as data. This is a private protocol derived from [JSON-RPC](https://www.jsonrpc.org/specification), which specifies JSON. |

Use the same typed values, text keys, decimal revision strings and bounded integers. For this corpus use definite-length [CBOR](https://www.rfc-editor.org/rfc/rfc8949.html#section-3.1) with shortest integer and length forms. Exclude floats, byte strings, tags and key dictionaries. Keep receipt identity over the [canonical command](../architecture/save.md#commit-protocol) regardless of map order, RPC ID or framing. Keep stdio JSON and [machine output](../architecture/rpc.md#wire-contract) stable. Results, requested diagnostic previews and structured errors go to stdout. Only ancillary messages go to stderr. Exit zero only on success.

## Challenge both endpoints

Extend [J2-S.1–5](../architecture/service-checks.md) on synthetic connections before timing. The experiment below uses smaller trial limits. For the beta’s frame size, paging and deadline, use [Large replies](../architecture/sync.md#large-replies).

- **Mixed versions.** Cross old/new clients and owners. Drop a committed C write’s reply, reconnect with J and reconcile by key. An explicit test retry with that key, command and a new RPC ID must return the original receipt without a second effect or event. Repeat after acknowledged success. Accept optional result fields within a major. Reject unknown command fields, changed retries, revoked reads and unauthorized controls.
- **Limits.** Try 64 KiB per whole frame, depth 32, 4,096 items per frame and 32 MiB per assembled response as trial ceilings. Bound buffering, declared counts and read time before allocating. Test split reads, coalesced frames, cap ±1, truncated or stalled streams, wrong kind, extra items and missing or crossed parts. Close unsafe streams, discard incomplete units and [recover from the installed cursor](../architecture/sync.md#subscribe-without-a-gap).
- **Meaning.** Check for duplicate member names after [JSON unescaping](https://www.rfc-editor.org/rfc/rfc8259.html#section-8.3) and separately for duplicate decoded [CBOR map keys](https://www.rfc-editor.org/rfc/rfc8949.html#section-5.6) before map insertion. Reject malformed UTF-8, forbidden types, overflow and noncanonical guards before dispatch. Distinguish parse, invalid request/batch, unknown method and invalid params. A write notification gets no reply. No rejected frame may mutate state, advance a cursor or reveal private data.

## Inspect without collecting campaign traffic

Use a dev-only offline decoder on bounded synthetic captures. Show profile, frame offset, [diagnostic notation](https://www.rfc-editor.org/rfc/rfc8949.html#section-8) and typed differences against JSON. Include damaged fixtures. [Exclude](../architecture/diagnostic-checks.md#release-boundary) the inspector, capture and replay hooks from distribution. Any adopted wire decoder still enforces the same limits. Seed private canaries in malformed inputs and verify [production diagnostics](../architecture/diagnostics.md) contain only allowlisted metadata and stable error kinds, never payloads, parser excerpts, dumps or paths.

Next → [Byte probe](codec-bytes.md) · [Session replay](session-replay.md)
