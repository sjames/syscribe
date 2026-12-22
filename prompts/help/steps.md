# steps — a PlanningItem's breakdown as a tree with a roll-up

## SYNOPSIS
    syscribe -m <root> steps <PI> [--open] [--depth N] [--json]

## DESCRIPTION
A step is a child `PlanningItem` (`parent: <PI>`), so this adds a *view*, not a field. It renders
the item's children recursively with each node's status, `assignedTo`, `claimedBy`, what it is
`blockedBy` (a cited question `PI-X#Q1` with its status, GH #595; `--json` adds `waitingOn`, the entries that
still hold the item back), the number of open questions (`?N`) and, for a `done` leaf, whether it has any
evidence, and the commits it names as evidence (`commit <sha>`, GH #455, `commit <sha> in <repo>` for a
commit of another git repository, GH #588; `(unknown)`, `(ambiguous)`, `(malformed)` or `(repo-unavailable)`
when one does not resolve). A node whose effective priority is not `medium` is marked `[high]`, or
`[urgent, raised by PI-X]` when the open work waiting on it raised it (GH #622; see `next`). The header gives the roll-up: `N of M leaves done` and the counts still in progress,
blocked or not started. A node that declares acceptance criteria shows `acceptance <met>/<total>`, a waived
criterion counting as met (GH #624).

The parent's status is not derived from its children and no rule ties them together. Where a
composite item disagrees with its leaves (all leaves done but the item is not; or the item is
`done` with unfinished leaves) the view says so under *Notes (not findings)*; `validate` is
unaffected.

## OPTIONS
    --open        Hide subtrees that are entirely done (the roll-up still counts them).
    --depth N     Show N levels below the item; deeper levels are summarised.
    --json        The tree, roll-up and notes as JSON (schemaVersion 1.0). Each node with commit
                  evidence carries `commits: [{commit, repo?, sha?, subject?, status, problem?}]`,
                  `status` one of resolved, unknown, ambiguous, not-a-commit, malformed, unchecked
                  (no git), repo-unavailable (the entry's `repo:` is malformed, not checked out
                  (W334) or not a git repository of its own; `problem` says which). Every node
                  carries `priority` (own, null when absent), `effectivePriority`, `raisedBy`
                  and `raisedVia` (GH #622). A node that declares acceptance criteria carries
                  `acceptance: [{id, text, state, evidence, waived?, why?}]`, state one of
                  met, waived, unmet (GH #624).

An unknown item, or one that is not a PlanningItem, exits 1.

## EXAMPLES
    # against the bundled PlanningItem example (examples/planning-item/model/)
    syscribe -m examples/planning-item/model/ steps PI-RTH-001
    syscribe -m examples/planning-item/model/ steps PI-RTH-001 --open --depth 2

## SEE ALSO
    questions, claim, set, show
