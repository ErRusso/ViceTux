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
