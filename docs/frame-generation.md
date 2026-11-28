# Frame generation (#8): go or no-go

A decision, not a feature. Issue #8 asks whether frame generation (FSR 3.1's
frame interpolation) can exist under vkd3d-proton for this title, and whether
it helps at 15-16 fps. There is no interpolation in the layer and none is
planned by this document; `VICTORY_FSR_FG=1` is a probe.

## What generation requires, and what the tree says

| # | Condition (#8) | What the tree says | Decided by |
|---|---|---|---|
| 1 | Depth and motion vectors at present time | The layer has neither at present: the frame it presents is the title's finished output, already upscaled by the title from 2/3 of it (`docs/upscaling.md`, `crates/victory-loader/src/resolution.rs`). Whatever motion vectors the title makes (FidelityFX's path has a jitter sequence) are consumed inside its own frame, before the present. | the tree: **no** hook at present |
| 2 | A flip-model swap chain that may tear (`DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING`) | The layer's swap chain is flip model (`DXGI_SWAP_EFFECT_FLIP_DISCARD`, `Host::presenter` in `crates/victory-gpu/src/host.rs`) and is made without flags. Whether DXGI under Proton would allow tearing is the probe's first line. | the probe |
| 3 | A waitable object to pace interpolated frames (`IDXGISwapChain2::GetFrameLatencyWaitableObject`, `SetMaximumFrameLatency`) | The layer's swap chain is made without `DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT`, so it has none; the probe's second line says whether `IDXGISwapChain2` is there at all and what its maximum frame latency reads. | the probe (what it can answer on the swap chain the layer holds) |
| 4 | Camera matrices at present time, to interpolate between real frames | None: the title's camera lives in its own constant buffers, with no word to the layer of which ones and when; the present carries only planes. | the tree: **no** |

Beyond the four:

- **The interface would warp.** The title presents its interface as a plane
  of its own over the scene (`crates/victory-gpu/src/compose.rs`); an
  interpolated frame would have to keep it out of the warp and compose it
  after, or the HUD and subtitles smear on every turn.
- **The input is low.** At 15-16 fps a generated frame halves a 63 ms frame
  into two of 31 ms on screen; the latency of the real frames does not fall,
  it rises by about one of them, far past the 16.7 ms #8 allows.

## The decision

**No-go**, on conditions 1 and 4 alone, which no probe can change: without
motion vectors and camera state at present time there is nothing for an
interpolator to interpolate with, and the frame rate it would start from makes
the latency criterion of #8 unreachable. The probe's lines settle 2 and 3 for
the record, and for any later work on a title that does hand the layer its
camera.

What a run's probe output would change: nothing about this title. If tearing
and a waitable object are both reported, the WSI is not the obstacle; if
either is missing, it is one more. Either way the measured present latency
(the second line) is the baseline any later proposal is judged against.

## The probe

`VICTORY_FSR_FG=1` (read once; another value warns once and is off; unset:
nothing, one cached check per submission and per present). When the swap
chain is made, one line each, once, nothing set:

```
frame generation probe: presents that tear: supported=<bool>|...; the layer's swap chain asks for it: <bool> (flags <hex>)
frame generation probe: IDXGISwapChain2 present (SetMaximumFrameLatency there, not called); waitable object: <none|a handle>; maximum frame latency: <n|not answered (...)>; made with FRAME_LATENCY_WAITABLE_OBJECT: <bool>
```

Once a second, on the meter thread beside the other lines, the present latency
of that second's frames, measured on the CPU's clock from the title's first
submission of a frame to the end of its present (submit to present, the proxy
#8 names; not light out of the screen):

```
present latency median_ms=<x> p95_ms=<x> frames=<n> (the title's first submission of a frame to the end of its present)
```

The commands are in `docs/measurements.md`, "Frame generation (P5)".
