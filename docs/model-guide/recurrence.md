# Recurring Checks and Expiry Dates

Some checks are never done for good: a safety function's proof test is repeated every year, a
smoke alarm is tested every month, a supplier is audited every two years. Some things stop being
valid on a date: a passport, a calibration, a residual-risk decision. Syscribe models both
(`ADR-SYS-RECUR-001`, spec §12.15) and lists them as an *agenda*:

```bash
syscribe -m model/ due                       # as of today
syscribe -m model/ due --as-of 2026-12-23    # as of a date
syscribe -m model/ due --overdue             # CI: exit 2 when something is overdue or expired
syscribe -m model/ due --format ics > agenda.ics   # subscribe from a calendar app
```

Never compute a due date yourself (and never ask an LLM to): ask `due`.

## Making something recur

Add `recurs:` to a `TestCase`, `PlanningItem`, `ReviewRecord`, or an element of a project type
declared with `recurs = true` in `.syscribe.toml`:

```yaml
recurs: P1Y              # ISO 8601: P30D, P2W, P6M, P1Y
recurs: monthly          # daily, weekly, monthly, quarterly, yearly, annually
recurs: every 6 weeks    # every <n> days|weeks|months|years
recurs:                  # the map form
  every: P1M
  on: "01"               # fixed: the 1st of each month ("MM-DD" yearly, a weekday weekly)
  since: 2026-01-01      # the first due date
  grace: P7D             # overdue only a week after the due date
  lead: P3D              # "soon" three days ahead (default [due] within, P30D)
  until: 2030-12-31      # nothing falls due after this
```

Without `on:` the schedule **floats**: the next due date is the last done date plus the period.
With `on:` it is **fixed** to the calendar; a check done a few days early (within `lead`) counts
for the upcoming date, one done late does not push the next one back. Month arithmetic clamps
(`Jan 31 + 1 month = Feb 28`) and always counts from the anchor.

## When was it last done?

| Element | Done date |
|---|---|
| TestCase | its latest **passing** result (`ingest-results`): the record's `finishedAt`, else `startedAt`, else the ingest date. A later failure keeps the last pass and shows `failing`. With `runsOn:` rigs, the oldest rig's latest pass |
| PlanningItem | the latest `completions:` entry with `outcome: done` |
| ReviewRecord | the latest `reviewDate` of a closed record in its `repeats:` chain |
| project type | its `completions:` log, or the date field its declaration names in `doneField` |

Log an occurrence of a recurring PlanningItem — never set it `done` (that ends the recurrence):

```bash
syscribe -m model/ set PI-HOME-004 completion.add note="All alarms chirp" evidence.path=photos/alarm.jpg --by ana
```

The entry is `{date, outcome: done|skipped|failed, by, evidence, note}`; `date` defaults to today.
`done PI-HOME-004` prints this command for a recurring item. A periodic review is a chain: the
first `ReviewRecord` carries `recurs:`, each later one names it in `repeats:`.

## Expiry dates

```toml
[types.Paperwork.fields.expiresOn]
type = "date"
expires = true
lead = "P6M"          # list it as expiring six months ahead
```

`TestEnvironment.calibrationDue` and `ResidualRisk.expires` are expiry dates too. An element in a
terminal status (retired, waived, rejected, mitigated; for a project type, any status but its active
ones — the first, plus the second when the first is `draft`, or `[due] active_statuses`) is left off.

## States

`overdue` · `due` · `soon` · `ok` · `never` (never done) · `failing` · `expired` · `expiring` ·
`ended` (`until:` passed, or the recurring item is `done`).

## Validation reads no clock

Plain `validate` checks only the
shape (`E780` recurs, `E781` completions, `E782` repeats). Pass a date to get the agenda codes:

```bash
syscribe -m model/ validate --as-of "$(date +%F)" --deny W780 --deny W781
```

`W780` overdue or never done, `W781` expired, `W782` done date undeterminable, `W783` a
calibration due date passed while `calibrationStatus: valid`, `I780` due or soon, `I781`
expiring, and `W943` for an expired residual-risk decision. Draft elements raise none.

Two findings outside recurrence stay on the wall clock by design, with or without `--as-of`: `W311`
(overlapping PlanningItem claims, which stop counting when the `[agents] claim_ttl` lease expires) and `I012`
(an expired `next-id` reservation). Apart from those, the same content gives the same findings on any day.

## Elsewhere

- `next --as-of D` offers a recurring PlanningItem only when it is due, soon, overdue or never done, and
  puts those first within a priority (overdue first); others are skipped as `notDue`.
- `baseline show <BL> --due` shows the agenda as of the baseline's date.
- `export-html --as-of D` adds an Agenda report; the web UI has an **Agenda** page (`/due`) and a
  "Recurrence and expiry" box in the detail panel.
- MCP: `due` (read-only), `asOf` on `validate`; `next_item` judges recurring items as of today.
- `.syscribe.toml` `[due]`: `within = "P30D"` and `[due.active_statuses] <Type> = ["…"]`.
- `completions:` changes never make a trace link suspect or a baseline drift.

Worked example: `examples/life/` (bike service, smoke alarms, passport, weekly plan).

Model-format capability: `recurrence` (since 0.67.0) — list it in `[syscribe] requires` ([Model-Format Capabilities](../reference/capabilities.md)).
