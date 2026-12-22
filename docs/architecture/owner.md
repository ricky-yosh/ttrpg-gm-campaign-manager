# Who owns an open campaign?

[Architecture](README.md) · **One local authority per campaign, runtime pending.** The proposed Blood service owns an open package whether the regular CLI or the later Rune window starts first. Both edit through [one contract](rpc.md).

## Lifetime and authority

1. Resolve a local package directory to its filesystem identity. Reject ambiguous links and unsupported network or synced locations. Look up an owner in a private per-user runtime directory by that identity. Never use a campaign-provided endpoint.
2. On a miss, launch a candidate. Only the winner of an exclusive OS-held lock on a stable package lock file may finish [admission](migration.md#format-and-compatibility), recover local Turso, validate and advertise a ready Unix socket. Lock the existing file without changing its contents. If absent or unsafe, refuse normal open. Never create or replace the lock file during admission. Losing starters attach or return busy. Hold directory identity fixed while open. Require offline moves and replacement.
3. Restrict directory and socket access to the GM account, check peer credentials and handshake package identity, campaign ID and history epoch. A fresh owner nonce distinguishes restarts. Only a lock winner can retire a stale endpoint. Fail closed on mismatches. The GM trusts local agents with campaign data. This does not defend against hostile code running as the GM.
4. Serialize commands and snapshot barriers through one queue. Only the owner writes the open package or constructs player output. Give the GM window a separate private control channel established at trusted launch, never a caller-selected role. The ordinary CLI socket cannot grant that channel. A CLI-first owner must arrange a dedicated GM launch with an inherited channel on GUI attach. Bind it to that window, owner instance, package and epoch. Keep it out of arguments, logs and puzzle children. Loss revokes control and [blanks output](presenter.md#idle-and-reconnect). Only a fresh trusted GM attach can bind a replacement channel to the current window, owner, package and epoch. A data reconnect grants no control.
5. Keep the owner while clients or presentation are active. On last detach stop accepting, drain accepted work, close DB, retire endpoint then release lock. Racing arrivals retry discovery. After a crash reconnect through the same election and start output blank.

## Why a process?

The [old stdio host](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/headless-development.md) is convenient for scripts, but one private host per invocation splits history and subscriptions. GUI ownership forces a window for automation. Independent database writers would need to coordinate undo, validation and publication outside the database. [Turso lists multi-process WAL coordination as experimental](https://github.com/tursodatabase/turso/blob/14c79977ff71789c188f64e253679e9991cf54b5/README.md). Pay for local IPC and explicit shutdown instead.

Next → [Campaign model](model.md) · [RPC](rpc.md) · [Ownership checks](storage-checks.md#one-owner)
