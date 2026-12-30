# What did the Linux owners and receivers actually observe?

[Progress](README.md) · [Joined run and evidence paths](joined26.md) · [Acceptance gaps](scope26.md)

**These are scoped results at d830f6f2, build 87671215.** Use the
[trial index](../tests/native/README.md) and `t02-bind.log` for the
manifest, source and trace hashes. `t02-oracles.log` identifies the
independent checks against those traces. All campaigns were synthetic.

## Owner and CLI

- Q09, Q54–55. `run-kD5FcZQu` passed 34 recovery cases including
  J1-S.6-restore. `t02-png.log` covers six PNG vectors, JPEG and opaque P6,
  exported pixels, reimport, restart, two invalid inputs and failed copies.
  [Overlap](overlap25.md) in `run-Px21QzZG` checked both stack orders
  on import, reopen and restore. `t02-alpha.log` checked 12 exact
  approved frames and refusal in each sequence.
- Q14, Q54–55. Service `run-1rwPQkIb` passed 19 cases.
  [Watermill](nested-market25.md) ran 42 actions, including eight nested
  actions with Undo and Redo. The race had one effect. Reopen reached
  revision 128. `t02-fork.log` checked 34 tile digests, 557,056 texels
  and 13 reversal pairs across original and restored copy. Full
  [scoped coverage](../docs/architecture/map-access.md#scoped-map-checks)
  and [visible editing](../docs/architecture/map-art-checks.md#visible-map-editing) remain open.
- Q57. `run-PrJXoMAr` passed ten proposal cases. `t02-offers.log`
  checked 89 RPC pairs, ten restricted CLI calls, stale review refusal,
  rejection and direct edit replay. Keep the [held operation](inspect29.md#what-remains)
  and Mac input separate. For the [public label](../tests/native/offer_label.blood),
  the old approval failed. Only a new review and publication delivered
  the expected 518,400 pixels. See `t02-offerlabel.log`.

### Why 91 reads instead of 90?

The first comparison in `t02-map.log` expected the previous poll count.
In [map-art](../tests/native/map_art.blood), after sending the adoption
and before checking its receipt, the GM read `state.head` twice instead
of once. `t02-mapc.log` compared every recorded action against
`run-lmDMxyC9`. Apart from that successful request and reply, only
timing and the resulting GM message numbers changed. The 42 action
results, refusal counts and reopen matched. No write was retried by
the comparison.

## Player channel

- Q26, Q35, Q38. `run-GAFJekfp` and `run-2Do4pKvM` exercised
  [render](../tests/native/README.md) at 256² and 2048². In fog,
  Publish and Resume each transferred 2 chunks at 256² and 128 at 2048².
  `t02-readback.log` checked both RGB planes per size, digests,
  order, acknowledgements and final blank. Pause, private reveal,
  preview and review sent zero frame bytes. No idle, battery or
  physical display result follows.
- Q60. Reveal `run-XHha3ZHX` passed 85 cases. `t02-lives.log` checked
  the intermediate swaps and acknowledgements in four boundary traces.
  Each completed gesture had three journal groups for release, Undo and
  Redo. Both interrupted traces restored the frame with zero groups.
- Q61. `t02-portrait.log` confirms six deliveries,
  held frames, approved labels, deliberate returns and Stop.
  [Physical audience routing](../docs/architecture/display.md) remains open.
