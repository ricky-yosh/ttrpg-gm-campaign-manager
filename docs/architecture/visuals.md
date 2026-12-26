# How should the native GM interface read?

[Architecture](README.md) · [Q58](matrix.md#q58) · [Studio decisions](../design/revisions.md#what-to-compare) · [Current controls](../audit/native.md#which-controls-need-consolidation)

**Make the map and documents primary.** The GM must be able to read, act and recover without giving up the active draft. Separate the accepted hierarchy and behavior from proposed styling.

## Read the window from the outside in

| Area | What to compare |
| --- | --- |
| Frame | Slim global commands, campaign identity, keyboard search and distinct private versus player status. Keep elapsed time and Pause, Blank and Stop reachable during Live, including Focus, import, previews and dialogs. [Switch to Prep](../design/ux-live.md#ux55) without moving the audience camera. |
| Workspace | One [navigation edge](workspaces.md#navigate-and-change-shape), then pane-local tab headers. Distinguish the active pane, selected tab, dirty state and keyboard focus even without color. Allow overflow without silent truncation of critical actions. [UX-61](../design/ux-workspaces.md#ux61) is selection, not creation. |
| Records | Preserve directory, readable title, links, private notes and clearly labeled public fields. Put editing actions by their subject. No generic record footer toolbar. Toggle [portrait size](../design/ux-editors.md#ux26) in View without losing the reading anchor. [Edit](../design/ux-editors.md#ux27) is separate. Neither gesture projects. |
| Map and encounters | Let the canvas use the remaining area. Keep tools local with a vertical or horizontal orientation preference ([F1/F2](../design/ux-editors.md#ux28)). Preserve a readable active actor, order and turn actions. Floating or docked initiative, exact palette position, collapse rules and drawing style remain proposals. [G3](../design/ux-live.md#ux48) is superseded. |
| Feedback | Show pending work, empty selection, unavailable, disabled, invalid, failed, stale and conflicted states in context. Give an accessible reason and safe next action without losing input. A stale value cannot look saved. Keep [background changes](follow.md) quiet. |

## Reuse roles across screens

The Sea Glass studies suggest pale green chrome, light reading surfaces, dark pine text, teal actions, quiet separators, serif document titles and compact sans controls. Treat these, the subtle active header, specific fonts, spacing, sizes, icons and transitions as **proposed**. A sample field or decorative affordance adds no data requirement. Compare [adaptive records](../design/ux-editors.md#ux25) and [narrow layout](../design/ux-editors.md#ux32) rather than tracing a fixed raster.

Define semantic roles for color, typography, spacing, radii and motion. Reuse field, command, button, list, tab, splitter, status and confirmation behavior. Allow role, content and local state overrides without changing other instances. Cover default, hover, focus, pressed, selected, disabled, pending, error and conflict as applicable. Respect text scaling, keyboard traversal, VoiceOver names and actions, contrast, non-color cues and reduced motion. Hide decorative elements from assistive traversal. No theme change may alter authority, focus, geometry needed for safe input or reviewed player pixels.

Use [theme contexts](https://www.designtokens.org/tr/2025.10/resolver/) and [Mac accessibility preferences](https://developer.apple.com/documentation/appkit/nsworkspace/accessibilitydisplayshoulddifferentiatewithoutcolor) as references. No theme editor or new dependency is implied.

Next → [Shared primitive trial](journeys.md#j2-native-ui) · [Adaptive editing](workspace-checks.md#editors)
