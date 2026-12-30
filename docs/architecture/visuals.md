# How should the native GM interface read?

[Architecture](README.md) · [Q58](matrix.md#q58) · [Studio decisions](../design/revisions.md#what-to-compare) · [Current controls](../audit/native.md#which-controls-need-consolidation)

**Make the map and documents primary.** The GM must be able to read, act and recover without giving up the active draft. Sea Glass is the approved visual direction. Treat a loss of its hierarchy, proportions or canvas space as unfinished implementation. See the [surface comparisons](../../PROGRESS/sea-glass.md).

## Read the window from the outside in

| Area | What to compare |
| --- | --- |
| Frame | Slim global commands, campaign identity, keyboard search and distinct private versus player status. Keep elapsed time and Pause, Blank and Stop reachable during Live, including Focus, import, previews and dialogs. [Switch to Prep](../design/ux-live.md#ux55) without moving the audience camera. |
| Workspace | One [navigation edge](workspaces.md#navigate-and-change-shape), then pane-local tab headers. Distinguish the active pane, selected tab, dirty state and keyboard focus even without color. Allow overflow without silent truncation of critical actions. [UX-61](../design/ux-workspaces.md#ux61) is selection, not creation. |
| Records | Preserve directory, readable title, links, private notes and clearly labeled public fields. Put editing actions by their subject. No generic record footer toolbar. Toggle [portrait size](../design/ux-editors.md#ux26) in View without losing the reading anchor. [Edit](../design/ux-editors.md#ux27) is separate. Neither gesture projects. |
| Map and encounters | Let the canvas use the remaining area. Keep tools local with a vertical or horizontal orientation preference ([F1/F2](../design/ux-editors.md#ux28)). Preserve a readable active actor, order and turn actions. Floating or docked initiative, exact palette position, collapse rules and drawing style remain proposals. [G3](../design/ux-live.md#ux48) is superseded. |
| Feedback | Show pending work, empty selection, unavailable, disabled, invalid, failed, stale and conflicted states in context. Give an accessible reason and safe next action without losing input. A stale value cannot look saved. Keep [background changes](follow.md) quiet. |

## Reuse roles across screens

See the [native component guide](../design/components.md) for kit choices, type, spacing, icons and elevation.

Use slim pale green chrome, light reading surfaces, dark pine text, teal primary actions, quiet separators, serif document headings and compact sans controls. Keep selection distinct from confirmation. Show context by the work it describes. Group secondary commands into reachable menus and inspectors. Preserve space for the canvas or document across resizes. Exact fonts, metrics and transition timing can vary for platform support and legibility. Record differences against the [current references](../design/revisions.md). A sample field or decorative affordance adds no data requirement. Compare [adaptive records](../design/ux-editors.md#ux25) and [narrow layout](../design/ux-editors.md#ux32) rather than tracing a fixed raster.

Define semantic roles for color, typography, spacing, radii and motion. Reuse field, command, button, list, tab, splitter, status and confirmation behavior. Allow role, content and [local overrides](../../PROGRESS/style25.md#one-action) without changing other instances. Cover default, hover, focus, pressed, selected, disabled, pending, error and conflict as applicable. Respect text scaling, keyboard traversal, VoiceOver names and actions, contrast, non-color cues and reduced motion. Hide decorative elements from assistive traversal. No theme change may alter authority, focus, geometry needed for safe input or reviewed player pixels.

Use [theme contexts](https://www.designtokens.org/tr/2025.10/resolver/) and [Mac accessibility preferences](https://developer.apple.com/documentation/appkit/nsworkspace/accessibilitydisplayshoulddifferentiatewithoutcolor) as references. No theme editor or new dependency is implied.

Next → [Shared primitive trial](journeys.md#j2-native-ui) · [Adaptive editing](workspace-checks.md#editors)
