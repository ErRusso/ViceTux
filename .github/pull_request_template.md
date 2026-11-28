<!-- Pull requests are opened by the owner's phase work only; others are closed automatically (CONTRIBUTING.md). -->

Part of #2
Refs #<!-- phase issue; `Closes` only once the operator's measurements are in -->

## What changed

## Verification
<!-- commands and their result lines only -->

## Operator measurements required

## Risks

## Checklist

- [ ] Sub-issue linked above, every commit scoped to it
- [ ] `VICTORY_*` flag involved: <!-- name, or "none" --> — read once, unset/unknown = existing path, unknown warns once
- [ ] Flag unset: behaviour, allocations and draw-path cost identical to the control build
- [ ] Control-build A/B described under "Operator measurements required" (same route, same profile)
- [ ] Files touched listed; no game files, GDKX material, machine-local paths or `target/`
- [ ] `cargo xwin build`, `cargo xwin clippy -- -D warnings` (with and without `--all-features`), tests, `cargo xtask policy`, `cargo deny check`
