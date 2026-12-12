# How does an agent discover and commit an edit?

[Architecture](README.md) · **Proposed.** Use one typed method catalog for Blood handlers, CLI help, machine-readable schemas and Rune clients. Keep presentation control off the agent surface.

## Wire contract

Use bounded newline-delimited UTF-8 [JSON-RPC 2.0](https://www.jsonrpc.org/specification) on the private local socket. A stdio bridge forwards to that same owner. Reserve stdout for JSON in machine mode, diagnostics for stderr. Compared with [macOS XPC](https://developer.apple.com/documentation/xpc), this keeps Linux contract tests and agent inspection simple. It costs explicit framing, peer validation and backpressure handling.

JSON-RPC defines correlation and errors. It supplies neither application types nor reliable delivery. Negotiate contract major, minor, campaign ID, epoch and capabilities in `hello`. Reject incompatible majors before access. Add optional result fields within a major, reject unknown command fields and unsupported capabilities. Publish parameter/result/error schemas using [JSON Schema 2020-12](https://json-schema.org/draft/2020-12). Validate both ends. Use strings for opaque IDs and canonical decimal strings for counters.

## Example exchange, illustrative only

1. `campaign --help` lists verbs. `campaign describe npc.update --json` returns version, required guards, schema, example, authority, side effects and errors. `campaign npc get n7 --json` against the selected package returns version 4 at head 20.
2. `campaign npc update n7 --expect 4 --name Willow --key k9 --json` sends the following on a session already bound to campaign c1 and epoch e1.

```json
{"jsonrpc":"2.0","id":"q1","method":"npc.update","params":{"campaign":"c1","epoch":"e1","key":"k9","expected":{"n7":"4"},"patch":{"id":"n7","name":"Willow"}}}
```

3. Result for q1 contains `{ "key":"k9", "revision":"21", "versions":{"n7":"5"} }`. The subscribed GM receives `{"jsonrpc":"2.0","method":"state.changed","params":{"epoch":"e1","revision":"21"}}` without a request ID. Arrival relative to the CLI reply is unspecified.

A request ID correlates one exchange. The operation key survives retries. Require request IDs for writes, ignore mutation notifications and reject batch envelopes in this profile. Use one domain command for atomic groups. Standard parse, invalid params and unknown method errors stay distinct. Specify application error data with stable kind, current versions and retry guidance (conflict → reconcile, busy → reattach, ambiguous → query receipt, forbidden → stop). Exit zero for success, nonzero with structured error otherwise. Never expose arbitrary SQL or an agent publication verb.

Next → [Observe revision 21](sync.md) · [Commit semantics](save.md)
