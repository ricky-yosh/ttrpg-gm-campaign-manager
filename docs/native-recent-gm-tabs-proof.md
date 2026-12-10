# Exact recent GM tab selection

**Scope:** bounded E2 / UX-10 native workspace parity. This proof uses private
Linux X11, disposable synthetic campaign data and the actual Rune GUI and
sibling Rust host. It is not a physical-display, original-package or complete
workspace parity qualification.

## Behavior

The existing private, bounded `recentlyClosed` history is reused without a
storage migration. The ordinary Reopen latest action and keyboard shortcut
remain available. The GM-only **Recently closed** control opens a list in
newest-first order with record type, current name, named layout and retained
tab identity. The new typed `workspace.apply` action
`reopenRecent { layoutId, tabId, disposition? }` resolves the exact retained
visit rather than guessing by name or list offset. It preserves the remembered
view position, chooses the retained pane if still present, and uses the
existing explicit dirty-layout decision when crossing layouts. Missing,
ambiguous or already-open targets cannot reopen a different record.

The native selector admits only an exact campaign/package/host generation,
mode generation, campaign/workspace revision and local menu incarnation.
Closing/reopening the list invalidates old row callbacks even if no host
revision changed. Unavailable historical entries are disabled. Opening an
entry respects the existing one-draft Save/Discard/Cancel flow; it does not
revert accepted campaign edits or stage player content.

## Exact verification

The first integrated parity development candidate was pinned independently
of the live worktree:

- General host SHA-256
  `87e65686fa363a135aaeb6f7741524761861803be3d93fa06e283d3ea59f5c8d`.
- Native SHA-256
  `8fdb3466f2775c0682c6dfb0a605ac68f57b560d0d126a2d0b46b4a3804be9e9`.

The no-proxy actual journey
[`verify-recent-gm-tabs-x11.py`](../apps/campaign-native/scripts/verify-recent-gm-tabs-x11.py)
completed exit 0 at
`/tmp/native-parity-recent-physical/report.json`, SHA-256
`f43f9ed4c55abfaae3db990a9a6fce8001e33647692dc3a14ad0795cd2fa8d6f`.
The exact verifier SHA-256 is
`298a3cdb3d84040e3ce042cbff0f72ea59d713d71f4c30a2bf716933214d1a9a`;
the shared direct X11 helper SHA-256 is
`5b73689861b88d448988df01c19831a4996f73a8abc2308bc21a20e9ff53c259`.

- Real GUI tabs for two distinct same-name NPCs were closed in order while
  an independent player-safe card remained paused.
- Both exact recent entries were visible with distinct tab IDs. Selecting
  the **older** tab from the list with a third NPC's unapplied draft triggered
  Save/Discard/Cancel. Cancel kept the exact text; another deliberate
  selection and Discard restored the older NPC's private note, not the newer
  same-name record. The newer tab remained in the recent list.
- The before/after player PNGs have identical SHA-256
  `2feb73037e703b36de365120ee8a405f4dc1d5c0abf08db453037eda3e966618`.
  The separate player accessibility tree contained no private note canary
  or editable control.
- After normal Stop/close, independent CLI readback preserved the complete
  original synthetic campaign and exact reopened tab 3 view position
  (`filter: "remembered-first"`, both scroll offsets zero), with only
  newer tab 4 remaining in the recent history. The independent GUI reopen
  showed the exact private note and did not create a player window. Final
  fresh CLI readback matched the preceding workspace state exactly; stopped
  Live was null. No original campaign was read.

### Retained earlier failures and disposition

Two earlier runs used the **same unchanged executable pair**. Their failures
are not erased:

| Exact report | Observed failure |
|---|---|
| `/tmp/native-parity-recent-first/report.json`, SHA-256 `7daf686eaebe87963a2e915d7dd132c4dc96cd00906fb10987645e70d7221ad9` | Reached both exact rows, selected older tab, Cancel retained exact working draft. Immediate AT-SPI reopen toggle after Cancel did not open. Failed screenshot/tree show intact draft, same workspace revision and visible closed menu. |
| `/tmp/native-parity-recent-rechecked/report.json`, SHA-256 `8d9c4f19bff210f69c3cbc0cf49d8b7cb9fca430dcd163c33c31d7b1e4249b5b` | Physical menu toggle opened; subsequent AT-SPI row activation did not produce prompt. Failed screenshot/tree show both enabled exact rows and unchanged working draft/workspace. |

The passing verifier requires the completed Cancel receipt and observes the
fresh exact enabled control and screen extent within the actual GM window
before **one** physical X11 click per menu/row action. It does not retry an
already dispatched action or weaken record identity, draft, held-pixel or
readback checks. No native source was changed between these runs. The narrow
physical journey establishes this workflow; it does not establish that every
AT-SPI activation is reliable under remount/elapsed checkpoint contention.

### Automated checks

- Core exact recent selection and cross-layout disposition tests passed,
  including nonlatest restoration, preserved position, unavailable and
  ambiguous identity rejection and unchanged state.
- The CLI journey
  `exact_recent_gm_tab_reopens_nonlatest_duplicate_name_without_public_or_authoring_changes`
  passed after correcting its elapsed-time assertion: paused output accrues
  elapsed time, while every other Presenter field, including revision and
  frames, must remain equal. The original all-feature test failure was
  19→133 ms elapsed only. The corrected exact test passed in the targeted
  all-feature run and the default-feature CLI suite. This is not a claim
  that the entire integrated workspace run was green.
- Native
  `recent_gm_tabs_are_private_scoped_and_missing_targets_are_not_admitted`
  passed: missing/puzzle/ambiguous targets, stale host/mode and previous
  menu incarnation cannot admit a row.

Reproduce from an exact default-off sibling pair, using the private X11
tool environment documented in the [native application guide](../apps/campaign-native/README.md):

```sh
/usr/bin/python3 apps/campaign-native/scripts/verify-recent-gm-tabs-x11.py \
  /path/to/campaign-native /tmp/new-recent-gm-tabs-proof
```

Additional independent GM windows, broader whole-shell UX and physical
platform acceptance remain outside this bounded proof.

## Exact 22671de optimized direct-sibling retest

The original frozen 133-case recent-GM-tabs run stopped waiting for its
two recently closed rows after one menu click. Its failed tree retained
the exact current NPC local draft, both tab identities in the closed
menu count, and held Player output. The older click observation did
not bind the dispatch to the newly adopted checkpoint; this does not
establish a product mutation or data loss.

The corrected direct unproxied journey verifies the exact current-NPC
automatic recovery field and full GM workspace owner/recent identities,
then observes a naturally adopted new elapsed label, two stable current
target/ref/status/geometry/hit observations and exact selected owner.
Each menu or row action is one physical click, without action replay.
The actual six admissions at elapsed 11/16/21/26/31/36 seconds cover
opening the two-row menu, exact nonlatest row, explicit Cancel
preserving the draft, renewed user-directed selection and explicit
Discard, then the one remaining menu open/close. Exact fresh reopening
preserves the older tab's filter and the other closed identity. Both
direct actual native parent / exact sibling host lineages are verified;
no relay or replay is introduced. The fresh raw campaign equals the
original synthetic baseline, and readbacks and held Player rasters/
public trees are byte-identical where required.

- Release host `586b3fa090f6dd42223746cca044489c352e64c72564b99a73259d3a4b2b5e24`; native `682b63b9d2f2dfbb7849d196203a08bb46b6e82301b440f297383b625a7608a4`.
- Exact verifier `06835ed2d7b08529b8dca0ea53cea17e2f0621b8071c2d31926b29ccbd617e47`; evidence `/tmp/native-parity-recent-gm-tabs-final-retest/evidence`.
- Report `bdb75722239245111e2b68d4b1bf9fddf7be2b0a9cba6ac87411816544c249ad`; admission `b9f60632c3a88e5905e0972323362813881595b8268f9324fec02b6eaf486a6d`.
- Both durable readbacks `fda5c38e667277a40a4e802898a2a727e1b4da3143b2436a3c77bef6ef770cf0`; held PNG `2feb73037e703b36de365120ee8a405f4dc1d5c0abf08db453037eda3e966618`; held public tree `dc2ac484edd3a05a596d65610a8138d70b1cece171baf14d555cb543e36e6eb5`.

The exact corrected verifier passed and was independently reviewed.
The original frozen failure is retained; no full aggregate or physical
projector qualification is implied.
