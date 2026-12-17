# claim — advisory ownership marker on a PlanningItem

## SYNOPSIS
    syscribe -m <root> claim <PI-id> --by <agent-id> [--dry-run]

## DESCRIPTION
Sets `claimedBy:`/`claimedAt:` on a `PlanningItem` — a coordination signal for
running several agents against one model concurrently ("is anyone already on
this?"), not a filesystem lock. Refuses (no file written) when the item is
already `status: done` (nothing to claim), or already claimed by a *different*
`--by` value; re-claiming with the same `--by` is allowed and refreshes
`claimedAt:`.

**Leases.** A claim lasts `[agents] claim_ttl` (default `24h`) from
`claimedAt`. An expired claim no longer blocks another agent: its `claim`
takes the item over, refreshes both fields and says
`took over <PI>'s expired claim by <who> (claimed <when>)`. A live claim by
someone else is still refused, with the time it expires. Re-claim to keep a
task longer than the lease. `next` offers an item whose claim expired, and
`W311` no longer counts it as active (`syscribe help policy`).

`claimedBy`/`claimedAt` are visible in `show <PI-id>` (an expired claim is
marked) and in `list PlanningItem --json` (with `claimExpired`). Two simultaneously-active (`in_progress` or
claimed) `PlanningItem`s that overlap by `achieves:` or an `evidence[].path`
raise `W311` on the next `validate` — the same signal, surfaced automatically.

## OPTIONS
    --by <agent-id>   Required. Opaque claimant id (an agent/session id).
    --dry-run         Preview the unified diff without writing.
    --json            One result envelope instead of text (see `help`).

`--by` is also the actor for `--commit`: with it, the claim is committed with this agent as author.

## EXAMPLES
    # against the bundled PlanningItem example (examples/planning-item/model/)
    syscribe -m examples/planning-item/model/ claim PI-RTH-DOCS-001 --by agent-session-01VRUS
    syscribe -m examples/planning-item/model/ claim PI-RTH-DOCS-001 --by agent-session-01VRUS --dry-run

## SEE ALSO
    release, next, policy, set, show
