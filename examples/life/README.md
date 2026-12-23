# Life Example: a Household as a Model

A small, standalone model of a household, built almost entirely from **project-declared element
types** (`ADR-SYS-USERTYPE-001`, spec §12.10a, GH #637). Everything except the goals is declared
in `model/.syscribe.toml`:

| Type | Identity | Lifecycle | What it shows |
|---|---|---|---|
| `Person` | name-identified (`People::Ana`) | none | date and `pattern`-checked string fields |
| `Habit` | `HAB-*` | active · paused · retired | an enum (required), a number in `min` (`"0.5 h"` converts), a defaulted integer, `links: keptBy`, `satisfies:` a goal |
| `Possession` | `POS-*` | owned · lent · sold · disposed | a price in `EUR`, dates, a boolean with a default, `links: ownedBy` |
| `Paperwork` | `DOC-*` | valid · expired · archived | an enum kind, expiry dates, `links: ownedBy` |
| `JournalEntry` | `JRN-*` | none | a required date, an enum mood, a list of names |

Two link types connect them: `keptBy` (Habit → Person, exactly one) and `ownedBy` (Possession or
Paperwork → Person, inverse `owns`). The household's goals in `Goals/` are native `Requirement`s,
and the work towards them native `PlanningItem`s.

`Possession` and `Paperwork` stand in for the ADR's `Asset` and `Document`, which are built-in type
names (ISO 21434 `Asset`, `Document`) and so cannot be declared.

## Running it

```bash
cargo build --workspace   # once

./target/debug/syscribe -m examples/life/model validate          # 0 errors
./target/debug/syscribe -m examples/life/model types             # the declared vocabulary
./target/debug/syscribe -m examples/life/model help Habit
./target/debug/syscribe -m examples/life/model template Possession
./target/debug/syscribe -m examples/life/model next-id HAB-RUN

./target/debug/syscribe -m examples/life/model show HAB-002      # target 0.5 h shown as 30 min
./target/debug/syscribe -m examples/life/model list Habit --where 'custom.target>=40'
./target/debug/syscribe -m examples/life/model list Paperwork --where 'custom.expiresOn<2027-01-01'
./target/debug/syscribe -m examples/life/model follow People::Ana owns

./target/debug/syscribe -m examples/life/model set HAB-001 custom.cadence=hourly --dry-run   # refused: E770
./target/debug/syscribe -m examples/life/model export-sysml      # #Habit occurrence 'HAB-001' { … }
./target/debug/syscribe -m examples/life/model --agent-instructions | tail -40
```

The validation warnings left are the goals' own: they are draft requirements with no breakdown
(`W005`).

## Recurring checks and expiry dates

The cargo bike (`POS-001`) is serviced every year from its last service (`recurs: {every: P1Y,
grace: P30D}` and a `completions:` log), the smoke alarms are tested on the 1st of each month
(`PI-LIFE-004`, `recurs: {every: P1M, on: "01", lead: P3D}`), the weekly plan with the kids
(`HAB-004`, `recurs: weekly`) takes its done date from the `lastReviewed` field the `Habit` type
names as `doneField`, and paperwork and warranties expire (`expires = true` on `expiresOn` and
`warrantyUntil`; the passport has a six-month lead). See `docs/model-guide/recurrence.md`.

```bash
./target/debug/syscribe -m examples/life/model due --as-of 2026-12-23
#   soon      2026-12-27  HAB-004 Weekly plan with the kids
#   expiring  2026-12-31  DOC-001 Home contents insurance
#   soon      2027-01-01  PI-LIFE-004 Test the smoke alarms
#   expiring  2027-03-14  DOC-002 Ana's passport
#   ok        2027-04-11  POS-001 Cargo bike (P1Y service)
#   expiring  2027-04-12  DOC-003 Cargo bike warranty
#   ok        2027-04-12  POS-001 Cargo bike (warrantyUntil expires)
#   7 item(s): 0 overdue, 0 due, 2 soon, 0 never done, 0 failing, 0 expired, 3 expiring.
./target/debug/syscribe -m examples/life/model set PI-LIFE-004 completion.add note="All chirp" --by ana --dry-run
./target/debug/syscribe -m examples/life/model due --format ics > household.ics   # subscribe from a calendar app
./target/debug/syscribe -m examples/life/model validate --as-of 2026-12-23     # adds I780/I781
./target/debug/syscribe -m examples/life/model due --as-of 2027-06-01 --overdue   # exit 2: overdue
```

Plain `validate` reads no clock for these checks: the same model gives the same findings on any day.
