# TTRPG GM Campaign Manager

A local campaign manager for in-person gamemasters: prepare and review session
notes, manage linked records, work with maps, and show explicitly authorized
content in a separate read-only player window.

## Active development: native Rust

The `rust/native-migration` work replaces the React/Tauri application with a
standalone Rust/Turso core, typed JSON-RPC and application CLI, shared image
preparation, and a pinned Rune native GUI. Linux is the first release target;
Windows and macOS acceptance follow later. The replacement is still under
verification, not a qualified release. The legacy application and original
campaign packages remain preserved until parity and compatibility are verified.

From the repository root, build and run the native development application:

```sh
cargo build --locked -p campaign-cli --bin campaign
CAMPAIGN_HOST="$PWD/target/debug/campaign" \
  cargo run --locked --manifest-path apps/campaign-native/Cargo.toml --bin campaign-native
```

Use synthetic campaigns or verified copies for migration testing, never the
only copy of an original campaign. A `.campaign` package is a folder containing
its embedded database and managed assets; use the native application's explicit
Save and verified Save Copy workflows rather than treating the database alone
as a backup.

## Documentation

- [Development commands](docs/development.md): native-first build/run/check workflows and legacy reference commands.
- [Headless development](docs/headless-development.md): general CLI, typed JSON-RPC, campaign packages and verified capabilities.
- [Native GUI development](apps/campaign-native/README.md): implemented native workflows and actual interaction verification.
- [Native Rust migration checklist](docs/rust-migration-checklist.md): requirements, evidence and outstanding gates. This is the current parity ledger.
- [Native cutover readiness](docs/native-cutover-readiness.md): verified current local Linux candidate, retained regression failures and outstanding owner decisions/release gates.
- [Headless core, CLI, and Rune plan](docs/headless-core-plan.md): active migration architecture and historical context.
- [Linux distribution staging](docs/linux-native-distribution.md): staging-only package proof and remaining release/notice checks.
- [Puzzle runtime feasibility](docs/puzzle-runtime-feasibility.md): research for the still-undecided optional TypeScript mini-game runtime and GM interaction architecture.

The project license is [Apache-2.0](LICENSE). Third-party notices and release
qualification are separate gates. The development diagnostics executable is
opt-in and is not part of a distribution build.
