# Typed local Session metadata recovery

Automatic snapshots can retain an exact literal draft of an existing accepted Session's title, number, date and Previous/Upcoming flag, independently of explicit Save. The closed canonical envelope binds the source campaign identity, accepted revision and exact raw Session digest, with deterministic metadata field identities and literal values. Unapplied invalid input (including an invalid session number) survives local restore; ordinary Apply still validates and normalizes it. Mixed metadata/notes/beat or other drafts, wrong owner/mount/revision, stale model data and blocked non-GM actions cannot produce or consume the offer. The established accepted state and unrelated raw fields remain untouched. Explicit detached recovery and local Restore never Save or publish; Cancel discards the local draft. This is a metadata-only slice, not arbitrary structural or media draft recovery.

## Checks

- Native: focused metadata recovery 11 and envelope 1 passed; all-feature locked workspace 673 passed, zero failed, two ignored; format, strict all-target/all-feature Clippy and locked default-off build passed.
- Headless: 332 passed, including 70 public CLI journeys; format and strict Clippy passed. Exact source and test logs under `/tmp/native-parity-session-metadata-check`.
- Native host SHA-256 `a5e6dc61e44f3137d15c2e8b2532f61586dbbeba3e8d245ce3033dacd6375ea4`; default-off debug GUI `a00f519a3c1fa24b9547278b547e7ea7d760087de16cb6e24d444bdc290c1842`.

## Actual native acceptance

The private synthetic X11 journey began with saved A, changed the accepted but unsaved date to B, then entered local C with whitespace in title/date, invalid number and Previous toggle. It observed the exact five-field automatic snapshot receipt and abruptly terminated the native/host pair. Independent source readback before, after crash and at the end was byte-identical, retaining A.

Two independent detached identities used the same verified source snapshot. The first explicitly restored local C, canceled and separately saved accepted B. The second explicitly restored C, corrected only the invalid number, then issued the unique ordinary Session Apply and separate Save. Fresh raw readback verified exact B and C respectively, including all four untouched literal note sections, their opaque future-node siblings and exact beat data. Presentation stayed stopped/blank with null Live and no mounted Player. The 21 source, 29 Cancel and 35 Apply successful matching request/ack pairs were exact; there were ten distinct automatic snapshot receipts, and the five newest retained paths matched their integrity receipts. No implicit authoring or publication happened during local Restore.

Historical v1 reached both successful durable detached outputs but made an incorrect final assertion that the oldest automatic source snapshot must remain; the store deliberately retains only five. The revised test checks exact retained receipt identities and the original digest before both restores. V2 exposed an enabled-looking Read mode action racing the empty automatic checkpoint after Apply; it did not switch modes (accepted data remained correct). V3 requires the exact post-Apply empty checkpoint, two settled geometry and current owner/hit observations, and one actual physical Read click; both transitions and the full raw/retention journey passed with no replay. The separate mode affordance mismatch is handled by a subsequent product slice, not by claiming the v2 attempt passed.

## Exact evidence

`/tmp/native-parity-session-metadata-v3/evidence`; registered exact-sibling release case `session-metadata-recovery`; verifier SHA-256 `007d52947cd76e50c816b2771c73d20171c6d45522da1e9bfa9ea9f838089c26`.

| Artifact | SHA-256 |
| --- | --- |
| Report | `07acebd8a334c5600f197a2c7a36620a1cb79dc8c152dfb7bb813466d151f038` |
| Actions | `d80a961492226e5bbf77922967ed264cccd99fc838d8c12296a2d2c594141448` |
| Source before/after/final | `b82e55cf7ffe564fea95d7b2eeb817856e321e3760ff23230e7e8a2e1ac3ddd1` |
| Automatic retention | `9c0af8925dc9b1699f3fff488d3687c9f8e4f1fa2a928ecd30e82aeee0d9e660` |
| Source wire | `1b325b1bf467811fb4dec6ae56214480bfed2dfa8b2b9a4119c8ecce36e6fc27` |
| Cancel wire | `a92dd0db93883e1257a38d47fc31c5892470e36b9c4205e18cbfe929e89cc4d4` |
| Apply wire | `7925d164df063dda97682ec3f0e26b369161158a4e62dd40b16faeee337d0e91` |
| Canceled durable readback | `c88227be8a6812cd2f7d4cf4b5598f8e7c06d153f6108b6ac95e1887d3d379c6` |
| Applied durable readback | `faae97e1304d3000299fdb913be0bfcc13e55e515fdda3e46c6267e3936031ba` |

This does not qualify held live pixels, representative owner copies, physical monitors, full registry parity or legacy retirement.
