# Native GM sidebar directory navigation

The GM sidebar now contains the existing eleven typed directory
destinations in compact groups, alongside the existing NPC roster
and create controls. The same stable keys and guarded typed actions
are used once, not duplicated. Hiding the sidebar restores the
existing horizontal toolbar destination fallback. The Presenter
workspace is unchanged. Authoritative navigation retains its
existing dirty confirmation and disabled checkpoint admission;
the separate local layout name input behavior is unchanged.

The optional campaign toolbar Save Copy toggle and form rows also
now have stable root keys, preserving the existing child keys,
labels, ordering and behavior. This removes the debug unkeyed
optional-row warning without altering Save Copy.

## Verified bounded product slice

Two focused exact runtime cases, all 658 native tests (zero failures,
two intentional ignores), native format/strict all-feature Clippy
and locked default-off build passed. Root format/strict Clippy and
332 all-feature tests including 70 actual public CLI journeys passed.
Independent source review confirmed the unchanged typed destination
and dirty/heartbeat guards and no domain or publication changes.

Exact default-off debug native
`9afd9cf494c1a04c3ff4e49225e1720f93285ab399414a3ae1d50164bacf85de`,
host
`a5e6dc61e44f3137d15c2e8b2532f61586dbbeba3e8d245ce3033dacd6375ea4`.
Existing actual independent sidebar preference/width/hide/mode
and held Player privacy case passed; existing actual pathless
combined first Save, retained Save and independent fresh CLI/GUI
case also passed. Their reports are respectively
`88175c0209cc62fd4a4d4fc4fc126b96e9a76c049be11a299a75253587c64f4d`
and `43def52ae30ce6d41278941842441be787d738f412690cff6451639f3ccaebba`.

The new exact actual v6 narrow verifier reached these independently
audited milestones at 1100×720 GM window and minimum 200px sidebar:

- Exact existing Save Copy toggle twice, prior controls' identity,
  contents, geometry and action attributes unchanged, 12 closed
  request/ACK pairs before and after, no copy or unkeyed warning.
- All eleven unique directory actions and all thirteen NPC rows,
  name and Create NPC, genuinely exposed and focused in the measured
  inner scroll viewport; real Search→Archive keyboard Tab, physical
  wheel and bounded exact local ScrollIntoView when a coarse wheel
  notch overshot. No navigation RPC during local focus/re-exposure.
- One physical click on fully exposed last NPC12, exact workspace
  Open request/ACK 59, revision 1→2, pane 2 tab 4; exact owner
  NPC reads/lifecycle and actual selected new tab.

The complete new verifier has **not yet passed**. After the
successful narrow physical NPC navigation, its next existing
dossier edit admission was clipped at the short window; it did
not dispatch an Edit or later dirty/held/wide/fallback action.
The earlier transient focus/read-only accessibility failures
and this nonpassing result are retained. Runtime tests separately
verify exact dirty Cancel/transition and hidden destination fallback,
and existing actual sidebar and first-save cases passed.
The full narrow/wide dirty-draft and fresh-readback journey remains
a separate verification gate; no release or physical-display
qualification claim follows from this bounded commit.

Evidence `/tmp/native-parity-sidebar-v6-actual/evidence`;
verifier `240385ee54e0f4cffff728050dc6f408a18ca4132c9ab84d438d95e76efc2733`;
actions `388178c763e285d8f5dbfd57ce885ca450e35ed86fd0029f19e901db0466b46b`;
wire `fc27cb231eeb0ce09c43a28e658e230ea2d6d97fe47a1f07e57b8192d859e75d`;
local re-exposure `e8201bd486619425e94aaf6a4a103f50bb93402411b8a34885dbc3c4b6c75534`;
fully exposed NPC screenshot `654486dfba34a06bffc76a06441b570a88a9bd38d7c217719b24cfbd09aaea8e`;
exact toolbar before/closed tree `35448c7e4a14656dd321174a9d9f1591977c6ca270b20f51037468b234ab2240`.

## Complete v7 actual journey

The exact unchanged product pair (native `9afd9cf494c1a04c3ff4e49225e1720f93285ab399414a3ae1d50164bacf85de`, host `a5e6dc61e44f3137d15c2e8b2532f61586dbbeba3e8d245ce3033dacd6375ea4`) passed the revised actual verifier, independently reviewed. All 26 controls were visible and genuinely focused at both narrow and wide sizes; real Tab, wheel and pointer navigation opened exactly the last NPC once. Nine scoped position-only acknowledgments, dirty draft Cancel and retained text, explicit editor Cancel, Scenes navigation, physical width drag, hidden toolbar fallback and re-show passed. Both held Player PNG/tree were byte-identical and fresh reopening preserved the raw synthetic campaign and exact workspace. Save Copy's two local toggles preserved the prior controls with no copy. All 178 native request/ack pairs were checked. This is private synthetic X11 evidence, not physical projector qualification.

Evidence: `/tmp/native-parity-sidebar-v7-actual/evidence`; verifier SHA256 `2929281489a27da25e2964f57a935eecb1323f6f88791c6b358b2bafd52cd4e7`; report SHA256 `9b9a4d3ba478a186ba160728891c549f32a8cdc127ec7fc7482030f2f7069865`; wire SHA256 `c1cc554efabadabbb7fe3eef5a10bdfd98ee2a2e517dd0522b971b58255413f7`. Registered as the release-profile `sidebar-directories` case. Earlier incomplete attempts above remain historical.
