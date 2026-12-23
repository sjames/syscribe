---
type: ADR
id: ADR-SYS-RECUR-001
name: "Recurring checks and expiry dates: recurs: on TestCase, PlanningItem, ReviewRecord and opted-in user types, an as-of agenda (syscribe due, validate --as-of), plain validate stays clock-free"
status: proposed
tags:
  - recurrence
  - agenda
  - verification
  - user-types
---

## Context

GH #638. Everything in the model is done once. A periodic proof test, a calibration, an annual
safety review, a bike service or a passport renewal is modelled as one element that, once passed,
closed or done, never falls due again. The owner wants recurrence for engineering (IEC 61508
proof tests, ISO/IEC 17025 calibration, periodic reviews) and for the life models that
`ADR-SYS-USERTYPE-001` (GH #637) made possible (`examples/life/`).

**Owner decision already taken (2026-12-23, on the issue):** plain `validate` stays clock-free.
Overdue items are reported by a new `syscribe due` command and by `validate --as-of <date>` when
asked; a CI job that gates on overdue checks runs
`validate --as-of "$(date +%F)" --deny W780`. This ADR decides the rest: the period grammar, the
anchor, what counts as done per type, expiry dates, the codes, and the interactions.

### What the model already has

| Mechanism | Dates it carries | Reads the clock today? |
|---|---|---|
| `TestEnvironment` | `calibrationDue: YYYY-MM-DD`, authored `calibrationStatus: valid\|expired\|unknown` | No: `E893` checks the date shape only; results from an `expired` rig are excluded by the authored status (`result_join.rs`) |
| `ResidualRisk` | `reviewDate`, `expires` | **Yes**: `W943` compares `expires` with `residual_risk::today()` |
| `PlanningItem` claims | `claimedAt` | **Yes**: `W311` and `next` ignore a claim older than `[agents] claim_ttl` |
| Amendments | `date` | Partly: `W324` compares commit history, uses `today()` for uncommitted edits |
| Result records | `provenance.startedAt`/`finishedAt` (RFC 3339, optional) | No. The sidecar keeps the **latest** record per (test, scenario, environment, condition); a later fail replaces an earlier pass |
| `ReviewRecord` | `reviewDate`, `status: open\|closed\|waived` | No |
| `PlanningItem` | no completion date; `evidence:` entries are undated (a `commit:` has a date in git) | No |
| User types | `date` fields (`Possession.warrantyUntil`, `Paperwork.expiresOn`) with no meaning attached | No |

So the model is *already* not quite clock-free (`W943`, claim TTL), and the existing expiry-like
dates (`calibrationDue`, `expires`, `warrantyUntil`) each mean "something must happen by this day"
without any shared reading.

### Engineering precedent

- **IEC 61508-6 / IEC 61511** — a safety function's proof-test interval `T1` is a design input to
  PFDavg; a proof test overdue invalidates the achieved SIL claim. The interval runs from the last
  *successful* proof test; a failed test means a dangerous undetected fault was found and the
  function is degraded until repaired and re-tested.
- **ISO/IEC 17025 §6.4.7, ILAC-G24** — calibration intervals are set per instrument and normally
  counted from the last calibration; equipment past due is out of service. Lab practice keeps a
  "calibrated on / due on" pair.
- **ISO 26262-2 / DO-178C / ARP4754A** — confirmation reviews and audits are event-driven
  (per phase or release) rather than calendar-driven; periodic review is a process-plan
  commitment (an organisation's QMS, ISO 9001 §9.2 internal audits "at planned intervals").
- **MSG-3 / aviation maintenance** — tasks have intervals in several units (flight hours, cycles,
  calendar) with a tolerance ("±10 %" or a fixed window) and "whichever comes first". Calendar
  intervals are counted from the last accomplishment.
- **Life**: services, renewals and habits are either *floating* ("a year after the last service")
  or *fixed* ("the tax return is due on 31 July", "the smoke alarm is tested on the 1st").

### Tool precedent

- **Polarion** has no recurrence on work items; recurring work is modelled as test runs created
  from a template (`Test Run Templates`, scheduled jobs) — each occurrence a new run, the template
  holds the schedule.
- **Jama Connect** has review cycles but no recurrence; periodic re-verification is done by
  re-running test plans and comparing cycles.
- **Jira** core has no recurrence; marketplace apps (Recurring Tasks, Automation "scheduled"
  rules) *create a new issue* per occurrence from a template on a cron/RRULE-like schedule.
- **Calendars / task managers** — **iCalendar RRULE** (RFC 5545 §3.3.10) is the interchange
  grammar (`FREQ=MONTHLY;INTERVAL=6;BYMONTHDAY=1`); Todoist and Things distinguish "every"
  (fixed schedule) from "every!"/"after completion" (floating). CMMS tools (Maximo, Fiix) use
  the same split: time-based fixed vs floating from last completion.

The common shape: a **period**, an **anchor** (fixed schedule vs after completion), an optional
**tolerance**, and a **completion record**. Tools that stay auditable (Polarion, CMMS) keep each
occurrence as a dated record rather than reopening the same item.

## Decision

### D1. One field, `recurs:`, on the types that have a completion record

`recurs:` is accepted on:

| Type | Done date (D4) |
|---|---|
| `TestCase` | the date of its latest passing result |
| `PlanningItem` | the date of its latest `completions:` entry with `outcome: done` |
| `ReviewRecord` | the latest `reviewDate` of a `closed` record in its repetition chain |
| a user type whose `[types.<Name>]` sets `recurs = true` | the latest `completions:` entry, or a declared `date` field named by `doneField` |

On any other built-in type `recurs:` is `W047` (unknown field); on a user type without
`recurs = true` it is `W771`. `TestEnvironment` does not take `recurs:`: its calibration is an
**expiry date** (D5), because the lab authors the due date it was given, not an interval.
`TestPlan` is left out for now (open question 4).

### D2. Grammar: ISO 8601 durations, with words accepted as input

`recurs:` is a string (short form) or a map (full form):

```yaml
recurs: P6M                  # short form: a period

recurs:                      # full form
  every: P1Y                 # required: the period
  on: "03-01"                # optional calendar anchor (D3): MM-DD for years, DD for months, a weekday for weeks
  since: 2026-01-01          # optional: the first due date (fixed) or the clock start when never done (floating)
  grace: P14D                # optional tolerance after the due date before it is overdue (default P0D)
  lead: P30D                 # optional "due soon" window before the due date (default: [due] within, P30D)
  until: 2030-12-31          # optional: no occurrence falls due after this date
```

- A **period** is an ISO 8601 duration restricted to a single unit, `P<n>D`, `P<n>W`, `P<n>M`
  or `P<n>Y`, `n` ≥ 1. Combined durations (`P1Y6M`) and time parts (`PT8H`) are refused: a
  calendar agenda has no sub-day resolution, and one unit keeps month arithmetic unambiguous.
- The **words** `daily`, `weekly`, `monthly`, `quarterly`, `yearly`, `annually` and
  `every <n> day(s)|week(s)|month(s)|year(s)` are accepted and mean exactly `P1D`, `P1W`, `P1M`,
  `P3M`, `P1Y`, `P1Y`, `P<n>D|W|M|Y`. They are an input convenience; `show`, `due --json` and
  `template` print the ISO form beside them. `set <id> recurs=…` stores what was typed.
- `grace`, `lead` use the same single-unit duration grammar.
- **Month arithmetic** clamps to the month's last day: `2026-01-31 + P1M = 2026-02-28`;
  `2028-02-29 + P1Y = 2029-02-28`. Adding is always from the anchor, never chained from a
  clamped result (`01-31 + P2M = 03-31`, not `02-28 + P1M`).
- A malformed `recurs:` (unknown word, `P0M`, mixed units, `on:` that does not fit the unit,
  `since`/`until` not `YYYY-MM-DD`, `until` before `since`) is **`E780`**. This is a shape check
  and is reported by plain `validate`.

iCalendar RRULE is not the authoring grammar (D10 exports to it): `BYSETPOS`, `BYDAY=-1FR`,
`COUNT` and the rest are a lot of surface for an LLM to write correctly, and almost every engineering
and household interval is "every N units, optionally on a fixed calendar point".

### D3. Anchor: floating from the last completion, or a fixed schedule

- **Floating** (no `on:`): `next due = last done + every`. Never done: `since + 0` if `since:` is
  given (the first due date), otherwise **due at once** (reported "never done"). This is the
  default, and matches proof-test intervals, calibration and servicing.
- **Fixed** (`on:` given): the due dates form a grid — every `every` on the `on:` point, starting
  at `since:` (or the first grid point on or after the element's earliest completion, or `as-of`).
  `next due` is the first grid point after the grid point the last completion covers; a completion
  covers the nearest grid point at or after `done − lead`, so a task done a little early counts for
  the upcoming occurrence and does not skip it. Matches the tax return, the 1st-of-month alarm test,
  an annual review on a fixed date.
- The anchor is never the element's creation date: it would need git (validate does not read git
  for this) and it changes with `move`.

**Last pass, not last attempt.** For a `TestCase`, a failing run does not reset the clock: the
interval runs from the latest *pass* (IEC 61508's successful proof test), and a test whose latest
run failed after its last pass is shown as `failing` in `due` (and is already `W010`/`W615`
territory). For a `PlanningItem` or user type, only `outcome: done` completions count.

### D4. What counts as done, per type

- **TestCase** — the date of its latest result with verdict `pass` (`waived`, `flaky`,
  `inconclusive` never count; `flaky` is a pass that needed a retry and is shown as such). The date
  is the calendar date of `provenance.finishedAt`, else `startedAt`, **in the timestamp's own UTC
  offset** (no time-zone database), else the date the tool stamped at ingest (D4a). A scenario-level
  record counts for the TestCase only when every scenario has a pass on or after that date (the
  oldest of the per-scenario latest passes). With `runsOn:` listing rigs, the done date is the
  oldest of the per-rig latest passes (each rig must be re-tested, as `testcase_verdict_in_envs`
  already demands a pass on every rig).
- **D4a. Keeping the last pass.** Because the sidecar keeps only the latest record per key, a later
  fail would erase the pass the clock runs from. The sidecar therefore keeps, per key, a
  tool-written `lastPass: {date, source}` (`source`: `finishedAt`, `startedAt` or `ingested`),
  updated by every ingest that carries a pass and kept when a fail supersedes it; `--replace`
  drops it with the record. Ingest stamps `ingestedOn` (the local date of the ingesting machine)
  on every record: the only clock read, at write time, never at validate time.
- **PlanningItem** — a recurring item is **never set `done`** for an occurrence. It carries a
  `completions:` log:

  ```yaml
  completions:
    - date: 2026-11-02          # required, YYYY-MM-DD
      outcome: done             # done | skipped | failed (default done); only done resets the clock
      by: ana                   # optional username (checked like assignedTo)
      evidence:                 # optional, the evidence: entry shape (ref | path | commit, rationale?)
        - path: receipts/2026-11-bike-service.pdf
      note: "Chain and brake pads replaced"
  ```

  `status:` keeps its meaning for the recurrence as a whole: `todo` (not yet due or due),
  `in_progress` (this occurrence is being worked), `blocked`, and `done` = **the recurrence has
  ended** (no further occurrence falls due; equivalent to `until:` in the past). `E719`/`E737` apply
  to the item's final `done` as today. `set <PI> completion.add [date=…] [outcome=…] [note=…]
  [evidence.path=…]` appends an entry (date defaults to the local date; `--by` fills `by`), the way
  `amendment.add` does. A malformed entry (missing or bad date, unknown outcome, a `by` that is
  not a username) is `E781`; entries need not be in date order (the latest `done` date counts).
- **ReviewRecord** — one `ReviewRecord` is one review event, so recurrence is a **chain**: the
  first record carries `recurs:`, each later occurrence is a new `ReviewRecord` with
  `repeats: RR-X` naming the first. The done date is the latest `reviewDate` of a `closed` record
  in the chain (`waived` does not count). A `repeats:` that does not resolve to a `ReviewRecord`
  with `recurs:` is `E782`. This keeps each review auditable as its own record with its own items,
  as Polarion and CMMS tools do.
- **User type** with `recurs = true` — the `completions:` log above (a common field on that type).
  Alternatively the declaration names one declared `date` field as the done date
  (`doneField = "lastServiced"`): simpler for a household that only keeps the latest date, at the
  cost of no history in the file (git keeps it). A type may declare one or the other, not both
  (`W770`).

### D5. Expiry dates feed the same agenda

An expiry date is a day by which something must be renewed, after which it is invalid. Three
sources, no new generic field:

- **User types**: a declared `date` field with `expires = true` (and optional `lead = "P6M"`)
  — `Paperwork.expiresOn`, `Possession.warrantyUntil`. `expires` on a non-`date` field is `W770`.
- **TestEnvironment**: `calibrationDue` is an expiry date. `calibrationStatus` stays an authored
  field and keeps driving the result view (a rig's results are excluded only when someone sets
  `expired`), so verdicts never change with the clock. `validate --as-of D` adds **`W783`** when
  `calibrationDue` < D and `calibrationStatus` is still `valid` — the authored status is stale.
- **ResidualRisk**: `expires` joins the agenda (open question 6 decides whether `W943` moves under
  `--as-of`).

An element whose `status` is terminal for its type (`retired`, `archived`, `disposed`, `sold`,
`superseded`, …, i.e. any status other than the type's first or one named in `[due] active_statuses`;
for built-ins: TestCase `retired`, PlanningItem `done`, ReviewRecord `waived`, TestEnvironment
`retired`) is left off the agenda.

### D6. `syscribe due` and `validate --as-of`

```
syscribe -m <root> due [--as-of YYYY-MM-DD] [--within P30D|30d] [--type <T>]… [--config C]
                       [--overdue] [--json] [--format text|json|ics]
syscribe -m <root> validate --as-of YYYY-MM-DD [--deny W780] …
```

- `due` lists every recurring and expiring element with its last done date (and source), next due
  date, state and days left, sorted by due date. States: `overdue` (as-of > due + grace),
  `due` (due ≤ as-of ≤ due + grace), `soon` (within `lead`/`--within` of the due date), `ok`,
  `never` (never done, no `since:`), `failing` (TestCase: latest run failed after the last pass),
  `expired`/`expiring` (D5), `ended` (`until:` passed or recurrence `done`). Exit 0, or 2 with
  `--overdue` when something is overdue or expired (a gate without `validate`).
- `--as-of` defaults to the **local calendar date** of the machine for `due` (a person's question);
  `validate` has no default — without `--as-of` it computes no agenda finding at all. The date is a
  calendar date, not an instant: no time-zone arithmetic is done after the as-of date is fixed.
  `--as-of today` is accepted and means the local date.
- `validate --as-of D` adds:

  | Code | Condition |
  |---|---|
  | **`W780`** | a recurring element is overdue at D (past due + grace), or never done and due |
  | **`W781`** | an expiry date (D5) has passed at D |
  | **`I780`** | a recurring element falls due within its lead window at D |
  | **`I781`** | an expiry date falls within its lead window at D |
  | **`W782`** | a recurring element's done date cannot be determined (a passing TestCase result with no date at all, a `doneField` that is unset) |
  | **`W783`** | `calibrationDue` passed at D while `calibrationStatus: valid` |

  All are draft-suppressed (an element in `draft` status, or the type's draft status) and
  `--deny`-gateable. They appear only with `--as-of`; plain `validate` output is a function of the
  repository content alone. `E780`–`E782` (shape) are plain-validate errors.
- **`--config C`** projects first: an element whose `appliesWhen:` the configuration deselects is
  not on that variant's agenda.

### D7. Interactions

- **Suspect links**: `recurs:` is normative (changing a proof-test interval is a safety change and
  makes links to the TestCase suspect). `completions:` is excluded from the suspect projection and
  from the baseline seal, like `amendments:` — logging an occurrence is not a change to what the
  element says.
- **Baselines**: a seal freezes content, and content does not change with the clock, so a frozen
  scope never drifts because a date passed. `baseline show <BL> --due` evaluates the agenda as of
  the baseline's creation date (recorded in the Baseline element), which answers "what was overdue
  when we released?" reproducibly.
- **`next`**: overdue and due recurring PlanningItems are offered before not-yet-due ones **within
  the same effective priority**; a recurring item not within its lead window is not offered at all
  (there is nothing to do yet). Priority stays the owner's statement; the clock never raises it.
  `next --as-of D` makes the ordering reproducible.
- **Claim TTL**: unchanged. A claim lease is coordination liveness between agents, not a model
  obligation, and stays on the wall clock.
- **`done` (the readiness check)**: for a recurring PlanningItem it checks the *current occurrence*
  (questions, blockers, acceptance) and prints the `completion.add` command instead of
  `status=done`.
- **Value references**: `{{TC-X.recurs}}` renders the period; a `features:` value whose unit is a
  time unit may be referenced from `recurs: {every: "{{SIF-001.proofTestInterval}}"}` (open
  question 7).
- **MCP**: read-only `due` tool (`{asOf?, within?, types?, config?}` → the `due --json` shape);
  `validate` gains `asOf`. `completion.add` goes through the guarded-write `set` path.
- **Web UI and `export-html`**: an Agenda page (`/due`, as-of picker defaulting to today) and a
  "Next due / last done" line on the detail panel of a recurring element; `export-html` renders the
  agenda as of the export's `--as-of` (no default: a static export must not silently depend on the
  day it was built).
- **iCalendar export**: `due --format ics` writes a `VTODO` per element (`DUE` = next due date,
  `RRULE` from `every`/`on` when representable: `FREQ=MONTHLY;INTERVAL=6`), so a person can
  subscribe to the household or lab agenda from a calendar app.
- **Discoverability**: template comments, `help <Type>` (the `recurs:` and `completions:` fields),
  `help due`, `help --search recur|overdue|expiry`, `help tasks` ("schedule a recurring check",
  "log an occurrence"), `explain W780…`, the agent-instructions section ("use `due`, never compute
  dates yourself"), `docs/model-guide/recurrence.md`, and both validation catalogues.

### D8. User-type declaration keys

`[types.<Name>]` gains:

| Key | Type | Default | Meaning |
|---|---|---|---|
| `recurs` | bool | `false` | The type admits `recurs:` and `completions:` |
| `doneField` | declared `date` field name | absent | The done date is this field instead of `completions:` |

`[types.<Name>.fields.<f>]` gains `expires` (bool, `date` fields only) and `lead` (duration).
`[due]` in `.syscribe.toml`: `within` (default `P30D`), `active_statuses` (per type, overriding
the default "not terminal" rule of D5).

### D9. Worked example (to be added to `examples/life/`, described here, not yet edited)

`.syscribe.toml` additions: `recurs = true` on `Possession` and `Habit`; `expires = true,
lead = "P6M"` on `Paperwork.expiresOn`; `expires = true` on `Possession.warrantyUntil`.

`Possessions/POS-001.md` (the cargo bike, serviced yearly from the last service):

```markdown
---
type: Possession
id: POS-001
name: Cargo bike
status: owned
recurs:
  every: P1Y
  grace: P30D
completions:
  - date: 2025-04-20
    note: "First service, free under warranty"
  - date: 2026-04-11
    by: ana
    evidence:
      - path: receipts/2026-04-bike-service.pdf
custom_fields:
  purchased: 2025-04-12
  price: 3200
  warrantyUntil: 2027-04-12
links:
  ownedBy: People::Ana
---

Service every spring at the shop on Main Street.
```

`Goals/PI-LIFE-004.md` (a fixed-schedule household chore):

```markdown
---
type: PlanningItem
id: PI-LIFE-004
name: Test the smoke alarms
status: todo
achieves: [REQ-LIFE-002]
recurs:
  every: P1M
  on: "01"
  lead: P3D
completions:
  - date: 2026-12-01
---

Press the test button on each alarm; replace the battery if the chirp is weak.
```

`Paperwork/DOC-002.md` keeps `expiresOn: 2027-03-14` and, with `expires = true, lead = "P6M"`,
appears in `due` from 2026-09-14 as `expiring` (I781 under `--as-of`) — six months is the
lead time a passport renewal needs. A weekly-review `Habit` (`recurs: weekly`, `doneField:
lastReviewed`) shows the scalar form. `syscribe -m examples/life/model due --as-of 2026-12-23`
then lists: the smoke-alarm test due 2027-01-01 (`soon`), the passport expiring (`expiring`), the
bike service due 2027-04-11 (`ok`), the warranty expiring 2027-04-12.

An engineering example (`examples/` or the UAV model): a `TestCase` for a safety function's proof
test with `recurs: {every: P1Y, grace: P1M}` and `runsOn: [TE-HIL-001]`, whose done date comes
from ingested result records' `finishedAt`.

## Consequences

- Plain `validate` output does not change: `recurs:`/`completions:` shape errors are the only new
  plain findings, and they need the new fields. Agenda codes appear only with `--as-of`.
- New codes `E780`–`E782`, `W780`–`W783`, `I780`, `I781`; both catalogues gain the rows.
- The results sidecar gains `lastPass` and `ingestedOn` per record (additive JSON; an older binary
  ignores them — check the sidecar's `deny_unknown_fields` posture and bump its schema version if
  needed).
- A recurring PlanningItem changes the meaning of `status: done` for that item (the recurrence
  ended); `done`, `next` and `steps` need a recurring branch.
- `completions:` grows with each occurrence. For a daily habit that is ~365 entries a year in one
  file; `doneField` is the escape for high-frequency, low-assurance recurrence, and the log for
  anything that needs an audit trail.
- The model's existing clock reads (`W943`, claim TTL) are inconsistent with the owner's
  clock-free rule for agenda checks; open question 6.

## Alternatives considered

- **A clock in plain `validate`** — rejected by the owner (validate output must be reproducible
  from content; a green CI run must not turn red overnight without a commit).
- **Spawning a new element per occurrence** (Jira apps, Polarion test-run templates): an
  occurrence is a new `PI-*`/`TC`-run created by `due --spawn`. Rejected as the default: it
  multiplies ids, needs a template mechanism, and a person must remember to spawn. Kept for
  ReviewRecord (D4, the chain), where each occurrence genuinely has its own items. Open question 3.
- **Reopening the same item** (set `done` → `todo` when due, done date from git history of the
  status): no file-level record of occurrences, needs git at validate time, and a `done` status
  that flips back is confusing to agents and to `E719`. Rejected.
- **iCalendar RRULE as the authoring grammar**: precise and standard, but large, hard to write
  without errors, and cannot express "after completion". Used as the export (D7).
- **Words only** (`every 6 months`): friendlier, but no standard and ambiguous at the edges
  (`fortnightly`, `bi-monthly`). **ISO only**: unambiguous, but `P6M` is less readable for a
  household. Both, with ISO canonical, is the choice (open question 1).
- **A generic `validUntil:` common field** for expiry: one name everywhere, but it duplicates
  `calibrationDue`, `expires`, `expiresOn` that already exist with their domain names, and a user
  type already has typed date fields. Open question 5.
- **Computing `calibrationStatus` from `calibrationDue`**: would make which results count depend on
  the clock. Rejected; `W783` reports the stale status instead.

## Open questions

1. **Period grammar.**
   - (a) ISO 8601 single-unit durations canonical, the listed words accepted as input. **Recommended.**
   - (b) ISO 8601 only (`P6M`).
   - (c) Words only (`every 6 months`).
   - (d) An RRULE string.
2. **Anchor for a TestCase.**
   - (a) Latest **pass**; a later failure shows `failing` but does not reset the clock; the sidecar
     keeps `lastPass` per key. **Recommended** (IEC 61508 successful proof test).
   - (b) Latest attempt of any verdict (no sidecar change, but a failed proof test would count as
     done).
   - (c) Latest pass, without keeping history: a fail after a pass makes the test "never done".
3. **Recurring PlanningItem shape.**
   - (a) One item with a `completions:` log; `status: done` means the recurrence ended.
     **Recommended.**
   - (b) A template item plus one child `PlanningItem` per occurrence, created by `due --spawn`
     (`parent:` the template); done = latest done child.
   - (c) Reopen the item (`done` → `todo`) with the date from git.
4. **Which types take `recurs:`.**
   - (a) TestCase, PlanningItem, ReviewRecord (chain via `repeats:`), user types with
     `recurs = true`. **Recommended.**
   - (b) (a) plus `TestPlan` (done = the plan's latest passing roll-up), for periodic regression
     campaigns.
   - (c) (a) plus a "review every" on any reviewed element (`reviewEvery: P1Y` on a Requirement or
     ADR, done = latest closed ReviewRecord that `reviews:` it), instead of the ReviewRecord chain.
5. **Expiry dates.**
   - (a) `expires = true` on a declared user-type `date` field, plus the existing built-in dates
     (`calibrationDue`, `ResidualRisk.expires`); no new common field. **Recommended.**
   - (b) A generic `validUntil:` common field on every element.
   - (c) Both.
6. **The existing clock reads in plain `validate`.**
   - (a) Move `W943` (ResidualRisk `expires`) under `--as-of` for consistency (plain validate stops
     reporting it; `due` lists it), and keep the claim TTL on the wall clock as coordination, not
     an obligation. **Recommended.**
   - (b) Leave `W943` as it is.
   - (c) Move both, giving `next`/`W311` an `--as-of` too.
7. **Single-sourcing an interval from a design value.**
   - (a) Not in the first release; `recurs:` is a literal. **Recommended**, revisit once proof-test
     intervals appear in models.
   - (b) `every:` may be a value reference `{{Elem.attr}}` to a time-valued attribute (the SIF's
     proof-test interval), converted to whole days/months.
8. **Where the result date comes from when a record has no timestamp.**
   - (a) The `ingestedOn` date stamped by the tool at ingest, marked `ingested` in `due`.
     **Recommended.**
   - (b) Undated passes do not count (`W782`).
9. **Should overdue raise `next` ordering above priority?**
   - (a) Tie-break within the same effective priority only. **Recommended.**
   - (b) An overdue item counts as `urgent`.
   - (c) No effect on `next`.
