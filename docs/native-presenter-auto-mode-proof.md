# Acknowledged automatic Presenter workspace transitions

**Scope:** D7 native shell lifecycle and one guarded draft. This is actual
private X11 evidence using synthetic data, not physical projector or complete
workspace/display qualification.

## Behavior

Starting a stopped presentation from the GM workspace now enters Presenter
only after the explicit Play is acknowledged, the independent player-safe
frame is accepted, and the matching output ticket/window is authorized.
A delayed, rejected or uncertain Play does not trigger a mode switch. A
repeat Play during active output still raises/restores its player window
without forcing the GM out of a deliberately selected ordinary workspace.

Starting output is a mode navigation, so a dirty local draft first requires
Save/Discard/Cancel. No player window, output ticket or Play request is
created before an explicit successful disposition. Save uses the existing
separate Apply and Save acknowledgements; Discard affects only the local
draft, and Cancel leaves the GM view/working input untouched. An explicit
Stop supersedes a pending Play decision, including while an authorized
Apply or Save is still in flight: drain the existing worker completion,
retain accepted changes/local input, and never dispatch a subsequent
Save or Play. Stop remains immediately available and clears output.

After a verified Stop (including the actual player system-close), a clean
Presenter workspace returns to the previous GM pane/tab arrangement. A
late editor input or unresolved local interaction is retained rather than
discarded to force either automatic mode transition. A failed/unconfirmed
Stop still reports uncertainty with output cleared; it is not treated as an
authoritative lifecycle completion. Neither automatic nor manual ordinary
GM mode switching publishes another public frame.

## Exact actual evidence

The second integrated parity development pair was pinned independently of
the live worktree:

- Host SHA-256
  `647603eab6e113dff1515f3a6cbe1c221b37db5b5475df9da17c27b9335e00c9`.
- Native SHA-256
  `33daafd7e1313c14a19ea57271df7a154e5c11ec94dce5cc51407d837fd166d7`.

[`verify-presenter-auto-mode-x11.py`](../apps/campaign-native/scripts/verify-presenter-auto-mode-x11.py)
completed exit 0 with the actual sibling host, no proxy:
`/tmp/native-parity-d7-rechecked/report.json`, SHA-256
`3ae8a1534cd9bcea5a7c53fab662a46a6e75378a98e21ce6043ddbce0ce815f6`.
Exact verifier SHA-256
`387853af57ebd7cabf031f1317d92af4042e7931e73f515cdd92ca1ddd1a304c`;
shared X11 helper SHA-256
`ca12e58800f15d6a01472f107510e41a740cf52d06ca729611ce4fc1abed993e`.

1. With a saved public NPC cue and an unapplied public-description draft,
   actual Play offered the one-draft prompt. Cancel retained the exact
   draft, GM mode, and no player window. A second pending Play was
   superseded by explicit Stop, retaining the same draft and no output.
2. A deliberate Play/Discard restored the original saved card, opened the
   actual player window and automatically selected Presenter. Pause held
   the card.
3. Manual GM return restored that exact record; repeated active Play
   re-raised its window without changing the GM mode. Staging blank Next
   while paused and revisiting Presenter left held Live unchanged.
4. Actual Stop from Presenter returned to the exact GM workspace.
5. A new private note draft then used Play/Save. The note was accepted in
   the campaign and explicitly saved before output started; the paused
   saved public card was restored and Presenter entered automatically.
   Actual player system-close ended output and returned GM to the saved
   private record.
6. Independent fresh CLI and GUI reopen verified the complete expected
   campaign (only the explicitly saved private note and update timestamp
   changed), untouched second NPC, exact original workspace arrangement,
   stopped paused checkpoint retaining blank Next, and null
   `presentation.live`. Fresh GUI started in GM mode with no player window.

All four held PNGs (before, after active Play, after Next, after saved Play)
have identical SHA-256
`9f98b74279343381c7bc236fac782ee56e1db7d2980de45c0b13252494f5b2d1`.
The independent player tree contained only public content, not the discarded
description or private note.

The earlier same-pair run
`/tmp/native-parity-d7-first/report.json` (SHA-256
`79d7a5c84799854836003802a747b8129865f5b5728cd362c7469ae480f34392`)
reached the dirty Play prompt and Cancel, then the verifier itself threw a
TypeError due to omitting the AT-SPI `GetText` method argument. Its
failure screenshot/tree retain the exact canceled draft, GM mode and no
player output. The corrected verifier observes the exact enabled Text
interface before reading it; no product source or assertion was weakened.

Focused native test executable for the second pair independently passed
`stopped_play_prompts_before_output_and_ack_mode_switch_never_discards_late_draft`
and
`sticky_stop_cancels_pending_play_prompt_and_drains_authorized_apply_or_save`.
The latter covers Prompt, Applying and Saving phases with a real held
serial-worker ticket and no unauthorized follow-up operation.

Reproduce from a pinned default-off sibling pair in the documented private
X11 tool environment:

```sh
/usr/bin/python3 apps/campaign-native/scripts/verify-presenter-auto-mode-x11.py \
  /path/to/campaign-native /tmp/new-presenter-auto-mode-proof
```

The broader existing GUI verifiers explicitly return to GM after observing
automatic Presenter entry when their purpose is private authoring; no
test-only product behavior is introduced. This standalone proof does not
establish a new full-suite pass, visual halo/timer parity, native Wayland,
mixed-DPI or physically connected projector acceptance.

The adapted existing shell-mode and exact sibling lifecycle verifiers also
passed on the second parity pair (same exact executable digests above).
Shell-mode wire `/tmp/native-parity-d7-shell-modes/wire.jsonl` SHA-256
`f130295c9d2f0221fe3d2ba722d308682ca9ffd7b09337759bf452ad98c2ddf6`;
both held PNGs SHA-256
`f32dbef3ee568874a283e32eab1e2f2071a3ee340ae9c9a4175d442eabd6d240`.
Exact saved-only lifecycle report
`/tmp/native-parity-d7-lifecycle/report.json` SHA-256
`588af8ab7b5ddb4454781314f55bf6225a850f783b5b5ae9b50f9188982c218e`.
The direct X11 helper observes exact mutually exclusive pressed mode
states, admits one complete enabled Action and waits for the deliberate
GM return. Timed scripted legacy journeys were adapted with explicit
mode taps; those taps are not individually new automatic-mode proofs.
The full current-suite rerun is still required.
