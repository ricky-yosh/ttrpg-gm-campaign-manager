# Campaign GM Development Rules

I. Keep campaign prep, live play and saving together in the GM’s private, offline workspace.

II. Give the GM control of the presenter view. Show players only explicitly approved content in a separate, read-only window. Browsing and editing must never publish anything.

III. Write self-documenting code with descriptive names, explicit types and focused functions. Do not add code comments. Rewrite unclear code.

IV. Enforce requirements through types, validation, assertions and tests. Do not duplicate executable behavior in Markdown.

V. Inspect the pinned Blood `ui.kit` and `ui` APIs before changing or adding components. Reuse native controls and preserve appearance, layout, behavior, keyboard support and accessibility when consolidating duplicates.

VI. Define the app theme in [pkg/gmstyle/theme.blood](pkg/gmstyle/theme.blood). Use thin wrappers in `gmstyle` when native controls override the theme or lose a required interaction.

VII. Reserve custom interactions for engine surfaces such as map viewports and gizmos. Do not build a parallel UI framework.
