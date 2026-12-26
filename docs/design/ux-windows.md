# Where does a detached editor go?

[Catalog](README.md) · [Authority and revisions](revisions.md) · [Comparison procedure](../architecture/verification.md#ui-completion)

Distinguish returning a detached editor from closing a dirty docked tab. A monitor diagram compares displays. Only the separate audience surface is public.

| ID | Related states | Motion and edition | Scope and comparison |
| --- | --- | --- | --- |
| UX-18 | <a name="ux18"></a>[v3-17](ui-images/windows/v5-v3-17.png) · [Old 17](ui-images/history/v3-17-floating-record-with-pin-destinations.png) | [Detach a pane · v5](ux-videos/windows/UX-18-detach-a-pane.mp4) | [Q03](../architecture/matrix.md#q03)<br>Map expands behind a separate native editor. The old pinned overlay is superseded. |
| UX-19 | <a name="ux19"></a>[v3 56 compact window on a full desktop](ui-images/windows/v3-56-compact-window-on-a-full-desktop.png) | [Move and resize a window · v4](ux-videos/windows/UX-19-move-and-resize-a-window.mp4) | [Q03](../architecture/matrix.md#q03) · [Q29](../architecture/matrix.md#q29)<br>Keep private content on verified GM displays. Reflow a narrow host without losing the active field. |
| UX-20 | <a name="ux20"></a>— | [Close and return · v5](ux-videos/windows/UX-20-close-and-return.mp4) | [Q03](../architecture/matrix.md#q03)<br>Native Close returns the same editor, tab index and unsaved text. No campaign Save. |
| UX-21 | <a name="ux21"></a>— | [Dock elsewhere · v5](ux-videos/windows/UX-21-dock-elsewhere.mp4) | [Q03](../architecture/matrix.md#q03)<br>Only explicit redocking replaces the return destination. The left drop zone is illustrative. Cancel leaves the native window intact. |
| UX-22 | <a name="ux22"></a>— | [Minimize and restore · v4](ux-videos/windows/UX-22-minimize-and-restore.mp4) | [Q03](../architecture/matrix.md#q03)<br>Only this native window changes. No docking, campaign close or publication. |
| UX-23 | <a name="ux23"></a>— | [Switch windows · v4](ux-videos/windows/UX-23-switch-windows.mp4) | [Q03](../architecture/matrix.md#q03)<br>Bring only the selected private window forward. Restore its own keyboard target. |
| UX-24 | <a name="ux24"></a>— | [Move Mara between GM monitors · Additional](ux-videos/windows/UX-24-move-mara-between-gm-monitors.mp4) | [Q03](../architecture/matrix.md#q03) · [Q29](../architecture/matrix.md#q29)<br>Additional, 12 s. Detach the NPC, reclaim Map, move to the second private screen, close and recover the split. No audience shown. |
| UX-60 | <a name="ux60"></a>[v3 51 two gm displays](ui-images/windows/v3-51-two-gm-displays.png) · [Shell-dual](ui-images/windows/v5-Shell-dual.png) | [Use two GM windows and a projector · v5](ux-videos/windows/UX-60-use-two-gm-windows-and-a-projector.mp4) | [Q03](../architecture/matrix.md#q03) · [Q29](../architecture/matrix.md#q29)<br>Distinguish private arrangements from the third audience screen. Monitor captions are study aids. |
| UX-65 | <a name="ux65"></a>— | [Detach a tab group · v4](ux-videos/windows/UX-65-detach-a-tab-group.mp4) | [Q03](../architecture/matrix.md#q03)<br>Preserve order, active tab and drafts on detachment. The whole-group gesture is proposed. |
| UX-66 | <a name="ux66"></a>— | [Maximize a native window · v5](ux-videos/windows/UX-66-maximize-a-native-window.mp4) | [Q03](../architecture/matrix.md#q03)<br>The OS acts on the detached host alone. Distinguish pane Maximize, Focus and true fullscreen. |
| UX-67 | <a name="ux67"></a>— | [Recover a missing origin · v5](ux-videos/windows/UX-67-recover-a-missing-origin.mp4) | [Q03](../architecture/matrix.md#q03)<br>Keep the same draft on a trusted surface. The example tab destination is a proposal. |
| UX-70 | <a name="ux70"></a>— | [Restart · v5](ux-videos/windows/UX-70-restart.mp4) | [Q03](../architecture/matrix.md#q03) · [Q29](../architecture/matrix.md#q29)<br>Restore eligible private layouts only. The projector returns blank with output off. |
| UX-71 | <a name="ux71"></a>[Recovery-GM](ui-images/windows/v5-Recovery-GM.png) | [Lose a GM monitor · v5](ux-videos/windows/UX-71-lose-a-gm-monitor.mp4) | [Q03](../architecture/matrix.md#q03) · [Q29](../architecture/matrix.md#q29)<br>Move private work to a trusted survivor. Keep the audience only if independently verified throughout. |
| UX-72 | <a name="ux72"></a>— | [Switch while detached · v5](ux-videos/windows/UX-72-switch-while-detached.mp4) | [Q03](../architecture/matrix.md#q03)<br>Keep the native window open over Prep. Close returns the draft to World without switching there. No pin toggle. |

Next → [Requirements](../architecture/matrix.md) · [Source mapping](sources.tsv)
