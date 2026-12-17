# next-id — next available stable ID for a prefix

## SYNOPSIS
    syscribe -m <root> next-id <id-prefix>
    syscribe -m <root> next-id <id-prefix> --reserve [--count <N>] [--by <who>]
    syscribe -m <root> next-id --release <id>
    syscribe -m <root> next-id --list-reserved [--json]

## DESCRIPTION
Prints the next non-colliding stable ID for a prefix (Requirement, TestCase, ADR,
and the safety/security id families), so a new element gets a unique id.

The number is one past the highest in use — by an element's `id`, named by an overlay's
`overlays:` (ADR-SYS-OVERLAY-001), even a dangling overlay whose requirement was pruned from
its source, so a new requirement never inherits an orphaned overlay — or reserved.

A plain `next-id` records nothing, so two scripts or agents that ask before either has
written its element get the same id. When others may allocate ids at the same time, reserve
instead: `--reserve` allocates the next `N` ids (default 1), prints them one per line and
records each with its owner (`--by`) and time, so every later `next-id`, reserving or not,
skips them. Concurrent `--reserve` runs never return the same id (an exclusive lock guards the
store).

A reservation ends when an element with that id exists (dropped by the next `next-id` run),
with `--release <id>`, or when it is older than `[ids] reservation_ttl` in `.syscribe.toml`
(default `24h`; `30m`, `7d`, `90s` also work; a malformed value is `W046`). `validate` reports a
reservation that expired with no element as the informational `I012`.

Reservations are stored in `<git common dir>/syscribe/reserved-ids.json` — shared by every
worktree of the clone, never committed — or, outside git, in
`<model>/.syscribe/reserved-ids.json`; they are kept per model root.

## OPTIONS
    --reserve          Reserve the ids instead of only printing the next one.
    --count <N>        With --reserve: how many consecutive ids (1-1000, default 1).
    --by <who>         With --reserve: who the ids are for (an agent id or user name).
    --release <id>     End the reservation of <id> (exit 1 when it is not reserved).
    --list-reserved    List the model's live reservations: id, owner, time, expiry.
    --json             With --list-reserved: a JSON array of {id, by, at, expiresAt}.

## EXAMPLES
    syscribe -m model/ next-id REQ-UAV-NAV
    syscribe -m model/ next-id TC-SCHED
    syscribe -m model/ next-id --list-reserved --json
    syscribe -m <root> next-id REQ-UAV-NAV --reserve --by agent-3
    syscribe -m <root> next-id TC-SCHED --reserve --count 3 --by agent-3
    syscribe -m <root> next-id --release REQ-UAV-NAV-014

## SEE ALSO
    template, check-ref, claim
