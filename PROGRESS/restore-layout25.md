# What survives a private layout restart?

[Progress](README.md) · [J2-U.5](../docs/architecture/workspace-checks.md#native-hosts) · [Restart rules](../docs/architecture/windows.md#window-lifetime-and-restart)

**Restore a binding only against current trusted data.** The
[desktop fixtures](../pkg/desktop/layout_store_tests.blood) write a
disposable layout, then open fresh desktop states. A different epoch
gets one safe pane. While control is untrusted or data is shielded the
layout stays unopened. Once ready, only a present record regains its
title. An absent or deleted record gets Unavailable and Choose a record,
without the old name or ID in the accessibility tree.

Nine bad inputs cover symlinks, hard links, loose permissions, noncanonical
bytes, invalid geometry, repeated IDs, an unknown version, excess size
and an empty file. Each opens one safe pane with a notice, no queued
campaign call and output stopped. The tests check inode, kind, mode and
contents after refusal. They also try saving over both link types and the
nonprivate file and require refusal.

## Debian 13 x86-64, Blood 0.0.25

- `3cb81a3e` passed five cases with
  `scripts/blood test --engine native pkg/desktop/layout_store_tests.blood`.
  After removing a loop clone flagged by lint, `4ece48c1` passed
  `scripts/test.sh pkg/desktop` with 189/189 native timings, including both
  new cases. See `dec28/studio/restore-check25-{fast2,wrap3,names3}.log`.
- See [0.0.26 window recovery](restore26.md). Repeat through a process restart and a real denied
  read. Check detached placement, missing and reordered monitors and
  [physical routing](../docs/architecture/display.md#physical-checks) on Mac.
