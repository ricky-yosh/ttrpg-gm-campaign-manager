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
