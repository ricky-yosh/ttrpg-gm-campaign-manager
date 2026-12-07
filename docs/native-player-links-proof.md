# Native explicit player relationship permissions

This native milestone consumes the approved v26 core interface. Existing
faction organizational links, canonical NPC membership, and location-to-map
shortcuts remain private by default. In the focused active faction or
location dossier choose **Read player-link permissions**. The panel lists
exact existing edges (including directed incoming/outgoing faction
relationships and exact map/pin occurrences), eligibility, and working
permission. **Authorize player link** or **Revoke player link** sends one
revision-checked `playerLink.set`; it never changes a relationship, party
knowledge, placement, map visibility, navigation or Presenter stage.
Save explicitly to persist.

The worker reads the same-revision raw campaign and typed `playerLink.list`;
the mounted panel keeps bounded typed rows and a proof digest, not raw
campaign assets. It checks the exact owner and permission, replies and
independent raw/list/owner readback. The accepted typed campaign overview
comes from the same verified raw body. Unknown or changed successful replies
require explicit reconciliation; no automatic retry or Save.

### Strict public compatibility

Optional nonempty faction/location `links` arrays accept only a bounded
owner-specific list of fixed relation kind and name. Omitted arrays remain
compatible with previous public frames/checkpoints. Extra keys, IDs, roles,
labels, wrong relation kind, excessive count or byte length are rejected.
The same strict frame type covers base cards and compositions. The player
renderer receives only the public DTO and produces ordinary text, never
buttons, private registry lookups, disallowed spotlight/directory metadata,
navigation or edit actions. The core owns saved-only projection, held Live,
exact revoked evidence and filtering before re-exposure.

### Reproduce

```sh
cargo build -p campaign-cli --locked
cargo build --manifest-path apps/campaign-native/Cargo.toml --locked
CAMPAIGN_HOST="$PWD/target/debug/campaign" \
  apps/campaign-native/scripts/verify-player-links.py /tmp/native-player-links
```

The verifier uses a private Xvfb display, session/accessibility D-Bus and
synthetic campaign. Linux prerequisites include system Python 3 with
Gio/GLib (python3-gi) and Pillow, AT-SPI services, dbus-daemon, xfwm4,
xdotool, xprop and ImageMagick import. The actual native Accessible
Component focus and Action activation interfaces drive the journey; the
player tree and window pixels are captured separately.

The synthetic journey authorizes exact faction parent and canonical member,
demonstrates that nothing appears before Save, holds the paused public faction
while explicitly revoking and saving parent authority, and resumes the
remaining member summary. Location map-of and one exact visible pin are then
authorized; an unknown faction and concealed pin stay disabled. It asserts
exact requests and unchanged unrelated saved campaign data using a separate
CLI process. Separate actual player runs verify strict public text only.
Fault cases cover altered typed acknowledgement, malformed successful
acknowledgement, dropped response, and altered independent list readback;
none may retry or save implicitly.

### Verified Linux baseline

Against the immutable v26 host from core commit `707fde5`
(SHA-256 `bc504398a4a64ac68e2d3dfbe7c71c7f9806327472e00b448982ccb19cbd5713`),
the native default and all-feature builds/tests passed (257 each), both
strict Clippy configurations passed, and the actual isolated X11/AT-SPI
journey passed including all four uncertainty cases. The stopped native
window closed, and a fresh native Play restored the exact authorized
location summary. The independent CLI confirmed the exact three surviving
permissions, stateless player summaries and unchanged unrelated campaign
data. This is a Linux acceptance result, not a cross-platform or full
screen-reader certification.

Synthetic screenshots (GM evidence contains synthetic private canaries):

- [GM exact location permission controls](../apps/campaign-native/evidence/native-player-link-gm.png)
- [Two public faction connections](../apps/campaign-native/evidence/native-player-link-faction.png)
- [Paused faction remains held after revoke and Save](../apps/campaign-native/evidence/native-player-link-held.png)
- [Resume filters revoked parent](../apps/campaign-native/evidence/native-player-link-member.png)
- [Two public location connections](../apps/campaign-native/evidence/native-player-link-location.png)
- [Malformed success reconciliation guard](../apps/campaign-native/evidence/native-player-link-uncertain.png)
