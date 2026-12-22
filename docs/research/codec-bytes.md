# How much does framing change the byte count?

[Codec research](rpc-codecs.md) · **Linux proxy, bytes only.** In a [synthetic reconnect](session-replay.md), C saved 120 bytes on the two-move journal. S cost four extra bytes there. On a forced snapshot, S and C each saved 19,255 bytes over J (0.30%). Most of the payload was unchanged UTF-8 text.

| Illustrative traffic | J · JSON + LF | F · JSON + 5 | C · CBOR + 5 | S · selective + 5 |
| --- | ---: | ---: | ---: | ---: |
| [Example edit q1](../architecture/rpc.md#example-exchange-illustrative-only) | 159 | 163 | 118 | 163 |
| Guarded pin move | 179 | 183 | 129 | 183 |
| Revision hint | 83 | 87 | 68 | 87 |
| One snapshot part with 6,144 note bytes | 6,268 | 6,272 | 6,237 | 6,237 |
| Journal through 82 from cursor 80 | 424 | 428 | 304 | 428 |
| Snapshot at 82, 1,024 notes and four other rows, 103 parts | 6,359,257 | 6,359,669 | 6,340,002 | 6,340,002 |

Each row counts its own post-handshake frame(s), including the [header](codec-wire.md#negotiate-once-per-connection). The last two are alternative replies with H starting at 20. The multipart example reuses a placeholder ID and omits continuation calls. It is a size corpus only. Use [distinct request IDs](../architecture/sync.md#large-replies) for real pulls. Shapes, digest references and cutoffs are illustrative. No image transfer or new schema is implied. Repeat with actual Blood frames including setup, requests, all responses and retries before judging the session.

## Repeat from the repo root

Run the block with Python 3. CPython 3.12.14 on Linux x86-64 produced the table. The [CBOR encoding](https://www.rfc-editor.org/rfc/rfc8949.html#section-3) below covers only this corpus of short unsigned integers, text, arrays and maps. It provides no timing or allocation evidence.

<details>
<summary>Reproduce the six rows in table order</summary>

```python
import json
from pathlib import Path

rpc = Path("docs/architecture/rpc.md").read_text(encoding="utf-8")
edit = json.loads(rpc.split("```json\n")[1].splitlines()[0])
move = dict(jsonrpc="2.0", id="q3", method="pin.move", params=dict(
    campaign="c1", epoch="e1", key="k10", actor="agent",
    expected=dict(p1="4", m1="3"), pin="p1", map="m1", to="E5"))
hint = dict(jsonrpc="2.0", method="state.changed",
            params=dict(epoch="e1", revision="21"))
note = "café " * 1024
part = dict(jsonrpc="2.0", id="q2", result=dict(
    session="s1", campaign="c1", epoch="e1", head="21",
    part=1, total=1, note=note))

def reply(**fields):
    return dict(jsonrpc="2.0", id="q4", result=dict(
        session="s1", campaign="c1", epoch="e1", head="82", cutoff="0", **fields))

moves = [dict(revision=str(81+i), key=f"k{61+i}", origin="cli", actor="agent",
              kind="pin", id="p1", field="cell", map="m1", geometry="3",
              before=a, after=b) for i, (a, b) in enumerate([("B3","E5"),("E5","B3")])]
journal = [reply(changes=moves)]
rows = [dict(id=f"n{i}", kind="note", version="1", text=note) for i in range(1024)]
rows += [dict(id="m1", kind="map", geometry="3", image="a"*64, fog="b"*64),
         dict(id="p1", kind="pin", map="m1", cell="B3", version="66"),
         dict(id="S", kind="session", text=""), dict(id="B", kind="clue", text="Key")]
chunks = [rows[i:i+10] for i in range(0, len(rows), 10)]
snapshot = [reply(part=i+1, total=len(chunks), rows=r) for i,r in enumerate(chunks)]

def head(base, n):
    if n < 24:
        return bytes([base+n])
    width = 1 if n < 256 else 2
    return bytes([base+23+width]) + n.to_bytes(width, "big")

def cbor(x):
    if type(x) is int:
        return head(0, x)
    if isinstance(x, str):
        b = x.encode()
        return head(0x60, len(b)) + b
    if isinstance(x, list):
        return head(0x80, len(x)) + b"".join(map(cbor, x))
    return head(0xa0, len(x)) + b"".join(cbor(k)+cbor(v) for k,v in x.items())

groups = [[edit], [move], [hint], [part], journal, snapshot]
for group in groups:
    sizes = [(len(json.dumps(x, ensure_ascii=False, separators=(",", ":")).encode()),
              len(cbor(x))) for x in group]
    assert max(max(pair) for pair in sizes) + 5 <= 65536
    j, b = map(sum, zip(*sizes))
    n = len(group)
    selective = b if group is snapshot or group[0] is part else j
    print(j+n, j+5*n, b+5*n, selective+5*n)
```

</details>

Next → [Compatibility checks](codec-wire.md#challenge-both-endpoints) · [Mac measurements](session-measurement.md)
