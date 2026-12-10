# Workspace action admission during a passive Presenter heartbeat

A real UI defect was found during the comparison/navigation regression audit: a passive elapsed-only Presenter heartbeat deliberately left the GM workspace mounted so local text remained editable, but workspace focus/tab buttons still appeared enabled even while their dispatcher rejected a serial-worker action. This could silently drop user clicks.

The fix makes rendering and ordinary dispatch use one exact workspace-action gate: no blocked operation, pending lifecycle action or pending workspace decision. Workspace action buttons, the direct New Layout / Save as / Rename controls, and recent-tab reopen all reflect the same gate; the tab strip is inert and visually dimmed while unavailable. Their handlers recheck the gate. The local owner editor is not made inert during an elapsed-only heartbeat, and workspace/draft confirmation controls remain separately reachable. This is not a generic action queue or automatic retry. Once the current checkpoint finishes, the user may invoke the newly enabled workspace action; a dirty owner still receives the explicit Save/Discard/Cancel prompt.

Native focused test passed: exact held worker/heartbeat disables workspace actions, leaves the local NPC editor active and unchanged worker ticket. Complete native all-feature locked workspace: 561 passed, two ignored; format, strict all-target Clippy and locked default-off build passed. Headless locked all-feature workspace: 327 passed including 70 CLI; format and strict all-target Clippy passed. Independent source review caught the direct layout toolbar bypass; all three named layout actions were then routed to the common State dispatcher and disabled, as was the recent-tab reopen affordance and handler; final review approved.

Final actual private X11 proof used a fresh two-pane fictional package and exact pinned host SHA-256 `977b478bf384890e525e85e6e6b988d14294c3346a9e6c54c95180d33e876edf`, native `7b48d568ae42262d43ea676d5e4af9da8cc72eff82e064a306974864071d0d63`. It pre-stages a public synthetic NPC, opens the Session-focused fixture and plays/pauses once. The proxy forwards a genuine heartbeat and retains its successful response until the explicit release file. During that interval, exact Focus, tab and Close buttons are visually disabled and expose no click action; no workspace action is sent. The actual focused private Quick Capture editor accepts a literal via X11 keyboard input; its editable text and focus are observed while the wire remains unchanged. On response release, the exact Focus becomes enabled. One click opens Save/Discard/Cancel; Discard produces precisely one successful Focus workspace request. The independent reopened raw campaign/history and workspace readback pass. Held Player PNGs are identical, private canaries absent, and explicit Stop leaves no live Player. No owner update or campaign Save.

Evidence `/tmp/native-parity-workspace-heartbeat-check/gui-heartbeat-v7`: report `d539b0cd61d9de37216ce6eab8b260f047d5d5d5bd8c2a821c6f440502b236b9`; wire `d6acd9fd63069da786507adc0b6e54087b36efbad86555dd637d340c72dd057a` (41 closed matching-ID successful pairs, three heartbeat pairs and one workspace action); held admission `03012198e9c5d0aa3ee05f835f437d3de3aa979a70d8b9d1a516f1ef3985868a`; tree `b4aec8d9aefd668b44639aee1963dff3f903f0f9326b5d4b99bb35e0da99a5d0`; held GM screenshot `020f6dcedd382bbd88ba482ad626d7962e6e3b7a555292b3262586c75caea5e5`; held Player PNGs both `b675dcdadde3a132101913c269201df71806bae8c6c8de42b977b71204852f72`; actual verifier `2de3fa3e5dd22022e6c76667ae9e07925f5ae230887ca5c4e386a16109c19e1f`. Independent evidence review approved v7. Prior attempts are preserved: Session fixture lacked the NPC stage button (fixed by pre-staging); initial empty Rune text input only exposes Text after literal typing (fixed exact focused empty counter and real input); four-pane viewer clipped the field (two-pane synthetic layout); v6 had completed the GUI/raw/held proof but final allowlist omitted the initial campaign.open. V7 explicitly requires one campaign.open and one workspace.apply, and fully passed.

The separate actual deferred-GM-navigation and recent-GM-tabs registered cases passed against this exact candidate. Keyboard-split and draft-navigation registered regressions encountered transient verifier/read or action-admission failures; diagnostic attempts are preserved, not counted as passing. The visibility-comparison stricter journey reached correct draft prompt after explicit navigation but later actions encountered admission failures: these remain separate from the held-heartbeat proof. This is a bounded synthetic X11 verification, not proof of every workspace flow or physical projector/release qualification.

The portable registered verifier accepts the registry's exact CAMPAIGN_HOST environment as well as the direct CAMPAIGN_HOST_BIN override. After the product commit, a fresh selected-case wrapper run passed in 33.07 seconds with the same exact pair and 41 matched successful pairs, one Focus and exact fresh readback. Wrapper report `e02401056d3339ec4288d723f0f266714fa2a56b3fb74cd07a5c6b771e94b546`, direct report `ba409189dfdd31ac82aaa7cb79b5d156052c52f25f7a753747be924e1f37902f`, wire `ad8ef6c00d3612f441c6069264f3f186a14ad060a249a0ab813beb69957c9829`, tracked verifier `917f7310a11c8c692d690cd192241d55629a20641bedf9f791f100dcbf0b4c14`. Evidence `/tmp/native-parity-workspace-heartbeat-check/gui-registered-final`. The earlier wrapper attempt before tracking the new verifier was correctly rejected by the runner's manifest guard and never ran the GUI.

## Feedback for a stale workspace action

The existing disabled-control and no-dispatch gate remains authoritative.
If a stale workspace callback arrives while the sole blocker is an exact
elapsed heartbeat or automatic recovery checkpoint, the GM footer now
explains that the workspace action was not sent and can be attempted after
the checkpoint. It does not queue or replay the mutation. Other pending
decisions, modal state, conflicts or operational blockers retain their
higher-priority status.

The final exact isolated source passed the three focused workspace action
tests, including both held checkpoint types and a pending-decision
non-overwrite test. Full native suite: 633 passed, zero failed, two ignored;
native fmt, strict Clippy and debug build, root fmt/all-feature tests/strict
Clippy all passed. The first test-only compile failure (workspace status and
action lack PartialEq) was corrected using the exact debug snapshot and
explicit get/no-pending assertions without changing production types.

The existing real held-heartbeat X11 regression passed on native
`f2c6f97829ffae5c8f60723c2a376492dbfb3b0e6f15620b064c526efa1cea0f`,
host `115cff5a0e224da6478324e3e3388ebd7b49f676d21a5cd4d4e4554dc733d770`.
Independent audit confirms disabled layout/navigation controls while a real
successful heartbeat ACK is held, zero workspace mutations while held,
exact focused local Session text, one Focus request ID29 after heartbeat
ACK ID28, 41 unique matching successful pairs, exact held Player pixels
and private canary isolation, and fresh raw/history/workspace readback.

Report `50130f2e7c2bdb8859a921c03453ecd8269eb077cb3f6ab459baecb38dcecda0`;
wire `15970f6a2ea9d27cd217b245ec374147d091086e19d15ee2a3a063fe7fc948c4`.
Evidence: `/tmp/native-parity-workspace-feedback-v2/gui-evidence`.

The actual GUI proof does **not** force dispatch of a disabled or stale
control: the feedback message itself is verified by the deterministic State
tests. The actual proof independently establishes that the normal guard and
permitted local editor input still work. No physical hardware or full suite
release claim follows.

## Local layout-name input during the exact checkpoint

The extended actual journey exposed a separate defect: the whole toolbar
was inert during an elapsed-only heartbeat, so the local Layout name
field could not accept focus even though it is not a host mutation.
The narrow fix keeps the toolbar mounted and interactive only for the
exact exclusive heartbeat or lifecycle-recovery checkpoint. Every
authoritative toolbar action remains individually disabled, including
Recently closed, and pending workspace confirmations retain their own
normal decision guard. No workspace action is queued or replayed.

The exact isolated source passed 635 native tests (zero failed, two
ignored), including real Rune local-input coverage for both checkpoint
types and the normal confirmation Cancel path; native format, strict
Clippy and locked default-off build passed. Headless all-feature tests
passed (332), with root format and strict Clippy; both combined-source
format checks passed. The final
combined candidate's full checks remain a separate release gate.

The extended real X11 verifier passed on native
`693aedeee32144ef0864abfeec719325b426f4a629fc58ff61f6f8f4872a56f8`,
host `115cff5a0e224da6478324e3e3388ebd7b49f676d21a5cd4d4e4554dc733d770`.
Independent evidence review verified the exact editable and focused
local layout-name literal, GM X focus, genuine heartbeat still held,
and all authoritative toolbar actions disabled. The original Session
input remains functional; 41 matching successful wire pairs close with
exactly one workspace Focus after release and explicit Discard, no
workspace mutation while held, exact fresh raw/history/workspace
readback, and stopped presentation with null live output. The held
Player rasters remain identical and private content absent.

Evidence `/tmp/native-parity-workspace-toolbar-input-v2/gui-evidence`;
report `e2a0876554081febfe53f6c4ab44d59846c4592f1fad80445c14f9a430c50ee5`;
wire `7d8b50ffaa27c4a9aad68def02847668afdcbe3e6a95cf0a001095ae05822aea`;
held local input `d600556e66d4bdb8dccdc57462a01dfddb020ece52990342de0293302baaa877`;
verifier `d37d51cb58a05fec220a1fb023790f2898caa4d775874f72f4cfa11d33ed2fc8`.
This is synthetic Linux X11 evidence, not physical projector acceptance.

## Settled post-heartbeat Discard admission

A later strict clean-source runner case on optimized 10787c1 failed
after the post-ACK Focus opened the draft modal: the AT-SPI Discard
call returned true but no semantic workspace request was sent. The
draft prompt and both literals remained intact; successful natural
heartbeat traffic continued. This is consistent with an uncertain
admission across a natural heartbeat, not demonstrated authoring loss.

The corrected verifier waits read-only for the next genuine natural
heartbeat ACK, then requires exact enabled modal Discard, source pane,
both draft literals, current action/ref/geometry, GM X focus and
closed unchanged nonheartbeat wire. It performs one physical click
inside the bounded exclusive observation window, never retries a
semantic action, and retains all original held and final assertions.

The exact optimized [10787c1 pair](native-10787c1-optimized-stage-proof.md)
passed the corrected journey. Independent audit verified 39 unique
successful paired requests, genuine held heartbeat 26, the three
disabled workspace controls without click actions, both local
literals retained, natural heartbeat 27 as the bounded admission
anchor, one physical Discard and exact workspace Focus 28, and
Stop 37. Held Player screenshots were byte-identical and the actual
public tree contained no private canaries. Three independent full
Inspect responses agree exactly; the fresh-host source assertions
verified entire baseline/history/workspace and stopped/null Live,
though that fresh response body is not separately retained. Independent
read-only copy inspection matched the persisted workspace/checkpoint.

Evidence `/tmp/native-parity-10787c1-heartbeat-discard-admission-actual/evidence`;
report `fbfca3d537b64802e9d945b55fefe722f355e72b639d757d4db2f88e407e7d60`;
wire `553aca3d5bdac8d96e17cf2dd3f104d51f1c3322703a4710062d507a19d59366`;
admission `856d4d0b461096599bc242d65734b1d56988f4f0df7020f05f30ad0e716ed471`;
verifier `e824361fec9b6924500c0b1160bae30379649758aa7abf7b7acd967306f1e5ae`.
The original failed strict-runner result remains preserved. This is a
separate synthetic X11 proof, not evidence every heartbeat race is
impossible or a physical-display qualification.
