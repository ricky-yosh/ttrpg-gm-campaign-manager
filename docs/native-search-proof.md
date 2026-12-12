# Native record search acceptance (Linux)

The GM toolbar **Search** opens its independent workspace record-search
directory. The query is read-only and bounded by bytes, terms, and page
size. Results distinguish exact record kind/ID and lifecycle status, with
location ancestry for same-named locations. Choosing a result uses ordinary
guarded workspace navigation; archived owners open read-only and require
Restore before editing/staging. Search examines record names/titles and
location ancestry, not GM notes. It does not stage, reveal, save or modify
a record or the player frame.

This is an actual native Rune scripted renderer journey, not a screenshot
mock or compilation-only result. It uses one fresh disposable synthetic
package, the real CLI host, normal native open/search/filter/input/result
controls and a pass-through wire logger. It records multiple rendered widget
trees and sampled screenshots. After the GUI exits, a separate CLI process
checks the exact saved campaign and Presenter checkpoint and the focused GM
workspace destination.

## Reproduce

```sh
cargo build -p campaign-cli --locked
cargo build --manifest-path apps/campaign-native/Cargo.toml --locked
CAMPAIGN_HOST="$PWD/target/debug/campaign" \
  apps/campaign-native/scripts/verify-search.py /tmp/native-search
```

The synthetic fixture has an identically named NPC and three location
children under North Pass, South Pass and Archive Grove. The Archive Grove
parent and child are archived. The locations' private notes contain distinct
canaries; the saved paused checkpoint retains a public NPC Live cue and a
distinct location Next cue.

The journey proves:

- Active all-kind search lists the three exact active matches, with distinct
  North/South ancestry. Restricting the kind to Location lists two.
- Opening the South result displays only its accepted editable dossier.
  An unsaved local name draft blocks search navigation; explicit Discard
  restores the original name without editing a record.
- An ancestry query uniquely finds and opens the exact North location.
  Searching for its private-note canary returns no matches.
- All lifecycle scope includes the archived same-name child; Archived scope
  includes only that exact historical result. Its private dossier is
  read-only, Restore is available, and archived Stage is disabled.
- Six explicit search queries and six exact workspace Open actions are the
  only search and navigation operations. The wire allows only the documented
  read queries and the explicit campaign open / workspace actions; there is
  no record mutation, Save or Presenter action.
- Independent CLI readback confirms exact value equality of the entire raw campaign JSON,
  exact prior stopped/paused checkpoint (distinct held Live and Next),
  no active player frame, and the exact archived location focused in GM
  workspace.

This verifies the existing Search directory, not completion of the proposed
global command and layout-switcher palettes, every shortcut, physical player
display or platform accessibility certification.

## Evidence

The exact c091363 native build (SHA-256
`27e6f0d371de0a3dae08dce45200c83d6842d211077464930f06e000f8c0a9dd`)
and compatible immutable host (SHA-256
`deec4122b88306bbcc47de2a09666d692afb5adcda05b5dbd3ba88605f5010fd`)
were used for this acceptance.

Synthetic GM screenshots:

- [Same-name active results](../apps/campaign-native/evidence/native-search-duplicates.png)
- [Dirty dossier stays mounted](../apps/campaign-native/evidence/native-search-dirty.png)
- [All lifecycle results](../apps/campaign-native/evidence/native-search-all.png)
- [Read-only archived destination](../apps/campaign-native/evidence/native-search-archived.png)

## Exact 22671de optimized actual Search retest

The original frozen 133-case development-replay Search case exited 1
when a scheduled Search action following Cancel/unsaved dossier handling
did not mount the query control. Its independent adjusted replay also
failed before a second confirmation appeared. The old renderer evidence
and both failures remain preserved. The product data was not mutated by
either failure.

The stronger actual X11 verifier opens the same disposable synthetic
campaign using the exact optimized GUI/host pair with a private transparent
one-to-one relay. It proves the same six ordered query and workspace Open
actions, exact visible Location/NPC active labels and North/South path
distinction, filtered NPC absence, private query zero results, all-scope
archived/Grove labels, archived Open read-only and disabled Stage. The
first actual guard Cancel closes its modal and retains the exact typed
draft; the exact private automatic recovery receipt is then acknowledged
with no pending wire, two stable current Search observations precede one
second Search action, and one explicit Discard continues to the search
directory. No semantic retry, record mutation, implicit Save, Play or
heartbeat occurs. Fresh exact raw campaign and archived destination match
the expected sustained state; the prior paused checkpoint is identical,
presentation stopped with null Live endpoint and public results private-free.

The actual v1 run passed. V2 restored the original missing GUI-visible
assertions with five exact tree witnesses; it reached the archival result
and normal native exit but failed an overstrict process-reap check (relay
was exited, left as a zombie by the container, exact host already absent).
V3 verifies the original exact relay/host PID start identities, accepts
only an absent process or matching exited zombie with empty command line
and no executable, and preserves normal native exit/GM closure and fresh
package opening. The exact v3 complete rerun passed and was independently
reviewed; all 31 uniquely correlated successful RPC pairs were checked.
The initial replay and incomplete v2 outcomes are not reclassified.

- Release host `586b3fa090f6dd42223746cca044489c352e64c72564b99a73259d3a4b2b5e24`; native `682b63b9d2f2dfbb7849d196203a08bb46b6e82301b440f297383b625a7608a4`.
- Exact actual verifier `f1507baaa4e770b6e010fee493484f7f74aff3cf74641439b6fc4f6ed470331e`; evidence `/tmp/native-parity-search-final-actual-v3/evidence`.
- Report `6038c8ed4e18ae6f937d2f5c44439b3ace8578a1d9ed185d6b63219e08558bc9`; wire `204eb08f5a866a0b3b0b6e17ee1ac85bc22b02b67417431a65c4b567d0e50614`; readback `3903886f51edfa64e38dbf8ac37568df85fdccb527eb776c15e17ca22bfb335e`; second Search admission `5f3d9deeb7c175b34810f536b8ef4aae5991b4ad2bbc2f121ac95259c543c3ea`.

The current registry's `search` case is now an ordinary release-profile
actual X11 journey, replacing the development replay registration. The
historical replay script remains available, and the frozen registry's
original result remains immutable. This is bounded synthetic actual
input through the disclosed transparent relay, not an unproxied launch,
whole aggregate pass, or physical projector qualification.
