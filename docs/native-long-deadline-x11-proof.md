# Native bounded request deadlines: synthetic X11 observation

Native transport commit `488cd0f` sets fixed maximum wait budgets by exact
RPC method name: 30 seconds for ordinary, unknown, heartbeat and Stop
requests; 90 seconds for allowlisted public-frame/raster methods; 120 seconds
for allowlisted package/recovery I/O. Each request retains one absolute
write-and-receive deadline. A timeout remains uncertain: the transport closes
and terminates/reaps its owned child and never retries automatically. CPU time
spent serializing/deserializing is not included in these pipe deadlines.

The focused transport suite verifies bounded policies, a heavy response after
the scaled ordinary deadline, the continued ordinary deadline for unknown and
Stop methods, the finite frame cap, blocked writes, and closed/no-retry behavior.

## Reproduce the actual player-window regression

```sh
CAMPAIGN_HOST=/path/to/compatible/campaign \
CAMPAIGN_NATIVE_BIN=/path/to/campaign-native \
python apps/campaign-native/scripts/verify-long-deadline-x11.py /tmp/new-deadline-proof
```

Requires Python 3.11+, Pillow with XCB support, Xvfb, xdotool and a working
Rune graphics backend. `CAMPAIGN_XVFB` and `CAMPAIGN_XDOTOOL` may select
nonstandard executable paths. The verifier starts a private auto-allocated X11
display with TCP disabled, clears inherited display/Wayland/auth configuration,
uses a new synthetic `.campaign` package and owns the test process group. It
does not open user campaigns. Fixed pointer positions refer to the current
1280×1180 GM layout; the assertions require observable accepted actions, not
merely pointer clicks.

The real CLI creates and saves a 4×4 image Scene with a public title,
`Lantern above the harbor`, and an independent synthetic private name. The
native app opens that package and starts its actual separate Player window,
pauses, then submits Resume. An unmodified pass-through proxy forwards the
request and real reply exactly once, but holds the successful Resume response
for 35 seconds. While it is delayed, actual X11 input clicks Stop; repeated
window visibility polling checks the local player has closed and remains
closed through the late acknowledgement and serialized authoritative Stop.
The verifier requires a successful real Stop reply, exactly one sent Resume
and one sent Stop, and independent CLI reopen with stopped status, null
`presentation.live`, and the retained public Scene checkpoint. The trace
contains method/phase/timing metadata only; no image or private record data.

## Observed result

The tested native binary SHA-256 was
`0c3b9091bc1a1885ae3ae478c518989ba4d61476093cf4edfd4697c627caf1ae`.
It includes the exact `488cd0f` transport code plus the then-pending native
rich-note work; it is not claimed to be an immutable release build. The
compatible stable v24 host SHA-256 was
`4eb60e19ffd9b35b6e2314285ade497b9d121f872e31b39d7b3c3a26d3771cc5`.

The final reproducible verifier completed successfully with the following
observations (rounded to two decimal places):

| Observation | Result |
| --- | ---: |
| Proxy-held Resume reply | 35,000.24 ms |
| Actual Stop input to observed player-window close | 179.00 ms |
| Player window closed before Resume acknowledgement | 34,656.26 ms |
| Authoritative Stop | accepted |
| Independently reopened player endpoint | null |

[Machine-readable report](../apps/campaign-native/evidence/native-long-deadline-report.json),
[GM awaiting the late reply](../apps/campaign-native/evidence/native-long-deadline-stop-pending.png),
and [GM after authoritative Stop](../apps/campaign-native/evidence/native-long-deadline-stopped.png)
are from this run on the private virtual desktop. The screenshots are GM-only
synthetic test evidence, not player content. An earlier scratch run and an
initial reproducible run passed the same ordering assertions.

These are responsiveness observations from X11/software graphics with a
deliberate synthetic reply delay, not a general rendering or large-map
performance guarantee, hardware release budget, or physical monitor test.
Stop is local and immediate from the player's perspective, but its authoritative
host command remains serial behind the pending request; uncertainty is still
possible if the extended frame deadline expires or the host fails. No concurrent
host command or out-of-band retry is introduced by this test or the policy.
