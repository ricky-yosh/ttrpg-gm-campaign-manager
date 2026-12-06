# Agent guidance

## Active migration target

- Standalone Rust application core in `crates/campaign-core`, embedded Turso / portable `.campaign` packages, and a shared image preparation service in `crates/campaign-media`.
- Typed JSON-RPC and general application CLI in `crates/campaign-cli`. The separate `campaign-debug` binary is development-only, default-off, and must use synthetic fixtures; never ship it.
- Native Rust GUI using [Rune](https://github.com/anomalyco/rune), with pinned dependencies and actual input/rendering acceptance tests. Keep GPU/UI dependencies out of the headless workspace.
- The current React/Tauri app is a behavior/compatibility reference, not the development target. Preserve it and original campaign data until verified parity.
- Follow product requirements in `docs/` and track verification in [the migration checklist](docs/rust-migration-checklist.md). The historical Blood plan is superseded. Ask the owner about substantial unresolved product decisions, not routine implementation details.

## Legacy reference tech stack

- Frontend: React with TypeScript, built with Vite.
- Styling and components: Tailwind CSS and shadcn/ui. Use the project's configured shadcn style and component conventions.
- Dockable workspace layout: Dockview (`dockview-react`).
- Frontend state management: Zustand, including Back/Forward navigation history.
- Interactive map canvas: Konva with its React bindings (`react-konva`). Use it for rendering and interacting with imported map images, pins, tokens, fog, grids, and map gestures.
- Rich text editing: Plate (`platejs` and the `@platejs/*` packages). The project uses the Plate registry configured in `components.json`.
- Desktop shell and backend: Tauri 2 with Rust.

## Documentation

- [React](https://react.dev/)
- [TypeScript](https://www.typescriptlang.org/docs/)
- [Vite](https://vite.dev/guide/)
- [Tailwind CSS](https://tailwindcss.com/docs)
- [shadcn/ui](https://ui.shadcn.com/docs)
- [Dockview React](https://dockview.dev/docs/overview/quickstart/?framework=react)
- [Konva React integration](https://konvajs.org/docs/react/index.html)
- [Plate](https://platejs.org/docs)
- [Tauri 2](https://v2.tauri.app/)
- [Rust](https://doc.rust-lang.org/book/)

## Legacy UI implementation

- Prefer Tailwind CSS utilities and existing shadcn/ui components over custom CSS or one-off UI components.
- Extend or compose the project's shadcn/ui components when they need app-specific behavior. Add custom styling or components when the existing patterns cannot meet the requirement.

## Change checks

For Rust changes, run `cargo fmt --all -- --check`,
`cargo test --workspace --all-features --locked`, and
`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`.
Run focused public CLI journeys for new capabilities. For native GUI changes,
also verify the nested GUI workspace and actual interaction/screenshots.
When changing the legacy app, run `pnpm lint` from `ttrpg-gm-cm-app` and fix errors.
Report OS or toolchain blockers explicitly instead of claiming unrun checks passed.
Use a migration branch and commit reviewed, verified milestones; no push or PR until the owner is ready.
