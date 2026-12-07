# Native automatic accepted-authoring recovery

The owner approved bounded automatic snapshots separate from explicit Save
and session-only Undo/Redo. The core/CLI milestone is `c02472b`. The native
host worker schedules a snapshot about three seconds after the first
new dirty accepted revision (not after every keystroke), capturing the most
recent accepted revision when admitted. Another accepted revision schedules
another attempt. Local camera/directory checkpoints settle first; the
passive result does not replace the live editor model or refresh its records.
A rejected dispatched snapshot is visibly reported and not silently replayed;
future accepted revisions can schedule new snapshots. Five private verified
candidates are retained, including prior candidates after Save or Discard.
Discovery is not an assertion that a particular earlier session crashed.

The GM explicitly opens Recovery, selects **Find automatic snapshots**, selects
a candidate, inspects the verified file, and confirms **Restore as detached
draft**. Nothing is automatically opened, merged, or saved. Unapplied local
editor buffers are **not** captured by this historical accepted-authoring slice. The subsequent [unapplied local buffer recovery](native-unapplied-recovery-proof.md) adds bounded copy-only private review fields independent of accepted authoring. Undo
and Redo are not persisted. No Presenter checkpoint is captured or republished.

## Evidence

- Core workspace format, locked all-feature tests (302 total, 65 public CLI
  journeys) and denied-warning Clippy passed. Independent review and fix
  covered bounded retention, corrupt candidates and abrupt staging cleanup.
- Native nested workspace default/all-feature tests passed (441 each, one
  opt-in ignored), strict default/all-feature Clippy and format passed. The
  real current host discovery classification was exercised using the exact host.
- Independent native review found missed admission during pending local
  scroll/camera, ordinary blocking adoption, missing read-only classifier and
  unnecessary post-checkpoint refresh. All were corrected. The limitation
  of unapplied editor buffers remains explicit.
- Actual ordinary private virtual X11, exact sibling default-feature binaries,
  no proxy: created and explicitly saved a synthetic campaign, accepted an
  unsaved NPC, waited for the immutable automatic snapshot, killed both
  processes abruptly, independently reopened the original and verified it
  unchanged, restarted blank, discovered/inspected/confirmed the checkpoint,
  restored a detached dirty campaign, explicitly saved it, and independently
  reopened both packages to verify original identity/content and new detached
  identity with exact recovered content. Snapshot hash remained unchanged.
- Exact host SHA-256
  `db14375c831c81ca49aa8c9cbfb6dcea5ee3a61c4ec567582c2a8741b78621c0`;
  native SHA-256
  `65bdae5dcc43ff59db824ccd3f0b9686edb79c8af43c04ac01fa5db658419e3e`.
  `/tmp/auto-recovery-gui-proof/report.json` SHA-256
  `8f30808df6732a835786e73722d547e56cde31cbc6032daeeadfc23c9fcebd9d`.
  Screenshots include `accepted-unsaved.png`, `automatic-discovery.png`,
  `restore-confirmation.png`, and `restored.png` in that directory.
  The repeatable verifier is
  `apps/campaign-native/scripts/verify-auto-recovery-x11.py`. Isolation
  explicitly uses synthetic packages and a private XDG state root.

This is not physical Linux hardware, power-loss, Windows/macOS, original
owner package, or final optimized distribution qualification.
