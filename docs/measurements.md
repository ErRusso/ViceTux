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
