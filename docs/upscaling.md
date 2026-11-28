# Upscaling (#7): the gate

Issue #7 asks for an upscaler in the layer's present path, rendering below the
output size. Before any of it, two questions: where does the size of the frame
the title presents come from, and does the title's stream have motion vectors.
What the tree shows (2026-11-28):

## The title already renders below its output and upscales itself

`crates/victory-loader/src/resolution.rs` (its module comment, with the image
offsets of `game_scarlett_master.exe` 1.0.2.1):

- **Output size**: the title's own settings (`video/resolutionFullscreen`,
  1920x1080 by default), matched against its own list of modes (1280x720,
  1664x936, 1920x1080, 2560x1440, 3840x2160), not the DXGI output's.
  `VICTORY_OUTPUT=<w>x<h>` writes one of those modes into its settings at load
  (`apps/victory/src/run.rs`, `apply_asked`).
- **Render size**: the upscaler the title picks gives the render size from the
  output size. Its own upscaler multiplies by 2/3 (1280x720 for 1080p,
  2560x1440 for 4K); AMD FidelityFX, which the title picks on Series S with a
  flag, multiplies by 2/3 on Series S and 1.0 on Series X.
- **The levers the layer already has**: `VICTORY_RENDER_SCALE` (0.5 to 1.0)
  replaces the title's own upscaler's 2/3 (Series X); `VICTORY_FFX_SCALE`
  FidelityFX's (Series S), not safe below 2/3 (at 0.5 the title divided by a
  jitter phase count of 0, 49 s in, run res-6); `VICTORY_UPSCALER` picks 6 (its
  own) or 7 (FidelityFX).

So the render size is the title's, and the layer can already make the title
render smaller; the title then upscales to its output itself.

## The frame the layer presents is the title's output

- `Host::present_planes` (`crates/victory-gpu/src/host.rs`) takes the title's
  presented texture and makes the swap chain that size
  (`ResizeBuffers(BUFFERS, width, height, ...)` from the texture's
  description); the swap chain is made in `Host::presenter`
  (`DXGI_SWAP_EFFECT_FLIP_DISCARD`). Nothing in the layer scales the scene
  plane up to a larger swap chain: the window's scaling to the screen is the
  system's.
- With two planes (`crates/victory-gpu/src/compose.rs`), the scene and the
  interface are each scaled to the screen and the interface goes over the
  scene; the interface is a plane of its own, at the title's output size.

So an upscaler in the present path would upscale a frame the title has upscaled
already. It could only gain where the title's output is below the window
(`VICTORY_OUTPUT` lower, then upscaled again, a second upscale over the
title's), and on the Series S profile the title refuses output sizes other
than 1920x1080 and crashes (README, Known problems).

## Motion vectors

Nothing in the layer's own code produces or reads motion vectors, velocity or
jitter. The title's does: FidelityFX's path has a jitter sequence (the phase
count above), and temporal upscalers of that kind take depth, motion vectors
and jitter. So the title's frame very likely has them, consumed by the title's
own upscaler, not by anything the layer could put after it.

`VICTORY_FSR=1` checks that on a run: every pipeline the title creates is
looked at, and the log says once each the programs whose names mark a
velocity, motion-vector, jitter, temporal anti-aliasing or FidelityFX pass,
and the graphics passes that write a second colour target as `R16G16_FLOAT`
(the usual form of motion vectors):

```sh
scripts/play-linux.sh VICTORY_FSR=1
grep 'motion-vector gate' <log>
```

`VICTORY_FSR=1` does nothing else: there is no upscaler behind it, and the
scale and sharpening switches #7 names are not read.

| Profile | programs named for motion vectors, jitter, TAA or FidelityFX | passes with a second `R16G16_FLOAT` target |
|---|---|---|
| Series S | | |
| Series X | | |

## What follows

- A lower render scale is `VICTORY_RENDER_SCALE` (Series X) or
  `VICTORY_FFX_SCALE` (Series S, 2/3 and up), with the title's own upscaler
  doing the work from its own inputs. The prepare-bound CPU cost (the `parts`
  line, `docs/measurements.md`) is the same either way: a smaller render size
  only takes GPU time.
- A layer upscaler is worth building only if the title's output can be made
  smaller than the window on the profile played; on Series S it cannot.
