# Repository settings

What `ErRusso/ViceTux` is set to outside its files, and the `gh` commands
that set it up again from scratch (#10). Run them as the owner, with `gh auth
login` done. `R=ErRusso/ViceTux` below.

## General

| Setting | Value |
|---|---|
| Issues | on, open to anyone |
| Wiki | off: issues are the only venue |
| Delete branch on merge | on |
| Dependabot alerts | on |
| Private vulnerability reporting | on (`SECURITY.md`) |

```sh
R=ErRusso/ViceTux
gh api -X PATCH repos/$R -F has_issues=true -F has_wiki=false -F delete_branch_on_merge=true
gh api -X PUT repos/$R/vulnerability-alerts
gh api -X PUT repos/$R/private-vulnerability-reporting
```

## Rulesets

Two rulesets. `main` takes changes only through a pull request, merged by
squash or rebase, with a linear history and no deletion or force-push; the
rewrite's branches under `gdkx/` refuse force-pushes. Phase branches
(`p0/**`, `p1/**`, ...) are not covered: a phase branch may be force-pushed by
its author after a rebase the supervisor asked for.

`main: PR only, owner merges`:

```json
{
  "name": "main: PR only, owner merges",
  "target": "branch",
  "enforcement": "active",
  "conditions": { "ref_name": { "include": ["~DEFAULT_BRANCH"], "exclude": [] } },
  "bypass_actors": [],
  "rules": [
    { "type": "deletion" },
    { "type": "non_fast_forward" },
    { "type": "required_linear_history" },
    {
      "type": "pull_request",
      "parameters": {
        "allowed_merge_methods": ["squash", "rebase"],
        "dismiss_stale_reviews_on_push": false,
        "require_code_owner_review": false,
        "require_last_push_approval": false,
        "required_approving_review_count": 0,
        "required_review_thread_resolution": false
      }
    }
  ]
}
```

Reading it back (`gh api repos/$R/rulesets/<id>`) also shows
`"require_extra_approval_for_unattributed_changes": true` and
`"required_reviewers": []` in the pull request rule. They are left out above:
whether the create call accepts or needs them was not tried. Compare a
read-back after recreating it, and add them if they differ.

`gdkx phase branches: no force-push`:

```json
{
  "name": "gdkx phase branches: no force-push",
  "target": "branch",
  "enforcement": "active",
  "conditions": { "ref_name": { "include": ["refs/heads/gdkx/**"], "exclude": [] } },
  "bypass_actors": [],
  "rules": [{ "type": "non_fast_forward" }]
}
```

With each saved to a file of its name:

```sh
gh api -X POST repos/$R/rulesets --input main-ruleset.json
gh api -X POST repos/$R/rulesets --input gdkx-ruleset.json
gh api repos/$R/rulesets            # both listed
```

A second maintainer can be made to review: `.github/CODEOWNERS` names the
owner for every path; set `require_code_owner_review` to `true` in the first
ruleset then.

## Pull requests from others

Forking cannot be turned off here: `allow_forking=false` is refused for a
public repository owned by a user (`422`, "can only be changed on org-owned
private repositories"). The enforcement is a workflow,
`.github/workflows/close-external-prs.yml`: a pull request from anyone but the
owner is closed with a comment linking the issue forms.

Optionally, for a time, interactions (issues, comments, pull requests) can be
limited to people who have contributed before or to collaborators:

```sh
gh api -X PUT repos/$R/interaction-limits -f limit=collaborators_only -f expiry=one_month
gh api -X DELETE repos/$R/interaction-limits   # lift it
```

## Labels

Besides GitHub's defaults:

```sh
for l in "graphics:5319e7" "performance:fbca04" "memory:c5def5" "shaders:1d76db" \
         "ray-tracing:0e8a16" "fsr:d93f0b" "platform: linux:000000" "phase: gdkx:bfd4f2"; do
  gh label create "${l%:*}" --color "${l##*:}" --repo $R --force
done
```

## Issue forms and CI

Not settings, but what the settings rely on: the issue forms in
`.github/ISSUE_TEMPLATE/` (blank issues off in `config.yml`), the pull request
template, `CODEOWNERS`, Dependabot's schedule in `.github/dependabot.yml`, and
CI in `.github/workflows/ci.yml` (Clippy, Default tests, Diagnostics tests on
Windows; Linux and Deny on Ubuntu; actions pinned by commit).
