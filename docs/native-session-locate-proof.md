# Native Session-side exact private Locate

The earlier [Session navigation proof](native-session-navigation-proof.md)
implemented accepted private Session related-record, plan and visit links;
map Open deliberately preserves an existing semantic tab position. This
separate slice adds **Locate current pin on map** to an active planned
composite map/pin and an available historical visit's original pin
provenance. The direct plan/visit Location row remains separate. A removed
or unavailable pin and archived location/map stay disabled.

The action shares the Session browser's exact accepted owner/cache, row,
action, page, mount, path, mode, generation, and revision checks. It rereads
the exact Session, references and places, verifies the current raw map,
unique pin, exact location/label and valid normalized coordinates before
opening any map. Existing destination reuse is checked against the
origin-pane workspace receipt. The shared Location/Session private
position helper checks the opened map against that exact raw response,
preserves GM zoom, centers and selects the exact pin, and applies/checks
one independent workspace setPosition only if necessary. Open stays
distinct and preserves saved position. A relinked historical visit retains
its fixed recorded location; Locate deliberately describes and centers
the current original-pin provenance, never reinterpreting the visit.
This is local private GM navigation, not campaign authoring, map editing,
knowledge change, Save or player publication.

## Verification

- New unit tests check separate Open/Locate actions; exact composite
  identities; direct rows lack Locate; missing/archived rows disable it;
  stale or forged cache scopes/rows are rejected.
- The existing official X11 verifier now exercises old Open behavior plus
  distinct map/pin identities and camera coordinates, relinked and
  repeated historical visits, no redundant setPosition, preserving an
  existing located position, no navigation with dirty Quick Capture,
  unchanged held player pixels and independent exact fresh full campaign
  and workspace readback.
- Compact native overview receipts are explicitly compared with same-host
  independent full read-only receipts and full synthetic fixture baseline.
  Record authoring and private projection assertions remain unchanged.
- Historical pre-Locate retrospective audit of earlier exact pinned proof
  still passed; those historical results are not relabeled as Locate.
- Independent source reviews by recovery and workspace reviewers approved the bounded slice.


## Actual current proof

The focused actual private-X11 journey passed against the immutable first
parity candidate pair in `/tmp/native-parity-first-pair`. The GUI used
actual AT-SPI input and real sibling-host requests through the synthetic
receipt-only proxy, with a separate full readback query for the compact
native open receipt. The before/after binary identities remained exact.

| Evidence | SHA-256 |
| --- | --- |
| General host | `87e65686fa363a135aaeb6f7741524761861803be3d93fa06e283d3ea59f5c8d` |
| Native GUI | `8fdb3466f2775c0682c6dfb0a605ac68f57b560d0d126a2d0b46b4a3804be9e9` |
| Verifier | `e6c6ff83a3f829b2fc4684f7a20edecc1c49011189e43dd09676ca559b0456e0` |
| Compact evidence helper | `49eac3b9af8d4d1c8cb41fee0a9b974a02a8b550544dd3c11412eea42287938b` |
| Wire | `6b2991cf65018fb0a0675eee97baa938e7937648361c9d5dc8d0cca5576b5eb6` |
| Measurements | `0ad40a3361e696a8695641085adc221e6b5a65bbc4205b6b1fed42187126d305` |
| Full initial baseline | `2e8a99d3e0f5a8c35740ecb1c15a0da359906f79a34393242644212e31086bdf` |
| Held player before and after (identical) | `32b04edb4d547054a72f688a10fa0fb7aa19c50b401682aad74717fc7eb4999b` |

Evidence directory: `/tmp/native-parity-session-locate-rechecked`.
240 actual native request/ACK pairs were successful, including 22 exact
repeated Session references queries. Exactly 23 workspace actions were
observed: one Focus, ten Opens, ten Back, two setPosition. The two
positions are exact map-specific private GM anchors for distinct maps
sharing the same display caption and pin ID. Relinked historical provenance
locates the original current pin while retaining the fixed recorded visit;
reopening the already located view makes no redundant position write.
The held player PNG, fresh full campaign, and authoritative workspace state
match; fresh stopped Live is null. A real automatic private recovery
checkpoint during deliberately dirty Quick Capture also passed, with 14
retained fields and a retained synthetic snapshot SHA-256
`17cb34b37143ab8dc32d81b56073a4cb852c4b054fa47678c24be29d5f6d5f79`.
Retrospective `--audit-existing` on this completed evidence passed.

### Original failed attempt and exact correction

The first attempt completed all actual Open/Locate, held-player and fresh
readback assertions but failed its final requirement that every native wire
request had a successful acknowledgement. The only failed pair was
`recovery.autoCheckpoint` during dirty Quick Capture. The verifier omitted
a private XDG state and HOME, inheriting the environment's non-workspace
home for the recovery store. The exact captured recovery request passed
against a separate copy of the synthetic package with a writable isolated
private profile (`/tmp/session-locate-recovery-diagnosis-gtccl5vq`). The
verifier now explicitly isolates HOME and XDG state, retains synthetic
recovery evidence, and logs an error envelope if any request fails. No
assertion was relaxed; the successful rerun used the same unmodified
executable pair. Original failure wire is retained at
`/tmp/native-parity-session-locate/wire.jsonl`, SHA-256
`d095a021cab6a4f377d6f8fc0115582a318aab40e35335dc6bb0f8cd2aef1a36`.

### Existing Location atlas regression after shared-helper extraction

The actual Location atlas navigation verifier also passed against the exact
same pinned pair (`/tmp/native-parity-location-locate`), preserving all
existing Open/Locate semantics. All 90 native request/ACK pairs were
successful; each of the three distinct exact accepted private pin
checkpoints succeeded, and reopening the destination preserved its
camera/selection without a redundant write. The held PNG was byte
identical before/after; the independent whole campaign and workspace
readbacks matched.

- Verifier SHA-256 `f64ba364b9df906a3011f224ee3b609eed32157584221173000156895b65e8ca`.
- Wire SHA-256 `150731cf97b1d1b464f81d7ff252186856d751ee170cf96f25f6eb491a94b118`.
- Measurements SHA-256 `d15944fbc3f2a4166430f5d7b83e3c2f60b3047c4c455914960f114d3018eafd`.
- Held PNG SHA-256 `9c693bb0086a5bc5d360292284aec85f3ee0085682b5d028006c89c89a260370`.

This proves the bounded private navigation/position slice, not every
Session authoring, rich-note, platform or physical projector workflow.
