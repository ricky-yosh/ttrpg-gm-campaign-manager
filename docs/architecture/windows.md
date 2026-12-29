# Who owns a detached GM window?

[Architecture](README.md) · [Q03](matrix.md#q03) · [Earlier native audit](../audit/native.md) · [Window studies](../design/ux-windows.md)

**Detach creates a real private Mac window in the existing GM process.** The campaign still has one trusted client, one owner, one ordinary data stream and one Presenter. The player runs separately. [Window recovery checks](../../PROGRESS/restore26.md) cover Linux. Mac routing remains unverified.

## Move and return

1. Save a return record with workspace, stable ancestor/sibling IDs, orientations, prior divider bounds, pane, tab index, active tab and editor identity. Transfer the editor only when the hidden destination is ready on a [trusted display](display.md). On failure leave the source intact. Other panes reclaim the vacated area. Preserve the return record outside the active split tree.
2. Keep the window open and independent across workspace switches. Raising, resizing, minimizing and OS fullscreen affect that host alone. On ordinary native Close return the **same** editor and unsaved draft to the exact original slot. Restore bounds in an unchanged host. Stay in the current workspace if its home is elsewhere. Only an explicit successful dock elsewhere replaces the old destination. Cancel docking leaves the window intact.
3. Rebase return against the current layout. Never undo later arrangements, evict a sibling or lose a draft. **Required fallback** when the original split no longer fits or exists is to keep the same editor available on a trusted host. If a return is ambiguous, keep the detached editor and ask for an explicit trusted destination. If no safe host exists, conceal and retain it. Losing a display cannot close or discard work. **Placement still proposed** in UX-67 is a tab in a surviving origin pane, then a clearly identified private recovery pane.
4. Closing a docked dirty editor offers Save, Discard or Cancel. Failed or uncertain Save preserves it. Check hidden, detached, grouped, composing, setup, puzzle-result and in-flight work before workspace close or Quit. A last-window close cannot silently abandon work, revoke a sibling's channel or restore player output.

## Window lifetime and restart

Own native IDs, generations, role, verified route, bounds, focus return, IME, capture, accessibility subtree, textures and callback registrations in one GM registry. Validate incoming menu, key, pointer and async events against host generation and editor. Invalidate before removal. Cancel captures, remove watches, release resources exactly once on the UI thread and ignore late widget callbacks, even after ID reuse. Settle accepted commands once through the campaign client. Never route a reply to whichever tab now has focus. Keep control grants bound to [one trusted launch](owner.md#lifetime-and-authority).

Restore the last valid private arrangement locally for this GM, Mac, campaign and epoch. Keep the navigation edge, tree, divider proportions, selected tabs, eligible saved-target references, detached origins and display preferences. Validate before showing anything. Recover onto a trusted survivor within current usable bounds. Missing records reopen as unavailable without a stale title. On denied access discard their cached display data. On damaged layout start with a safe private pane. Cancel stale callbacks and keep focus and camera with the editor through detach, switch and return. Protect drafts separately under [sync](sync.md#protect-the-draft).

No draft text in layout state, saved screenshots, authorization, open cards, review handles, transient cues, captures, game processes, Live, Next or automatic audience restoration. A restart gives no guarantee of unsaved text recovery. Explicitly saved work must reopen through the owner. Named presets, exact fallback placement and a separate layout Undo stack remain [options](../research/workspace.md).

Next → [Private arranging](workspaces.md) · [Close and recovery checks](workspace-checks.md#native-hosts) · [Display loss](display.md)
