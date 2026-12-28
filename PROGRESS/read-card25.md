# Can a saved preview follow an obsolete connection?

[Progress](README.md) · [Q56](../docs/architecture/matrix.md#q56) · [J2-C.1](../docs/architecture/record-checks.md#preview-a-saved-link)

**Recheck the reader, source link and target on each request.** The
[owner tests](../pkg/engine/preview_tests.blood) use two GM data channels
on disposable campaigns with identical record IDs and different private
notes. Drop the source identity, link, endpoint identity, name or preview
right one at a time. Each reduced request gets the unavailable result.
The stale session, lost control and former campaign receive access denials.

## Debian 13 x86-64, Blood 0.0.25

- `c9fae9b3` passed eight focused resolver and owner tests. The
  `scripts/test.sh pkg/engine pkg/gmdata` run passed all 81 standard
  checks. The [data worker](../pkg/gmdata/preview_tests.blood) separately
  rejects a denied, uncorrelated or newer reply. See
  `dec28/studio/link-authority25-{run1,wrap1,names1}.log`.
- With matched `849ba037` binaries (release 63790566), run
  `scripts/test.sh --trial service --case preview`. The
  [process trial](../tests/native/preview.blood) compares all eight
  saved shapes, watch state, receipt and history around each read.
  `gm-flow25/build/evidence/native/run-JZh43L7L` passed. Rechecked 184
  source hashes, both builds, driver and all 386 request/reply pairs.
  Of 31 preview attempts, one ordinary request was denied and one
  malformed request refused. No fixture summary appeared in the trace.
- The receiver saw one explicit 2 × 2 publication, no swaps for the
  running or paused inspections, then blank. The GM separately checked
  the held Next pixels. See `link-authority25-{service1,wire1}.log`.

The simulated grant cuts are engine checks. Keep [mounted card behavior](ferry25.md),
loss while typing, visible Mac input, VoiceOver and hardware separate.
