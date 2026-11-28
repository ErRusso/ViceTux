# Contributing

## Issues only

ViceTux takes contributions as **issues**: bug reports, measurements from
other cards, build problems, findings. Open one with the forms on the
[new issue page](https://github.com/ErRusso/ViceTux/issues/new/choose).

Pull requests are the owner's only. A pull request from anyone else is closed
automatically by `.github/workflows/close-external-prs.yml`, with a link to
the issue forms. This is not a judgement of the change: every change here is
measured on the reference machine against a control build before it lands,
and the history is kept to one reviewed phase at a time. If you have a fix,
describe it in an issue, with the diff in a code block if it is short.

## How to report

- The build commit (`git rev-parse --short HEAD`), `diag` or `release`, the
  console profile (`series-s` or `series-x`), the Proton version, the GPU and
  its driver.
- A log excerpt: the launcher writes one file per run to
  `~/.local/share/vice-tay/logs/`. Paste the lines around the problem, and for
  a slowdown an early and a late sample of the once-a-second frame lines.
- If pipelines are missing, `lost-pipelines.txt` from the pipeline cache and
  the log lines that say "a pipeline worker died".
- Remove personal paths and account identifiers first.

## Never in an issue or the repository

The title's files, in any form: assets, the executable or parts of it,
shader dumps, converted data, screenshots or captures of the game. See
[docs/asset-policy.md](docs/asset-policy.md). `cargo xtask policy` enforces
it for the repository.

## How the owner's work is organised

The current rewrite is tracked in issue #2 and its phase issues. Each phase is
a branch (`p0/...`, `p1/...`) from `gdkx/2026.10-rewrite` and one pull request
into it, whose body starts with `Part of #2` and names its phase issue. New
behaviour goes behind an environment switch (`VICTORY_*`), off by default;
with it unset, the build behaves as the control build does. Measurements go in
[docs/measurements.md](docs/measurements.md), sessions in
[docs/tests.md](docs/tests.md).

## Code style

- Rust toolchain 1.98.1 (`rust-toolchain.toml`), MSRV 1.88, target
  `x86_64-pc-windows-msvc` built on Linux with `cargo xwin`.
- `cargo xwin clippy --locked --target x86_64-pc-windows-msvc --workspace
  --all-targets -- -D warnings`, with and without `--all-features`: no
  warnings, no `#[allow]` outside the crate that owns the code.
- `cargo fmt` on the code you change (`rustfmt.toml`); the tree predates the
  formatter's current settings, so do not reformat files you do not touch.
- `cargo xtask policy` (install the pre-commit hook with
  `cargo xtask install-hooks`) and `cargo deny check`.
- First-party Rust files start with `// SPDX-License-Identifier: GPL-3.0-or-later`.
