---
type: Requirement
id: REQ-TRS-PICOMMIT-002
name: "A commit evidence entry names the git repository that holds the commit"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-PLANITEM-000]
breakdownAdr: Decisions::PlanningItemADR
tags:
  - planning
  - multi-repo
---

A `PlanningItem` `evidence: - commit:` entry shall be able to name the git repository that holds the commit, so commit evidence works when the code lives in a git submodule or a sibling checkout rather than in the model's own repository (GH #588).

## Behavior

- An optional `repo: <dir>` on a `commit:` entry names the repository: a directory relative to the repository root that `repo:` paths already resolve against (`repo_root` in `.syscribe.toml`, else the git work tree containing the model). Nothing is specific to submodules or to the `repo` tool, and the repository is named, never searched for. An entry without `repo:` behaves exactly as in `REQ-TRS-PICOMMIT-001`.
- The commit is resolved in that repository; lookups are keyed by (repository, hash), so the same hash under two `repo:` values is resolved separately, and each repository is asked once per run. An unknown, ambiguous or non-commit hash is `E728`, and the message names the repository it was checked in.
- `E728` also reports, naming the path: a `repo:` that is malformed (empty, not a string, absolute, or containing `..`); one that is not a directory; and one that is not the top of a git work tree of its own — a plain directory inside the model's repository, or an uninitialised submodule, never falls back to the enclosing repository. A `repo:` on an entry with no `commit:` is `E728` too.
- A `repo:` whose directory does not exist — the repository is not checked out, which is normal in a partial checkout made with the `repo` tool — is the warning `W334`, naming the path: reported, not left silent, and gateable with `--deny W334` (owner decision 2026-12-19). The commit cannot be checked, so it counts as evidence for `E719` and `W321` like a commit where git cannot be run, and `W320` does not judge it. A `repo:` containing `..` stays `E728` whether or not the directory exists.
- A waived entry (`rationale:`) is not checked: neither `E728` nor `W334` is raised for it.
- `W320` reads the paths the commit changed in the entry's own repository; `W321` counts a commit that resolves in its own repository.
- `set <PI> evidence.add commit=<sha> repo=<dir>` writes the `repo:` key after the same checks, refusing with nothing written otherwise; `repo=` without `commit=` is refused, and so is a `repo=` that is not checked out — `set` records only a commit it could verify. The MCP write tools accept the key (the guarded write applies `E728`).
- `steps --json` (`commits: [{commit, repo?, sha?, subject?, status, problem?}]`, `status` adding `repo-unavailable`, also for a repository that is not checked out) and `context` show the repository beside the resolved sha and subject.
- Without git, behaviour is unchanged: nothing is checked against any repository and no finding is raised (a malformed hash or `repo:` is still reported).
- A commit given in an amendment's `ref:` is out of scope: it is still checked against the model's repository only.
