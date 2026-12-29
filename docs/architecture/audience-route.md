# Which displays may show private pixels?

[Architecture](README.md) · [Q29](matrix.md#q29) · [Earlier routing audit](../audit/routing.md) · [Gate D](display.md)

**Target, unverified.** Support two trusted GM displays and a separate projector. The audience role owns one read-only native fullscreen window in the player process. It is never a workspace, docking target or fallback for GM content. The [Mac routing code](../../pkg/routing/route.m) still needs physical verification.

## Before showing a window

1. Start concealed. Enumerate active displays without truncation. Bind stable identity, role, bounds in points and pixels, scale, orientation, mirroring, session and topology generation. Reject ambiguity, overlap, mirroring or stale observations. Main-screen order, remembered coordinates, matching title and display number alone confer no trust. If a safe GM surface cannot be established, show no private chooser, paths or campaign. Require trusted setup on an isolated GM display first.
2. The GM confirms private destinations and a distinct extended audience display. Coordinate [all private hosts](windows.md#window-lifetime-and-restart), launcher and player against the **same** route decision. A route ID is not a permission token. Revalidate the actual backing screen and bounds at creation, before reveal and around every move, resize, scale or fullscreen transition. Keep menus, sheets, tooltips, notifications and accessibility feedback private too.
3. Create the audience window hidden. Verify the expected destination and exclusive coverage, present opaque black, then confirm the matching route, generation and black readiness before enabling Publish. A spawn reply or requested rectangle is insufficient. Keep the presenter controls on trusted GM hosts. Opening, positioning, entering fullscreen and closing a private preview never publish. From the trusted GM controls let the keyboard user choose an eligible destination by name, confirm moving the blank surface and request fullscreen. Keep input on the GM display. Recheck black readiness after each change. Cancel before confirmation leaves the original safe route blank or the session off. The exact control for [UX-76](../design/ux-live.md#ux76) remains open.

## Reconfigure without a flash

- Check changes at the native boundary, including connection, unplug, display role reversal, mirrored output, sleep, wake, Spaces, OS movement, resolution and scaling. Conceal private windows **before** an unsafe placement or first returning frame. Recheck callbacks and ownership before every swap. Delayed app polling is insufficient. If safe native ordering cannot be guaranteed, refuse the operation or setup. Never briefly show private content while deciding.
- On GM monitor loss hide affected hosts, then rehome within trusted bounds. Keep a running or paused audience frame only with continuous independent proof of the same safe route, valid control and lease. Do not infer this from unchanged coordinates. Otherwise [safety blank](presenter.md#idle-and-reconnect). If no private surface remains, hide all work, prevent input and revoke on loss of control or uncertainty. A newly available display receives no automatic role.
- On audience uncertainty independently blank, revoke and discard. Keep a safe black cover while possible. Teardown must not uncover a private desktop. Check a neutral extended desktop, notifications off and private audio before play. Disconnection, a frozen OS and projector last-input retention can defeat app-level blanking. Record such exposure and block that setup. Never credit safety merely because the app exited or submitted black.

Next → [Physical route checks](display.md#physical-checks) · [Approved presentation](presenter.md#serialized-transitions)
