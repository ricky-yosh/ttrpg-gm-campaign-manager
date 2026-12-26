# Who owns an open campaign?

[Architecture](README.md) · **One local authority per campaign, qualification pending.** The Blood service owns an open package whether the regular CLI or the Blood GM window starts first. Both edit through [one contract](rpc.md).

## Lifetime and authority

1. Resolve a local package directory to its filesystem identity. Reject ambiguous links and unsupported network or synced locations. Look up an owner in a private per-user runtime directory by that identity. Never use a campaign-provided endpoint.
2. On a miss, launch a candidate. Only the [lock winner](#hold-ownership) may finish [admission](migration.md#format-and-compatibility), recover the local bsqlite database, validate and advertise a ready Unix socket. Losing starters attach or return busy. Require offline moves and replacement.
3. Restrict directory and socket access to the GM account, check peer credentials and handshake package identity, campaign ID and history epoch. A fresh owner nonce distinguishes restarts. Only a lock winner can retire a stale endpoint. Fail closed on mismatches. The beta trusts full local editors with campaign data. Restrict [ordinary map operations](map-access.md) by verified caller and authorized object before claiming narrow access. This does not defend against hostile code running as the GM.
4. Serialize commands and snapshot barriers through one queue. Only the owner writes the open package or constructs player output. Give the GM process one private control channel at trusted launch. A caller cannot select this role. The ordinary CLI socket cannot grant that channel. A CLI-first owner must arrange a dedicated GM launch with an inherited channel on GUI attach. Bind it to the trusted GM client lifetime, owner instance, package and epoch. [Private native hosts](windows.md#window-lifetime-and-restart) share that client. Validate the initiating window generation for every privileged action. Closing one detached host cannot end the client. Keep it out of arguments, logs and puzzle children. Loss, including [expiry during presentation](presenter.md#independent-blanking), revokes control and [blanks output](presenter.md#idle-and-reconnect). Only a fresh trusted GM attach can bind a replacement channel to the current GM client, owner, package and epoch. A data reconnect grants no control.
5. Keep the owner while any client or presentation is active. [All data clients can disconnect](journeys.md#j3-reveal-a-clue) while GM control and player output remain healthy. Once output has stopped and the last client has detached, stop accepting work, drain accepted commands, close the database, retire the endpoint and release ownership. Racing arrivals retry discovery. After a crash reconnect through the same election and start output blank.

## Hold ownership

[Apple's lock documentation](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/flock.2.html) describes advisory locks on files. An [unlinked file can stay open](https://man7.org/linux/man-pages/man2/unlink.2.html) while its name points at a replacement. Checking a path once leaves a race between cooperating starters.

The [beta owner](../../pkg/ipc/ownership.blood) takes two OS-held locks in fixed order. First take a stable election lock in the GM's private runtime directory keyed by the open package directory's filesystem identity. Then lock the existing package lock file exclusively without modifying it. Refuse a missing or unsafe file. Keep both handles owner-only through shutdown. Never pass them to child clients. Never unlink the election lock to signal release. Qualify both locks under [B](gates.md).

Recheck directory and lock identities before advertising, attaching or accepting work. On mismatch stop admission and writes, [blank output](presenter.md#idle-and-reconnect) and close safely. Reconcile in-flight writes [by receipt](save.md#failure-semantics) after recovery. Reject unsupported filesystems or an untrustworthy runtime directory.

The owner orders [public controls and durable releases](live-delivery.md) against campaign writes. Keep transient samples out of history, bound pending frame work and reserve capacity for leases, fences and safety stops.

## Why a process?

The [old stdio host](https://github.com/ricky-yosh/ttrpg-gm-campaign-manager/blob/62e02f8ddfca2eb692be29b30b48768d8997f488/docs/headless-development.md) is convenient for scripts, but one private host per invocation splits history and subscriptions. GUI ownership forces a window for automation. Independent database writers would need to coordinate undo, validation and publication outside the database. [bsqlite’s file locks](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/bsqlite/README.md#file-access-and-limits) govern database access. The campaign also needs one serialized command queue, trusted control channel and authoritative publication state. Keep one live database handle in the elected owner. All clients use IPC.

Next → [Campaign model](model.md) · [RPC](rpc.md) · [Ownership checks](storage-checks.md#one-owner)
