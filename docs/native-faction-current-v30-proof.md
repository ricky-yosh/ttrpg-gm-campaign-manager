# Current canonical faction verifier follow-up

The original current-source conversion stopped before mutation when Rune
exposed an empty editable field as a placeholder without the AT-SPI Text
interface. The v30 follow-up recognizes only the exact known blank role
and directed-link placeholders if the field is editable and its Text
interface is absent; it uses one actual focus/type gesture and requires
the exact resulting nonempty Text value. No mutation or typed gesture is
replayed. The changed owner draft-navigation policy now explicitly
prompts on a dirty workspace navigation. The verifier checks no
workspace write, clicks Cancel, and requires the exact retained role
text before the separate canonical Apply.

The first successful canonical membership write exposed a misleading
generic aggregate UI-generation warning, although the exact submitted
form, independent host readback, and remounted owner were verified and
no draft remained. Commit `30a6a29` restores the precise faction success
status **only** when all exact mutation checks succeeded, there are no
remaining dirty/recovery/conflicting inputs, no acknowledgement or
transport error and the current status is that generic warning.
Nothing changes in mutation admission, publication, or acknowledgement
verification. True late input still retains its text and requires
reconciliation; the parameterized native regression tests both paths.
Independent review passed. Exact native default/all-feature suites each
pass 446 tests (one ignored opt-in proof), formatting and strict Clippy
both configurations pass. Root v30 unchanged.

Retained failure evidence:
- `/tmp/v30-faction-rerun`: actual empty role input admitted and exact
  private text entered; the historical dirty navigation guard assumption
  failed because the new explicit confirmation appeared.
- `/tmp/v30-faction-prompt`: confirmed Cancel retained exact input; first
  canonical affiliation RPC acknowledged and exact panel remounted, but
  generic false retained-local-input warning prevented the journey.
- `/tmp/v30-faction-ack-proof`: on the corrected exact native candidate
  `f78f48f0b5e555e9cc30f38fbfad7e285e17fa11d95af53cea6565cf4fe26b88`
  with v30 host
  `bdcb57f4221db9cbc774899cac760e2c95850242ffb659bfe2e3f46359fcee01`,
  the three exact affiliation mutations and exact parent mutation all
  passed; checkpoint screenshots and raw accessibility trees confirm
  successful status. The next empty directed-link label had the same
  placeholder-without-Text behavior. Its exact placeholder is now
  included in the read-only empty-field observation rule.

## Complete passing current follow-up

The same exact candidate passed the full reviewed actual normal
conversion and unchanged fresh-player/adverse cases:
`/tmp/v30-faction-complete`. Raw normal wire SHA-256
`cc03e2a7ffeb65ac90e1488f703e11cafc8ed4ab2610d74032661cca95db3ce8`.
Three canonical membership mutations (including archived historical
link removal), two directed structure mutations, exactly one explicit
campaign Save, independent saved package readback and computed active/all
member lists, old and new held player image SHA-256 identically
`56e8b90f06a0ef2f7349cf099166a24105d780739f4c969570d733f313858d74`
(AE=0), resumed public Guild card and fresh reopened player exact public
description/private canary exclusion all passed. All three adverse
bad acknowledgement, dropped acknowledgement and changed readback
cases preserved the original committed synthetic data, did not
automatically retry, and did not save.

The tracked verifier retains the passing assertions and additionally
isolates the headless child HOME and XDG directories per synthetic
subrun; the passing run already used an isolated enclosing profile.
The evidence is a targeted current suite, not a full rerun of every
historical broad case or physical display qualification.
