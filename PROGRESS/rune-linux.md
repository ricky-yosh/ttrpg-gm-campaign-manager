# Can the GM and chooser tests run offscreen on Linux?

[Runs](README.md) · [Blood setup](../docs/research/blood-linux.md) · [Q03](../docs/architecture/matrix.md#q03)

**Yes, using Rune’s `ui.app.Runner.open_headless` with the native test engine.**
On 2026-12-26 UTC the unchanged
selection passed 73/73 at `a44048f986406d8f633352a91cbf95e8e8f26903` on
Debian 13 x86-64, [Blood 0.0.23](log.md#linux-toolchain-and-race-controls),
Clang and LLD 19.1.7. This extra selection sits outside the default Linux
[suite](../scripts/test.sh). It gives no credit for visible Mac windows,
callback lifetime, routing or physical display safety.

The same 73/73 passed at `12313ff6` and [`b39c7f31`](linux-native.md) in a
separate workspace. See `logic`, `logic-status` and `logic-revision` under
`gm-blood23-evidence/log/verified` and `gm-blood23-evidence/log/debian-closure`.

## Reproduce

From a [prepared checkout](../docs/builds.md#development-checkout) with
the [Rune Linux prerequisites](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/ui/README.md#linux-install-wgpu-native-outside-the-system-search-paths),
use a private writable runtime directory and a fresh compiler cache when
changing native headers. The local run used no X11 or Wayland display.
For the [document type check](../pkg/gmstyle/type_tests.blood), verify
`DejaVu Serif` (`fonts-dejavu-core` on Debian and Ubuntu) is available.
Rune registers [exact families](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/ui/linux/text_linux.c#L251-L277).
Matching `serif` through Fontconfig alone can still leave a sans fallback
in the running app. Compare [rendered documents](sea-glass.md) separately.

```sh
scripts/test.sh pkg/gm* pkg/desktop pkg/launcher pkg/routing cmd/launcher
```

1. With runtime libraries alone, 71 passed. The [GM panes](../pkg/desktop/window_tests.blood)
   and [chooser](../cmd/launcher/main_tests.blood) both failed on the first
   window step. The [SDK fallback](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/ui/linux/shell_linux.c#L2449)
   reported missing Wayland, XCB and xkbcommon headers before navigation.
2. In a private prefix, use those development headers plus FreeType, HarfBuzz,
   Fontconfig, a Vulkan driver and wgpu-native. This run checked Debian
   packages against signed trixie metadata, used Mesa lavapipe 25.0.7 and
   matched [wgpu-native v29.0.1.1](https://github.com/gfx-rs/wgpu-native/releases/tag/v29.0.1.1)
   `wgpu-linux-x86_64-release.zip` to SHA-256
   `95a4d90c071005a98d03eab348beaa6b07e16eb00d1dcdb9f8348f75eb97ec5a`.
   Use the SDK’s `BLOOD_CC` pattern for include, library and runtime search paths.
3. A separate SDK [native smoke](https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/ui/linux/smoke_linux.c)
   rendered a 960×640 PNG over 180 frames. Both failures then passed together.
   The full selection passed with zero skips or refusals and ten existing
   `gmmap` lint suggestions. Local logs under `gm-blood23-evidence/log/extra`
   include `logic-all`, `rune-c-smoke`, `rune-pair` and `logic-fixed`.

Next → [Native host checks](../docs/architecture/workspace-checks.md#native-hosts) · [Paired Mac trials](../tests/native/mac-comparison.md)
