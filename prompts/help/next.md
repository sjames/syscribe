# next — the PlanningItem an agent should take next, with the reasons for the rest

## SYNOPSIS
    syscribe -m <root> next [--limit N] [--as-of YYYY-MM-DD] [--json]

## DESCRIPTION
Answers "what should I work on?" for any agent harness in one call (GH #485). It offers the `PlanningItem`s that are
`todo` or `in_progress`, unclaimed, a leaf (a composite is worked through its steps), with every `blockedBy:` met and
no open question reserved to a person. A composite whose steps are all `done` is offered too, as work to close
(GH #604): its note reads `composite: all N step(s) done — close it or add steps`, and `done <PI>` says whether it
may be closed (its steps pass; its own proof, `W310`, is judged as for any item).

The most pressing item comes first (GH #622, `ADR-SYS-PLANITEM-002`): candidates are ordered by their effective
priority (`urgent`, `high`, `medium`, `low`), then work that was started and left (`in_progress`, unclaimed), then by
id. An item's own priority is its optional `priority:` (absent ranks as `medium`). Its effective priority is the
highest own priority of the item and of every open item that waits on it, directly or transitively: an open item
named in `blockedBy:`, an open step of a composite (the composite waits on it), and an open item whose `achieves:`
names an unmet non-PlanningItem blocker (an undecided ADR). A met blocker and a cited question raise nothing. So the
open step of a `low` composite that blocks an `urgent` bug is offered as `urgent`, "raised by" the bug. Priority
never changes which items are offered, only their order; a model with no `priority:` gets the plain
resumable-then-id order. Nothing is written: once the waiting item is done the step returns to its own priority. Each candidate lists its hazards: an open question an agent may answer, and overlap with active work by
a shared `achieves:` requirement (`W311`). Everything not offered is listed with the reason: claimed by whom, blocked
by what, waiting on a person, a composite with open steps, or a status such as `blocked`.

A claim holds an item only for `[agents] claim_ttl` (default `24h`) after its `claimedAt`: an item whose claim
expired is offered again, with `expiredClaim: {by, at}` and a hazard saying `claim` takes it over.

A blocker is met when a PlanningItem is `done`, an ADR is `accepted`, a Requirement is `implemented` or `verified`,
and a cited question (`blockedBy: [PI-X#Q1]`, GH #595) is `answered` or `deferred` — an open one is reported as
`blocked by PI-X#Q1 (open question)`; an unresolved `blockedBy:` entry holds the item back.

The command only reads. To take the item: `claim <PI> --by <agent>`; for its briefing: `context <PI>`.

A recurring item (`recurs:`, GH #638) is offered only while its occurrence is overdue, due, soon or never done,
as of `--as-of` (default today); otherwise it is skipped with kind `notDue`. Within an effective priority, due
recurring items come first (overdue, then due, then soon); the clock never raises a priority. Log the occurrence
with `set <PI> completion.add`, never `status=done` (which ends the recurrence).

## OPTIONS
    --limit N   How many candidates to list (default 5).
    --as-of D   Judge recurring items as of this date (YYYY-MM-DD or `today`; default today).
                `--json` echoes it as `asOf`, and each candidate carries `due` (`{state, nextDue}`, null when
                the item does not recur).
    --json      `{schemaVersion, next, candidates, candidateCount, skipped}`; `next` is null when nothing is offered.
                Each candidate has `kind`: `work` (a leaf) or `close` (a composite whose steps are all done, with
                `stepsDone` and a `note`; both are null for `work`). Each skipped item has `kind` beside its prose
                `reason`: `status`, `claimed`, `openSteps`, `blocked`, `waitingOnPerson` or `notDue` — match on `kind`, not
                on the reason text. Every candidate and skipped item carries `priority` (its own, null when
                absent), `effectivePriority` (always one of the four), `raisedBy` (the nearest open item whose own
                priority is the effective one, ties by id; null when nothing raises it) and `raisedVia` (the items
                from `raisedBy` to this one, this one excluded; null likewise). The text shows the effective
                priority beside the status, with `raised by PI-X`.

Exit `0` when something is offered, `2` when nothing is, `1` on a usage error.

## EXAMPLES
    # against the bundled PlanningItem example (examples/planning-item/model/)
    syscribe -m examples/planning-item/model/ next
    syscribe -m examples/planning-item/model/ next --json --limit 1

## SEE ALSO
    done, claim, release, context, steps, questions
