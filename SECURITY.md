# Security

## Reporting

Report a vulnerability privately through GitHub's private vulnerability
reporting: the repository's **Security** tab, then **Report a vulnerability**.
Do not open a public issue for it. Reports are read by the owner; expect an
answer within a week.

## Scope

In scope: the layer's own code in this repository, the crates under
`crates/` and `apps/`, `xtask`, the launchers under `scripts/`, the wineserver
build under `linux/wineserver/` and the CI workflows. For example: memory
safety in the loader or the runtime services, a path the layer writes outside
its folders, a workflow that runs untrusted input.

Out of scope: the title and its files (report those to their publisher),
Proton, Wine and vkd3d-proton themselves (report upstream), and the GPU
driver.

## What not to paste

Neither in a report nor in an issue:

- game files, shader dumps, screenshots of the game, or anything else taken
  from the title (`docs/asset-policy.md`);
- your home directory's paths, user name, Steam or Xbox account identifiers,
  machine names or serial numbers (replace them with placeholders);
- tokens, keys or anything from a `.env` file.
