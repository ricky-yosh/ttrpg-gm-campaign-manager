# Native local-only Edit entry and dirty-layout confirmation during an elapsed checkpoint

An exact outstanding Presenter elapsed-time checkpoint occupies the serial
host worker. It may not change a campaign record, workspace destination,
saved package, Live/Next selection or the current accepted editor owner.
Ordinary private local typing was already retained while it was in flight.
However, several ordinary page Edit buttons used the general authoritative
worker gate, so a click could be made in a stale enabled frame and then
silently fail to enter the local editing mode.

The new local entry gate is restricted to a clean ordinary GM page and
either the ordinary idle gate or the **exact** accepted elapsed-only
checkpoint ticket/attempt/path/host/campaign/revision/presentation/mode
guard. No other worker may borrow this exception. Existing exact page
owner and editor-incarnation checks remain in place. Stop, uncertainty,
recovery, dialogs, modal scope changes, dirty/composing fields, gestures,
pending scroll/camera/resize and stale scope are not admitted. This is
only local Read → Edit for NPC, Item, Thread, Location, Faction and
Inventory. NPC's existing local heartbeat behavior is retained within
the now exact entry gate. Item and Thread retain their new scoped
read/edit mounts. Session Quick Capture/read mode is unchanged; its older
generic entry callback does not yet carry the same explicit page scope,
and no broad admission is granted.

Read Edit controls and authoritative history/commit controls have
separate admission. Local editor fields use existing exact lens scopes;
while the checkpoint is outstanding, Apply, Cancel and campaign history
remain blocked. No host request, deferred mutation, retry or implicit
Save is triggered by entering the local draft. After the exact elapsed
acknowledgement, the same focused owner and dirty local input remain
available for explicit review. The existing exact heartbeat adoption
already changes only the elapsed value and retains current local status;
its failure/reconciliation behavior is unchanged.

An already dirty named layout can also display its **local**
Save/Discard/Keep Editing choice during that same narrow elapsed-only
checkpoint. The exact current palette epoch, filter, existing alternate
layout ID, current workspace revision and dirty status must match; IME
composition and stale choices are refused. Both the exact row action
and keyboard Return use the same admission. Only a local confirmation
is created; clean switches, record opens/searches, manager commands,
and all confirmed writes remain authoritative-worker gated. The prompt
explicitly says to wait for the outstanding checkpoint, and Stop stays
available. After the exact accepted acknowledgement, a user may
explicitly choose Save/Discard; no disposition is queued or retried.
The standard workspace confirmation path and global worker/report
gates are unchanged.

## Scope and reproduction

The new verifier `apps/campaign-native/scripts/verify-local-elapsed-edit-x11.py`
runs actual Rune X11/AT-SPI using exclusively a fresh synthetic campaign.
A pass-through test proxy sends each original host request exactly once
and holds only its real elapsed acknowledgement while the user gesture
is exercised; no forged response or host mutation is introduced. The
verifier requires the exact pinned general native and CLI executables,
a private Xvfb/xfwm4 and D-Bus/AT-SPI session, system Python with Gio,
xdotool and ImageMagick.

```sh
CAMPAIGN_NATIVE_BIN=/absolute/path/to/campaign-native \
CAMPAIGN_HOST=/absolute/path/to/campaign \
/usr/bin/python3 apps/campaign-native/scripts/verify-local-elapsed-edit-x11.py \
  /tmp/new-local-elapsed-proof
```

Not a physical display, IME input method, Wayland, macOS or Windows
release qualification.

## Verified exact final native proof

Default native SHA-256
`3954b95c98f823a37ebedc4cd8b1bf0f781cd9b56a99f554bcc3e31411a59f90`;
stable general host SHA-256
`cecef426f63ee0fadd20c1624c5f6cd2c031d0561dea1ca50b196b68cd3dc6bf`.
Both native feature configurations 436 passed + one separately passed
explicit stable-host opt-in; strict Clippy both configurations, fmt and
locked builds. Root compact checks 299 passed including 64 real CLI
journeys, strict Clippy and fmt. Independent source and final actual
evidence review APPROVE.

Final actual private X11 `/tmp/native-local-elapsed-edit-final2` PASS:
report SHA-256
`f8ffb89b3e0b350e932a530fd935f0f888e98e33074930a373ce411d0d41adf9`,
wire SHA-256
`5d6b1e1b334c3c8c11ff9a6010639ca5a94eee86c5a5cd37277abf6083b8a868`,
held-action measurements SHA-256
`c953518df00f43181c3fb98f801b37b019a358a38a3b212c416566ca5e411e4c`.

For each of six exact owners, an actual host elapsed ACK was held, the
physical single **Edit** click admitted, and real local text entered.
The accessible editable field has the exact value and focus during hold
and after the corresponding ACK. History, Apply, Cancel and campaign
Save are blocked while held and no intervening owner/query/workspace
operation is sent. After acknowledgement a fresh elapsed checkpoint
synchronizes a single explicit post-ACK Cancel; no automatic action
retry. The accepted original read owner is preserved. The palette
opens locally during a separate held ACK, types the exact alternate
layout filter, and actual keyboard Return creates the correct
disposition prompt; no host call, Save/Discard disabled, busy text
visible, Stop available. On release one explicit physical Save and
switch request is sent immediately after the exact ACK.

64/64 paired successful responses; exactly five workspace Focus actions
to the five other accepted tabs (4–8) and one exact SwitchLayout
layout9, disposition Save. No campaign mutations, owner updates, history
or save outside the already seeded fixture. Independent fresh CLI whole
campaign is exactly unchanged; workspace status exactly equals the
accepted last response aside from fresh stream revision 1. Private
player-safe held image before/after SHA-256 identical:
`9f98b74279343381c7bc236fac782ee56e1db7d2980de45c0b13252494f5b2d1`.
Final Stop during separate held ACK clears the actual player window
immediately and sends the serialized Stop only after the ACK; fresh Live
is null. The public frame never includes local private input.

Earlier actual run1 passed all phases on semantic-identical preceding
pin `926c77ffd9abf769a64a32f7c2fd87e2a2e1ab80529c5d07f4deaa387a0ce0e6`;
report `e99902a3d8f1bf5316ccf74d615cec7708b3d6d8c59ca04fd50a44f363bc8af3`.
Strict Clippy required grouping the two independent item read admission
flags into a typed structure, with no behavior change. Intermediate
final exact pin run captured successful NPC/Item/Thread/Location
held/ACK edits but failed an unsynchronized post-ACK Location Cancel
during the next worker interval; the exact dirty input remained, no
mutation. This intentional blocking scope is unchanged: final2
synchronizes each one Cancel gesture with an actual fresh elapsed ACK,
without retry or weakening. Prior failed trace remains in
`/tmp/native-local-elapsed-edit-final`.

Actual synthetic screenshots:

- [NPC local Edit while held](../apps/campaign-native/evidence/local-elapsed-npc-held.png)
- [Item local Edit while held](../apps/campaign-native/evidence/local-elapsed-item-held.png)
- [Thread local Edit while held](../apps/campaign-native/evidence/local-elapsed-thread-held.png)
- [Location local Edit while held](../apps/campaign-native/evidence/local-elapsed-location-held.png)
- [Faction local Edit while held](../apps/campaign-native/evidence/local-elapsed-faction-held.png)
- [Inventory local Edit while held](../apps/campaign-native/evidence/local-elapsed-inventory-held.png)
- [Dirty alternate layout local prompt during held ACK](../apps/campaign-native/evidence/local-elapsed-palette-held.png)
- [Same prompt after ACK, explicit disposition enabled](../apps/campaign-native/evidence/local-elapsed-palette-ack.png)
- [Held player before](../apps/campaign-native/evidence/local-elapsed-held-before.png)
- [Held player after](../apps/campaign-native/evidence/local-elapsed-held-after.png)
