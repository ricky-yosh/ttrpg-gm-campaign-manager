# What should the GM notice during an edit?

[Catalog](README.md) · [Authority and revisions](revisions.md) · [Comparison procedure](../architecture/verification.md#ui-completion)

Compare committed cues separately from proposals, replay and draft conflicts. Follow grants no camera control.

| ID | Related states | Motion and edition | Scope and comparison |
| --- | --- | --- | --- |
| UX-40 | <a name="ux40"></a>[v3 54 agent update in another pane](ui-images/activity/v3-54-agent-update-in-another-pane.png) | [Write during an agent edit · Foundation](ux-videos/activity/UX-40-write-during-an-agent-edit.mp4) | [Q17](../architecture/matrix.md#q17) · [Q19](../architecture/matrix.md#q19) · [Q36](../architecture/matrix.md#q36)<br>Compare the adjacent committed change and continuing caret. Repeat separately with a CLI pin move. |
| UX-41 | <a name="ux41"></a>[v3 36 pinned agent activity](ui-images/activity/v3-36-pinned-agent-activity.png) | [Activity elsewhere · v4](ux-videos/activity/UX-41-activity-elsewhere.mp4) | [Q19](../architecture/matrix.md#q19) · [Q21](../architecture/matrix.md#q21)<br>Quiet cue, then inspect on request. Keep Activity open within one workspace only. Reject the depicted cross-workspace pin. No automatic switch. |
| UX-42 | <a name="ux42"></a>— | [Highlight a changed field · v4](ux-videos/activity/UX-42-highlight-a-changed-field.mp4) | [Q19](../architecture/matrix.md#q19)<br>Emphasize the visible authorized field briefly. Never replace conflicting text or move focus. |
| UX-43 | <a name="ux43"></a>— | [Follow an agent camera · v4](ux-videos/activity/UX-43-follow-an-agent-camera.mp4) | [Q19](../architecture/matrix.md#q19)<br>Conflict. The automatic camera movement is rejected. Follow cues leave navigation to the GM. |
| UX-44 | <a name="ux44"></a>[v3 48 agent change review](ui-images/activity/v3-48-agent-change-review.png) | [Review a record proposal · v5](ux-videos/activity/UX-44-review-a-record-proposal.mp4) | [Q57](../architecture/matrix.md#q57)<br>Compare fields privately. A field choice is part of one guarded decision. Structural review in the still is a separate proposal. |
| UX-45 | <a name="ux45"></a>[Conflict](ui-images/activity/v5-Conflict.png) | [Resolve a draft conflict · v5](ux-videos/activity/UX-45-resolve-a-draft-conflict.mp4) | [Q18](../architecture/matrix.md#q18)<br>Preserve both changes and the base even though the dialog shows two values. Save only on an explicit decision. |
| UX-46 | <a name="ux46"></a>— | [Undo a group · v4](ux-videos/activity/UX-46-undo-a-group.mp4) | [Q10](../architecture/matrix.md#q10)<br>One eligible guarded reversal after confirmation. Group membership comes from the operation, never cue grouping. |
| UX-47 | <a name="ux47"></a>— | [Group incoming activity · v4](ux-videos/activity/UX-47-group-incoming-activity.mp4) | [Q20](../architecture/matrix.md#q20)<br>A burst can coalesce feedback. Preserve authorized retained entries and do not infer atomicity. |

Next → [Requirements](../architecture/matrix.md) · [Source mapping](sources.tsv)
