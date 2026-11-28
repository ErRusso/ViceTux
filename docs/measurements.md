# Measurements

Build bc090416, 2026-11-26 (`cargo build --profile diag -p victory --features diagnostics`).
On the test PC the README describes, with `scripts\play.ps1 -Console series-s`
and the RTX 4090 settings, in full screen, played by hand: the prologue from the
prison into the boat section, the boat driven to the package and along the
marked route to an island, three failed attempts picked up again from a
checkpoint (one of them skipped), and a capture every minute.

Frame columns are medians over the world lines (once a second, over 1,000
draws a frame). Memory and card columns are samples every 20 s over the whole
session, loading included. The GPU ms column reads near zero on this profile
and is left out of conclusions (README, Known problems).

| Profile | world lines | fps median | p10 | p90 | 1% low | ms/frame | preparing | copies ms / MB | textures ms / MB | GPU ms | copying back ms / MB | draws | dropped draws | captures |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Series S | 349 | 21.1 | 19.1 | 23.2 | 17.0 | 47.3 | 33.7 | 13.3 / 86.8 | 0.6 / 31.0 | 0.3 | 12.6 / 29.9 | 4446.0 | 98.0 | 183 |

| Profile | samples | game memory median / max (GB) | working set max (GB) | card memory max (GB) | card load median (%) | power median (W) | temperature max (C) | clock median (MHz) | CPU seconds per minute |
|---|---|---|---|---|---|---|---|---|---|
| Series S | 94 | 23.5 / 24.1 | 27.4 | 8.8 | 86.0 | 134.5 | 49.6 | 2760.0 | 624 |

CPU seconds per minute: the game's CPU time over all its threads; 60 is one core busy all the time.

## Frame parts (P0)

`VICTORY_FRAME_PARTS=1` adds one line a second to the layer's log, made on the
meter thread from the counters the frame-rate line already takes (#3):

```
parts total_us=<n> prepare_us=<n> copies_us=<n> textures_us=<n> gpu_us=<n> back_us=<n> draws=<n>
```

Every field is per frame over the second before the line, in whole
microseconds (rounded) except `draws`. `prepare_us` holds `copies_us` and
`textures_us`: never add them. `total_us` is the second's wall time over its
frames; `draws` the draws recorded over its frames. Unset or `0`: no line,
no formatting, one cached bool read a second on the meter thread; any other
value: one warning, then off. The flag is read once, at the first meter tick.

### Producing it

Build the diagnostics profile, then play the heavy-room route the same way
for the same length with each build of the table below:

```sh
cargo build --profile diag -p victory --features diagnostics
scripts/play-linux.sh VICTORY_FRAME_PARTS=1                  # Linux + Proton
```

```powershell
scripts\play.ps1 -Console series-s -More @{VICTORY_FRAME_PARTS='1'}   # Windows
```

Medians over the world lines (over 1,000 draws a frame) of one run's log,
`<log>` being that run's file from the layer's log directory (README, Getting
started); with an even count the lower middle is taken:

```sh
grep -o 'parts total_us=.*' <log> | awk '{ split($8, d, "="); if (d[2] > 1000) print }' > parts.txt
wc -l < parts.txt
for f in total_us prepare_us copies_us textures_us gpu_us back_us draws; do
  grep -o "$f=[0-9]*" parts.txt | cut -d= -f2 | sort -n |
    awk -v f="$f" '{ a[NR] = $1 } END { print f, a[int((NR + 1) / 2)] }'
done
```

### Results

Reference machine: RTX 4060 8 GB, driver 620.73, Ryzen 7 7700X, Proton
Experimental 11.0. Filled in by the operator after the run; empty cells are
not measured yet. The control is `main` at `13fa904`. Builds without the flag
write no `parts` line: their part columns stay `n/a`.

| Build | flag | world lines | fps median | p10 | p90 | 1% low | RSS max (GB) | VRAM max (GB) | draws | dropped draws | total_us | prepare_us | copies_us | textures_us | gpu_us | back_us |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| control `13fa904` | unset | | | | | | | | | | n/a | n/a | n/a | n/a | n/a | n/a |
| P0 | unset | | | | | | | | | | n/a | n/a | n/a | n/a | n/a | n/a |
| P0 | `1` | | | | | | | | | | | | | | | |

The first two rows, played the same way, show what the flag costs when unset;
the third gives the frame's parts every later phase is judged against.

## Region tree (P1)

`VICTORY_REGION_TREE=1` answers the guards' question "is this range a view?"
from a tree of the views `VirtualQuery` reported, instead of asking it at every
asking of a copy's range (#4). The tree is fed by the runtime's own words about
title memory (map, unmap, allocation, free, from `victory-hle`'s xmem); nothing
comes from the wineserver. Holes and private memory are asked every time, as
before; so are a page's protection and commit state, which the guards and
ordinary commits change with no word. Unset: the poller as before. Any other
value (`0`, empty, `yes`): one warning, then the poller. Read once.

With the flag, one line a second on the meter thread:

```
regions lookups=<n> hits=<n> misses=<n> dropped=<n> views=<n> view_committed_mb=<n> view_resident_mb=<n>
```

Over the second before the line: `lookups` the tree answered, `hits` of them
without the system, `misses` (each one `VirtualQuery`), regions `dropped` by
the runtime's words. Then what the tree holds now: `views` (regions, each
clipped to a 256 MiB granule), their committed MiB, and of those, resident
MiB, sampled (at most 4,096 pages a second, one `QueryWorkingSetEx`).

### Sampling the `VirtualQuery` rate

With `VICTORY_TIMELINE` set, the timeline's wrappers sit in front of the
title's imports and ours, and every `VirtualQuery` through them is counted,
flag set or not, so the same build is measured both ways. One line a second:

```
virtualquery per_s=<n>
```

The count leaves out calls made inside other modules (vkd3d-proton, Wine's own
DLLs). The wrappers cost a little on every call they count: take fps from runs
without `VICTORY_TIMELINE`, and the rate from runs with it.
`VICTORY_TIMELINE_AT` past the end of the run keeps the timeline itself from
recording.

```sh
cargo build --profile diag -p victory --features diagnostics
# fps, memory, five minutes each on the heavy-room route:
scripts/play-linux.sh                                   # control build (main at 13fa904), then this one
scripts/play-linux.sh VICTORY_REGION_TREE=1
# the rate, this build, the same route:
scripts/play-linux.sh VICTORY_TIMELINE=timeline.json VICTORY_TIMELINE_AT=100000
scripts/play-linux.sh VICTORY_TIMELINE=timeline.json VICTORY_TIMELINE_AT=100000 VICTORY_REGION_TREE=1
```

Medians over a run's log (`<log>`, as for the parts line):

```sh
median() { sort -n | awk '{ a[NR] = $1 } END { print a[int((NR + 1) / 2)] }'; }
grep -o 'virtualquery per_s=[0-9]*' <log> | cut -d= -f2 | median
for f in lookups hits misses dropped views view_committed_mb view_resident_mb; do
  printf '%s ' "$f"; grep -o "regions .*" <log> | grep -o " $f=[0-9]*" | cut -d= -f2 | median
done
```

### Results

Reference machine as above. Filled in by the operator; empty cells are not
measured yet. `VirtualQuery`/s comes from the timeline runs, everything else
from the runs without it; the control (`13fa904`) has no counter. Acceptance
(#4): fewer than 1,000 `VirtualQuery` a second with the flag.

| Build | flag | fps median | p10 | p90 | 1% low | p99 frame (ms) | RSS max (GB) | RSS slope (MB/min) | VRAM max (GB) | `VirtualQuery`/s | lookups/s | hits/s | misses/s | views | view committed (MB) | view resident (MB) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| control `13fa904` | unset | | | | | | | | | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| P1 | unset | | | | | | | | | | n/a | n/a | n/a | n/a | n/a | n/a |
| P1 | `1` | | | | | | | | | | | | | | | |

## Pipelines (P2)

With `VICTORY_FRAME_PARTS=1`, a second line follows the `parts` line each
second, on the meter thread (#5). The `parts` line is unchanged.

```
pipelines total=<n> hit=<n> miss=<n> translate_us=<n> warm=<n>
```

Over the second before the line, not per frame: shaders looked up in the
translation cache (`total`), found there (`hit`), translated (`miss`); the
microseconds spent translating, all threads together (per shader:
`translate_us / miss`); and title pipelines started early because an
earlier run's list named them (`warm`, the warm-up of loading). Unset: no line
and no translation is timed.

Translations are keyed (`victory_pipeline::Translation`) by the container's
bytes, the translator (`TRANSLATOR_VERSION`, or its sources with
`VICTORY_SHADER_KEY=source`), the shader model every translation targets
(`TARGET_SHADER_MODEL`, 6.6), and the emit options and host settings. The
first run of this build translates every shader again, once.

### Producing it

As for the parts line; the load is timed from start to the first world line:

```sh
cargo build --profile diag -p victory --features diagnostics
scripts/play-linux.sh VICTORY_FRAME_PARTS=1
```

Sums over a run's log (`<log>`), the whole load included:

```sh
grep -o 'pipelines total=.*' <log> | awk '{
  for (i = 2; i <= NF; i++) { split($i, kv, "="); sum[kv[1]] += kv[2] }
} END {
  printf "total %d hit %d miss %d warm %d translate_ms %.0f per_miss_ms %.2f\n",
    sum["total"], sum["hit"], sum["miss"], sum["warm"], sum["translate_us"] / 1000,
    sum["miss"] ? sum["translate_us"] / 1000 / sum["miss"] : 0
}'
```

### Results

Reference machine as above, filled in by the operator. A cold cache is an empty
cache folder (or the first run of this build); a warm one is the run after.
Acceptance (#5): load to world under 60 s both ways, no `lost-pipelines.txt`
after a full session.

| Build | cache | load to world (s) | total | hit | miss | translate (ms) | per miss (ms) | warm | pipelines lost |
|---|---|---|---|---|---|---|---|---|---|
| control `13fa904` | cold | | n/a | n/a | n/a | n/a | n/a | n/a | |
| control `13fa904` | warm | | n/a | n/a | n/a | n/a | n/a | n/a | |
| P2 | cold | | | | | | | | |
| P2 | warm | | | | | | | | |

## Ray tracing (P3)

The title's own structures and builder (#6, `docs/fork-ray-tracing.md`). In
diagnostics builds, while the builder is asked for (`VICTORY_BVH_BUILDER=1`
or `VICTORY_RT_SHADOWS=2`), once a second:

```
structures card_mb=<n> limit_mb=<n> builder=<on|off> raced=<n> overlaps=<n> no_header=<n> live=<n>
```

`card_mb` of title memory by address on the card against `limit_mb`
(`VICTORY_MEMORY_CARD_MB`, 4096; past it the builder is off for the rest of
the run, one line); with `VICTORY_BVH_TRACE=1`, since the start: copies
recorded before their compacted size came (`raced`), copies that landed over a
live structure (`overlaps`, each also logged on a line of its own beginning
`bvh trace:` and containing `overlap:`), destinations without a structure's
header (`no_header`), and the live structures now. Nothing is refused.

### Producing it

The heavy-room route, five minutes each, except the last row (60 minutes):

```sh
cargo build --profile diag -p victory --features diagnostics
scripts/play-linux.sh                                                     # control build (main at 13fa904), then this one
scripts/play-linux.sh --raytracing                                        # builder, shadows left out (as before)
scripts/play-linux.sh VICTORY_RT_SHADOWS=2                                # the same through the new value
scripts/play-linux.sh VICTORY_RT_SHADOWS=2 VICTORY_BVH_TRACE=1            # the trace (slower: fps not taken from it)
```

From a run's log (`<log>`): the last `structures` line, the overlaps, and the
copies recorded before their size came:

```sh
grep -o 'structures card_mb=.*' <log> | tail -1
grep -c 'bvh trace: .*overlap:' <log>
grep -c 'bvh trace: .*before its size came' <log>
grep -o '[0-9.]* pages that had no copy' <log> | tail -1   # per frame, from the ten-second "title memory by address" line
```

### Results

Reference machine as above, filled in by the operator. Acceptance (#6): no
overlaps logged; with the builder, the heavy room at 9 fps median or more;
without it, the control within noise; `VICTORY_RT_SHADOWS=2` for 60 minutes on
8 GB with no device lost.

| Build | switches | minutes | fps median | p10 | 1% low | faulted pages / frame | card_mb max | builder at the end | raced | overlaps | no_header | device lost |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| control `13fa904` | none | 5 | | | | | n/a | n/a | n/a | n/a | n/a | |
| P3 | none | 5 | | | | | n/a | n/a | n/a | n/a | n/a | |
| P3 | `--raytracing` | 5 | | | | | | | n/a | n/a | n/a | |
| P3 | `VICTORY_RT_SHADOWS=2` | 5 | | | | | | | n/a | n/a | n/a | |
| P3 | `VICTORY_RT_SHADOWS=2 VICTORY_BVH_TRACE=1` | 5 | n/a | n/a | n/a | | | | | | | |
| P3 | `VICTORY_RT_SHADOWS=2` | 60 | | | | | | | n/a | n/a | n/a | |

## Upscaling gate (P4)

No upscaler in the layer: the title renders below its output and upscales
itself, and the frame presented is that output. The gate, the call sites, and
the `VICTORY_FSR=1` scan for motion-vector passes (with its table) are in
[upscaling.md](upscaling.md). The render scale's own lever is
`VICTORY_RENDER_SCALE` (Series X) or `VICTORY_FFX_SCALE` (Series S, 2/3 and
up); a run with one changes GPU time only, and the `parts` line shows the
prepare-bound CPU cost unchanged.

## Frame generation (P5)

A probe, no interpolation (#8, [frame-generation.md](frame-generation.md)).
With `VICTORY_FSR_FG=1`, two lines when the swap chain is made (`frame
generation probe: ...`), and once a second on the meter thread:

```
present latency median_ms=<x> p95_ms=<x> frames=<n> (the title's first submission of a frame to the end of its present)
```

### Producing it

Sixty seconds in the world (the heavy room), the diagnostics build:

```sh
cargo build --profile diag -p victory --features diagnostics
timeout 300 scripts/play-linux.sh VICTORY_FSR_FG=1    # leave the world after 60 s of play, or let the timeout end it
```

The lines land in that run's log (`<log>`, the launcher's log folder). The
probe's two lines, and the medians of the per-second latencies over the world
lines:

```sh
grep 'frame generation probe' <log>
median() { sort -n | awk '{ a[NR] = $1 } END { print a[int((NR + 1) / 2)] }'; }
grep -o 'present latency median_ms=[0-9.]*' <log> | cut -d= -f2 | median
grep -o 'p95_ms=[0-9.]*' <log> | cut -d= -f2 | median
```

### Results

Reference machine as above, filled in by the operator.

| Profile | tearing supported | asks for tearing | IDXGISwapChain2 | waitable object | maximum frame latency | latency median (ms) | latency p95 (ms) | fps median |
|---|---|---|---|---|---|---|---|---|
| Series S | | | | | | | | |
