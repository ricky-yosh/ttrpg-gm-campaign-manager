# Which actions need a second decision?

[Audit](README.md) · **Source at `11a7071`.** Preserve campaign-wide reversal, history clears, permanent media removal and local diagnostic copying as distinct actions. The current controls use different request paths.

## Reversal

[Q10](../architecture/matrix.md#q10) · [26](../design/README.md#d26) · [Confirmation contract](../architecture/history.md#which-reversal-does-the-gm-confirm)

[`status`](../../pkg/desktop/view.blood) offers Undo and Redo when current and trusted outside Import. [`review`, `history_reply`, `reverse`](../../pkg/desktop/history.blood) request eligible keys, select the last key for that direction and bind confirmation to the observed revision and connection generation. [`operation`](../../pkg/client/activity.blood) ignores the panel actor filter while respecting available history. Without a readable entry the prompt becomes generic. Cancellation should produce no write. Reversal is a new guarded owner edit. These stacks last one owner session.

**Race to test.** The GUI checks its local cursor before sending. [`history.Request` and `reverse`](../../pkg/history/history.blood) carry a target key and enforce stored dependency versions. There is no reviewed head field in that request. A disjoint commit can advance the owner without reaching the GUI yet. Do not claim that the owner rejects every head change. Test this ordering separately from a touched-row conflict.

**Separate route to reconcile.** [Plans](../../pkg/gmauthor/panel.blood) exposes **Undo map change** and **Redo map change** from [receipt keys](../../pkg/gmauthor/reply.blood). [`rpc`](../../pkg/gmauthor/actions.blood) requests the reversal directly through the [Author port](../../pkg/desktop/control.blood), bypassing the desktop confirmation flow. Owner guards still apply. [“a captured rectangle stays private until exact review and explicit GM Apply”](../../pkg/gmauthor/author_tests.blood) exercises a direct Undo request. Before retiring or unifying controls, retain explicit target identity, recheck eligibility and test stale keys, cleared stacks and an intervening commit through both routes. Proposed structural scope remains [Q41](../architecture/matrix.md#q41).

[“session reversals require a confirmed current key, identity and revision”](../../pkg/desktop/window_tests.blood) covers the main handler. Still witness [J1-G.5](../architecture/journeys.md#j1-mac-editing) and [J1-H.1](../architecture/journeys.md#j1-history-controls) from the visible window.

## Settings

[Q11](../architecture/matrix.md#q11) · [Q09](../architecture/matrix.md#q09) · [27](../design/README.md#d27)

- [`settings`](../../pkg/gmactivity/view.blood) groups History, Artwork, Activity feedback and Private diagnostics. Follow and reduced motion also appear in Activity. History clear controls appear only in Settings. [`intent`, `refresh`, `update`](../../pkg/gmactivity/state.blood) bind confirmation to action, campaign, epoch, generation and head. Clear Activity waits for cutoff refresh and leaves Undo/Redo. Journal and backups may remain. Clear Undo/Redo preserves Activity. Check [J1-H.2–3](../architecture/journeys.md#j1-history-controls) with pinned selection, delayed details and retained receipts.
- **Remove unused artwork** can delete unattached uploads. [`controls`](../../pkg/desktop/transport.blood) rechecks current Settings context, pending writes and routing before `media.collect`. [Owner collection](../../pkg/engine/media.blood) owns reference decisions. [“a failed artwork removal warns about partial deletion”](../../pkg/gmactivity/state_tests.blood) covers wording. Still compare disposable inventories, cancellation and partial failure in [J1-G.6](../architecture/journeys.md#j1-mac-editing).
- [Q48](../architecture/matrix.md#q48) covers CLI reporting. [Q49](../architecture/matrix.md#q49) remains deferred despite a reachable **Copy Diagnostics** path. [`service`](../../pkg/gmactivity/reports.blood) reads local recording preference, listing and explicit preview. Recording starts off unless overridden. Cancel, departure or unsafe routing clears pending preview state. Only **Copy** consumes the frozen preview and [`resources`](../../pkg/desktop/window.blood) checks Settings and routing before clipboard write. [“diagnostic preview, cancellation, route loss and explicit frozen Copy”](../../pkg/gmactivity/reports_tests.blood) uses a synthetic log and checks the effect. [J2-S.9](../architecture/diagnostic-checks.md#copy-in-the-gm-window) still needs distribution clipboard, rotated report, return focus and physical privacy checks during running and paused output.

**Future direction.** Route menu and toolbar requests through the same scoped confirmation. Keep destructive prompts bound to their initiating context. Cancel obsolete prompts and queued copies when a tab or workspace loses its private context. Never derive authority from focus.

Next → [Activity and replay](collaboration.md) · [Shell](shell.md)
