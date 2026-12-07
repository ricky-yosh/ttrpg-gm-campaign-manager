# Native combined NPC first Save acknowledgement

A new, pathless campaign can be saved with one explicit **Save** while
the ordinary focused NPC's page-wide draft is dirty. The existing exact
whole-owner update and independent post-update readback run first;
the host then saves the new package. The pre-Save mutation acknowledgement
belongs to the previous pathless mount, not to the newly saved mount.

Previously, clean relationship/faction panel cleanup on that package
identity transition prematurely cleared the accepted old ordinary NPC
owner. The Save was actually persisted, but acknowledgement adoption
then incorrectly entered local draft recovery rather than accepting the
exact original page's combined draft. The defect was reproduced on the
historical final development fixture pin in the ordinary lifecycle script
after enlarging the offscreen viewport (original default viewport clipped
the description field). Its fresh package already contained the exact
trusted-guide description. No separate Apply was inserted to hide this
failure.

The correction is narrow: the worker may issue a typed first-saved-path
receipt only for the combined NPC update and previously pathless first
Save. It resolves the literal destination using its canonical parent;
requires the clean saved campaign's same ID, full exact accepted NPC
record and the protocol's exact checked revision increment by one (Save
itself increments the stream revision); and accepts the receipt only
after successful subsequent refreshes with exact independent focused NPC
readback at that post-Save revision. Local adoption additionally requires
the prior pathless mount's exact campaign, owner identity, original
record and revision; an exact new path receipt; exact post-Save current
owner/revision and clean campaign; and no failed, uncertain, unavailable
or unsupported acknowledgement. Clean dedicated panels still unmount.
The earlier accepted ordinary NPC owner is retained only long enough for
the unchanged exact draft acknowledgement guard to compare all locally
submitted fields, generation, owner, mount, epoch and raw note/presentation
data before clearing/rebasing the draft. Missing or mismatched receipt,
wrong post-Save revision or owner, late local input and reconciliation
conditions retain the prior fail-closed behavior. No host protocol,
package schema, other editor, retries or publication change.

## Regression gates

Root compact rebuild: 299 passed (64 actual CLI journeys), fmt and strict
all-target/all-feature Clippy, `/tmp/root-first-save-fix-gates-1796652478.log`.
Nested GUI default and all features each 425 passed + one explicit opt-in
ignored; separate actual stable-host opt-in test passed using
`CAMPAIGN_IMAGE_JOB_TEST_HOST`. Native fmt, both strict Clippy and locked
default/development-fixture builds passed. Final logs
`/tmp/native-first-save-final-gates.log` and
`/tmp/native-first-save-final-opt-in.log` (first opt-in invocation omitted
its specific required environment variable and was rerun with it).
Six-case focused unit matrix exact first Save receipt, absent/wrong
destination, late private input, incorrect revision/owner.
Independent source and final actual proof review APPROVE.

## Actual private Linux X11, sibling host only

New standalone `apps/campaign-native/scripts/verify-first-save-x11.py`
runs real Rune in a private Xvfb/xfwm4/AT-SPI session. No instrumentation,
host proxy, development fixture, original campaign or app test flags.
The verifier requires the exact actual GUI and general CLI sibling
executables (not symbolic links), confirms every child executable and
`serve` command via procfs, and checks immutable SHA-256 before/after.
Every actual click is admitted by two enabled observations then one
AT-SPI action, without action retry; text uses real X11 keyboard input.

- Default native SHA-256
  `0ff552a680629960286ea641c4c079d09d63c9af4ec7136961597009a455bb94`.
- General stable CLI SHA-256
  `cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
- Final report `/tmp/native-first-save-sibling-x11-run4/report.json`,
  exit 0, SHA-256
  `9ea598fc21e60bcabde4c444a91f2d957bc8581ba2c62954dac6908210ee12f8`.
- Ordinary blank launch, no package argument; create synthetic campaign
  and NPC, enter public description and private notes together, set a
  new literal destination and click **Save** directly without Apply.
  Actual clean read immediately displays the exact both fields and
  enabled Edit NPC. Normal GUI and sibling exit, independent fresh CLI
  confirms exact clean persisted owner and public-safe endpoint.
- Explicit reopen the saved first package, mixed public/private draft,
  request Open while dirty, actual unsaved confirmation, Cancel and
  verify retained exact editable values. One combined **Save** without
  Apply, actual clean read, normal process exit and independent CLI read.
  Entire campaign is byte-equivalent as parsed raw JSON to the first
  read except the intended description, note and updated timestamp.
  Fresh native reopen, normal exit, independent raw CLI read again
  exactly equals the retained package read (including fresh stream
  revision, public endpoint and full NPC). Three verified sibling exits.
- First-readback SHA-256
  `d7154e48d53cf62ab07a27f54301efd6adbf5dbabf013e92c09d889407f610b3`;
  retained and fresh readbacks identical SHA-256
  `055423f97c0b7e43b333f3391c0e49fc203f67f382538d7f732a6cd016f8f4e7`.
  Both independent public cards exact expected literal descriptions;
  no private note in the public result.

Historical runs retained: run1 Xvfb path unavailable; run2 initial overly
strict receipt compared pre-Save revision despite documented exact +1
and rejected even while package persisted both values; run3 corrected
actual clean read passed but independent CLI attempt while the GUI held
the exclusive package lock correctly failed. Final run4 respects package
ownership with normal sibling exits before independent reads. No source
change after the exact revision correction (apart from Clippy's equivalent
condition formatting before the final pin).

Actual screenshots (synthetic data only):

- [Mixed draft before first Save](../apps/campaign-native/evidence/combined-save-before-first-save.png)
- [Exact clean first Save immediately](../apps/campaign-native/evidence/combined-save-first-save.png)
- [Dirty Open confirmation before Cancel](../apps/campaign-native/evidence/combined-save-pending-cancel.png)
- [Exact clean retained Save](../apps/campaign-native/evidence/combined-save-retained-save.png)
- [Fresh reopened package](../apps/campaign-native/evidence/combined-save-reopened.png)

Reproduce with actual sibling binary files:
```sh
/usr/bin/python3 apps/campaign-native/scripts/verify-first-save-x11.py \
  /absolute/sibling-directory/campaign-native /tmp/new-first-save-proof
```
Optional Xvfb/xdotool executables can be selected with existing
`CAMPAIGN_XVFB` / `CAMPAIGN_XDOTOOL` verifier-only environment settings.
System Python with Gio/GLib, Xvfb, xfwm4, X11/AT-SPI and ImageMagick are
required. This is private Linux X11 evidence, not physical display,
release distribution, Wayland, macOS or Windows certification.
