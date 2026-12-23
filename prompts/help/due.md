# due — the agenda of recurring checks and expiry dates as of a calendar date

## SYNOPSIS
    syscribe -m <root> due [--as-of YYYY-MM-DD|today] [--within <period>] [--type <T>]... [--config <C>]
        [--overdue] [--json] [--format text|json|ics]

## DESCRIPTION
Lists every element that recurs or expires (GH #638, `ADR-SYS-RECUR-001`) with its last done date and where that
date came from, its next due date, its state and the days left, sorted by due date. Use it instead of computing
dates yourself.

What recurs: a `TestCase`, `PlanningItem` or `ReviewRecord` with `recurs:`, and an element of a project type
declared `recurs = true` in `[types.<Name>]`. `recurs:` is a period — a single-unit ISO 8601 duration `P<n>D`,
`P<n>W`, `P<n>M`, `P<n>Y`, or a word: `daily`, `weekly`, `monthly`, `quarterly`, `yearly`, `annually`,
`every <n> days|weeks|months|years` — or a map:

    recurs:
      every: P1Y          # the period (required)
      on: "03-01"         # a fixed calendar point: "MM-DD" for years, "DD" for months, a weekday for weeks
      since: 2026-01-01   # the first due date (or the clock start when never done)
      grace: P14D         # how long after the due date before it is overdue (default none)
      lead: P30D          # the "soon" window before the due date (default [due] within, P30D)
      until: 2030-12-31   # no occurrence falls due after this date

Without `on:` the schedule floats: the next due date is the last done date plus the period (never done: `since:`,
else due at once, state `never`). With `on:` the due dates are a calendar grid; a completion counts for the latest
grid point whose `lead` window has opened by its date, so a task done a few days early counts for the upcoming
occurrence and one done late does not skip the next. Month arithmetic clamps to the month's last day
(`2026-01-31 + P1M = 2026-02-28`), always from the anchor.

The done date, per type: a TestCase — the date of its latest passing result (`finishedAt`, else `startedAt`, in the
timestamp's own UTC offset, else the date it was ingested), kept as `lastPass` in the results sidecar when a later
run fails (shown `failing`); with `runsOn:` rigs, the oldest of the per-rig latest passes. A PlanningItem — the
latest `completions:` entry with `outcome: done` (log one with `set <PI> completion.add`; never set a recurring
item `done` for an occurrence: `status: done` ends the recurrence). A ReviewRecord — the latest `reviewDate` of a
`closed` record among the one carrying `recurs:` and those whose `repeats:` names it. A user type — its
`completions:` log, or the `date` field its declaration names in `doneField`.

Expiry dates: a declared `date` field with `expires = true` (optional `lead = "P6M"`), `TestEnvironment.calibrationDue`
and `ResidualRisk.expires`. An element in a terminal status (a retired TestCase or rig, a waived review, a rejected or
mitigated risk, a user type's status other than its first — or other than `[due] active_statuses`) is left off.

States: `overdue` (past the due date plus grace), `due` (from the due date to the end of the grace), `soon` (within
the lead or `--within` window), `ok`, `never` (never done, no `since:`), `failing` (a TestCase whose latest run failed
after its last pass), `expired`, `expiring`, `ended` (`until:` passed, or the recurring PlanningItem is `done`).

`validate` without `--as-of` reads no clock; `validate --as-of D` adds `W780` (overdue or never done), `W781`
(expired), `I780` (due or soon), `I781` (expiring), `W782` (the done date cannot be determined) and `W783` (a
calibration due date passed while `calibrationStatus: valid`), and `W943` for an expired ResidualRisk.

## OPTIONS
    --as-of <date>   The calendar date to judge at: YYYY-MM-DD, or `today` (the default: the local date).
    --within <p>     The "soon" window for this run (P30D, 30d, P2W, every 6 weeks); default `[due] within`.
    --type <T>       Only elements of type T (repeatable, or comma-separated).
    --config <C>     Project onto a Configuration first: what it deselects is not on that variant's agenda.
    --overdue        A gate: exit 2 when an item (not in draft) is overdue, never done or expired.
    --json           `{schemaVersion, asOf, within, items: [{id, qualifiedName, name, type, file, status, kind
                     (recurring|expiry), field, recurs, every, anchor (floating|fixed), on, grace, lead, until,
                     lastDone, doneSource, nextDue, graceUntil, state, scheduleState, daysLeft, draft, rrule,
                     undetermined}], counts}`.
    --format ics     An iCalendar (RFC 5545) to-do list: one VTODO per item with DUE the next due date and an RRULE
                     from `every`/`on` (`FREQ=MONTHLY;INTERVAL=1;BYMONTHDAY=1`), to subscribe from a calendar app.

`[due]` in `.syscribe.toml`: `within = "P30D"` (the default soon window) and `[due.active_statuses]`
`<Type> = ["status", …]` (the statuses that keep an element of that type on the agenda).

Exit `0`, or `2` with `--overdue` when the gate trips, `1` on a usage error.

## EXAMPLES
    syscribe -m examples/life/model due --as-of 2026-12-23
    syscribe -m model/ due --type TestCase --overdue                 # CI: a proof test is overdue
    syscribe -m model/ due --format ics > agenda.ics
    syscribe -m model/ validate --as-of today --deny W780            # CI gate through validate
    syscribe -m examples/life/model set PI-LIFE-004 completion.add note="All alarms chirp" --by ana --dry-run
