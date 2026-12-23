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
./target/debug/syscribe -m examples/life/model list Habit --where custom.target>=40
./target/debug/syscribe -m examples/life/model list Paperwork --where custom.expiresOn<2027-01-01
./target/debug/syscribe -m examples/life/model follow People::Ana owns

./target/debug/syscribe -m examples/life/model set HAB-001 custom.cadence=hourly --dry-run   # refused: E770
./target/debug/syscribe -m examples/life/model export-sysml      # #Habit occurrence 'HAB-001' { … }
./target/debug/syscribe -m examples/life/model --agent-instructions | tail -40
```

The validation warnings left are the goals' own: they are draft requirements with no breakdown
(`W005`).
