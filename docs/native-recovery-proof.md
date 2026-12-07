# Native explicit recovery and Close Campaign

The Rust/Rune GM manager exposes **Close campaign** and a separate **Recovery…**
panel. Both use the Rust host through the serial asynchronous worker; no web
frontend or native-side campaign database writes are involved.

## Explicit lifecycle

- **Close campaign** releases the package lock and resets the active campaign,
  workspace, history, and in-memory Presenter state while leaving the manager
  and its host running. An active presentation must be stopped first. If
  authoring or an editor draft is dirty, **Save and continue**, **Discard
  changes**, and **Cancel** are distinct existing lifecycle decisions.
- **Create immutable checkpoint** requires accepted unsaved authoring and no
  unapplied record draft. It writes a new `.campaign-recovery.json` file outside
  packages; the core owns validation, bounds, verification and no-replacement
  publication. No Save, record apply, workspace preference preflush, Presenter
  publication or cleanup is triggered by capture. The campaign remains dirty.
- **Inspect verified file** is read-only. The host returns a bounded summary
  (exact path, campaign identity/title, captured revision/time, source metadata,
  size and SHA-256 integrity digest). The source package path is informational
  only; no source is opened.
- **Restore as detached draft…** is followed by a second explicit confirmation
  bound to the exact verified file digest. Stop presentation and separately
  resolve unsaved/local drafts before restoring; the restore request never sets
  `discardChanges=true`. Editing the inspected filename invalidates the
  consent even if it is later edited back to the same text. A different valid
  file at the same path is rejected by the digest guard.
- Successful Restore adopts a new unsaved campaign identity and original
  record identities, preserving the captured authoring and GM workspace. An
  independent same-revision full raw `campaign.inspect` must agree with the
  mutation acknowledgement; a new empty history, unsaved workspace, blank
  stopped Presenter, and no player window are then verified. A later first
  Save to a new unused package is a separate explicit operation. Restore
  never saves, merges, overwrites, or deletes the source or snapshot.

Native Save/Open recovery dialogs merely fill exact candidate filename fields;
manual path entry remains available. Cancel has no side effects. Whitespace
and Unicode in paths are preserved without trimming or suffix rewriting. A
filename's IME composition survives the elapsed-only Presenter heartbeat;
composition must be finished/canceled before any file operation is submitted.

The worker carries immutable request snapshots with campaign, package,
revision, workspace, Presenter and local draft guards. Successful mutation
acknowledgements are adopted before follow-up queries. Unsupported or dropped
acknowledgements are not replayed; explicit read-only reconciliation is
required where the host remains reachable. Uncertain checkpoint diagnostics
include the captured submitted path, not an editable field. No automatic
recovery, retention, pruning, abrupt-termination detection or power-loss
durability is claimed.

## Reproduce

With a compatible graphics adapter, build the host and native client, then run
the synthetic verifier:

```sh
cargo build --locked -p campaign-cli
cargo build --locked --manifest-path apps/campaign-native/Cargo.toml --features development-fixture
python3 apps/campaign-native/scripts/verify-recovery.py
```

The verifier uses actual Rune input and dialogs with a real host, generates
fresh temporary synthetic campaigns containing a managed fictional map raster,
and checks exact accepted versus local draft behavior. It confirms active
Presenter close rejection, immutable checkpoint/cancel/no-overwrite, close
cancel/discard and writer-lock release, digest inspection/confirmation,
detached restoration and explicit subsequent first Save. Independent CLI
reopen verifies the source records unchanged, recovered exact authored records,
managed raster and stopped Presenter/history, plus immutable snapshot bytes.

Its test-only serial proxy forwards each request once. Disposable fixtures
exercise digest replacement by another valid snapshot, dropped/unsupported
checkpoint results with the exact requested path, unsupported Close/Restore
results and a structurally valid but altered Restore acknowledgment body.
Explicit reconciliation restores authoritative host state without mutation
replay. This proxy is verification tooling only and not part of the product.

Real Rune screenshots: [Digest-bound confirmation](../apps/campaign-native/evidence/native-recovery-confirm.png),
[explicitly saved detached draft](../apps/campaign-native/evidence/native-recovery-restored.png),
[changed snapshot rejected](../apps/campaign-native/evidence/native-recovery-digest-rejected.png).

The locked native default and development-fixture suites passed 158 tests
each, including a Rune path composition regression. Strict Clippy passed in
both configurations, and the complete real-host verifier passed with stable
v23 host and native binaries. Linux scripted native-dialog responses and
Rune rendering are verified; platform-specific desktop dialogs and
automatic crash recovery remain separate work.

The existing native lifecycle and Presenter GUI verifier also passed after
this integration, covering ordinary New/Save/Open, retained dirty drafts,
held/resumed output, OS player close, reset, and checkpoint reopen.
