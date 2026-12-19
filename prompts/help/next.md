# next — the PlanningItem an agent should take next, with the reasons for the rest

## SYNOPSIS
    syscribe -m <root> next [--limit N] [--json]

## DESCRIPTION
Answers "what should I work on?" for any agent harness in one call (GH #485). It offers the `PlanningItem`s that are
`todo` or `in_progress`, unclaimed, a leaf (a composite is worked through its steps), with every `blockedBy:` met and
no open question reserved to a person. A composite whose steps are all `done` is offered too, as work to close
(GH #604): its note reads `composite: all N step(s) done — close it or add steps`, and `done <PI>` says whether it
may be closed (its steps pass; its own proof, `W310`, is judged as for any item). Work that was started and left (`in_progress`, unclaimed) comes first, then
items by id. Each candidate lists its hazards: an open question an agent may answer, and overlap with active work by
a shared `achieves:` requirement (`W311`). Everything not offered is listed with the reason: claimed by whom, blocked
by what, waiting on a person, a composite with open steps, or a status such as `blocked`.

A claim holds an item only for `[agents] claim_ttl` (default `24h`) after its `claimedAt`: an item whose claim
expired is offered again, with `expiredClaim: {by, at}` and a hazard saying `claim` takes it over.

A blocker is met when a PlanningItem is `done`, an ADR is `accepted`, a Requirement is `implemented` or `verified`,
and a cited question (`blockedBy: [PI-X#Q1]`, GH #595) is `answered` or `deferred` — an open one is reported as
`blocked by PI-X#Q1 (open question)`; an unresolved `blockedBy:` entry holds the item back.

The command only reads. To take the item: `claim <PI> --by <agent>`; for its briefing: `context <PI>`.

## OPTIONS
    --limit N   How many candidates to list (default 5).
    --json      `{schemaVersion, next, candidates, candidateCount, skipped}`; `next` is null when nothing is offered.
                Each candidate has `kind`: `work` (a leaf) or `close` (a composite whose steps are all done, with
                `stepsDone` and a `note`; both are null for `work`). Each skipped item has `kind` beside its prose
                `reason`: `status`, `claimed`, `openSteps`, `blocked` or `waitingOnPerson` — match on `kind`, not
                on the reason text.

Exit `0` when something is offered, `2` when nothing is, `1` on a usage error.

## EXAMPLES
    # against the bundled PlanningItem example (examples/planning-item/model/)
    syscribe -m examples/planning-item/model/ next
    syscribe -m examples/planning-item/model/ next --json --limit 1

## SEE ALSO
    done, claim, release, context, steps, questions
