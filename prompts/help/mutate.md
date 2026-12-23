# mutate — judge the quality of a machine's scenarios by seeding faults

## SYNOPSIS
    syscribe mutate <StateDef|TestCase|composite> [--part <name>] [--min-score <percent>] [--record] [--config <C>] [--strict] [--json]

## DESCRIPTION
Seeds one fault at a time into the machine's IR (the model files are never touched) and
re-runs the machine's Gherkin scenarios (see `syscribe help simulate`). A scenario set that
cannot tell a mutant from the original is not testing that part of the machine: it may only
restate the model it was derived from, which is how an LLM writes weak tests.

Mutation operators: negate a guard or `when`; replace a relational operator (`<`↔`<=`,
`>`↔`>=`, `==`↔`!=`); move a numeric literal in a condition by one unit of its last digit;
retarget a transition to another state of the target's region; remove a transition; remove
an action (assign or effect, transition or state entry/exit); assign a variable to itself
instead of its expression; scale an `after` delay by 0.5 and 2; swap two transitions of one
source with the same trigger; lose a `SendAction` inside an `ActionDef` that a transition or
state runs (`remove-send`, attributed to whatever runs the activity: in a composite these sends
are the messages between machines).

A `remove-action` mutant of a behaviour reference (an `effect:`, `entryAction:`, `exitAction:`
or `doAction:` naming an `ActionDef`) changes no state or variable when the `ActionDef` has no
executable body, so only an action step can kill it: `Then action <A> ran` (see `syscribe help
simulate`, GH #635). To catch an action that must run again after a timeout or a retry, count
it: `Then action <A> ran 2 times since the start`. In a composite scenario name the part whose
machine runs it: `Then <part> ran action <A>`.

A mutant is **killed** when any scenario then fails or errors, **survived** when none does,
and **not exercised** when its traces are identical to the original's and no scenario ever
reaches the mutated element (reported separately and never counted: a property-style suite
that touches little of a machine therefore does not drown its real survivors). Score = killed
/ (killed + survived), i.e. over the exercised mutants.

Two kinds of equivalent mutant, which no scenario could kill, are kept out of the survivors and
the score. Each rule claims equivalence only when it is certain; anything it does not recognise
stays an ordinary mutant.

- **Disjoint guards.** Two transitions are not swapped when their guards cannot both hold: a
  conjunct of one and a conjunct of the other bound the same expression to intervals that do
  not meet (`x <= 850` / `x > 850`), or compare the same two operands with complementary
  operators (`<`/`>=`, `<=`/`>`, `==`/`!=`), also mirrored (`850 < x`, `p > s.p` / `s.p >= p`).
  An `or` is not analysed. The swap is listed as `skipped: guards disjoint` (JSON `skipped`).
- **Equivalent-suspect literal shifts.** For `v OP c` in a guard or `when`, with `v` a machine
  variable, the values `v` can take are worked out as a grid `offset + k·step` from its initial
  value and every `assign` in the machine (integer literals, variables, `+ - *`, unary minus,
  `if`, `min`, `max`, `abs`). A shift of `c` is *equivalent-suspect* (JSON fate
  `equivalentSuspect`, count `equivalentSuspect`) when no grid value lies where the two
  comparisons differ: `(lo, hi]` for `<=` and `>`, `[lo, hi)` for `<` and `>=`, the two bounds
  for `==` and `!=`. With `v` in steps of 50 and `c = 850`: `v <= 851`, `v > 851` and `v < 849`
  are equivalent; `v <= 849`, `v > 849` and `v < 851` are not, because 850 is a value `v` takes.
  The reason is printed with the mutant. The variable's values are unknown, and no shift on it
  is equivalent, when any write is something else: a division or another function, a
  non-integer or temperature literal, an event field, a model attribute, a value an executable
  behaviour writes back, or a value a scenario sets from outside (`Given v is …`). The mutant
  must also have survived with traces identical to the original's; a killed one stays killed.
  This classification applies to a single machine, not to the parts of a composite. The text report gives the count of
not-exercised mutants and the transitions no scenario takes; `--json` lists every mutant with
its fate. `--strict` runs every scenario in strict mode, so removing a deliberate ignore
transition makes an unhandled event an error and the mutant is killed. Survivors are listed with the mutation, its source location and the scenario that
came closest to killing it. The scenarios must all pass on the unmutated machine.

For an executable `ActionDef` the operators act on the action graph: negate a guard or
condition, change a relational operator or literal, remove or retarget a succession, swap the
targets of two decision branches, remove an assignment or assign a variable to itself, make a
node complete without effect.

For a composite `Part`/`PartDef` (or a TestCase whose subject is one), the machine of each part is
mutated in turn and every mutant is judged by running all the composite scenarios with that one part
replaced; plant parts get fresh plants for every run. The report has one block per part
(`<composite>.<part> (<machine>)`) and an aggregate score; `--part <name>` restricts the analysis to one
part and `--min-score` is checked for every part, naming the one below it.

`--record` keeps each machine's score, with the hash of the machine it was computed on, in
`<model>/.syscribe/mutation.json` (a record replaces the earlier one of the same machine, subject and hash; the newest
100 per machine and subject are kept, so a product line with many Configurations keeps one per Configuration, and an
older one reads as stale). A `mutation.json` that cannot be read is never overwritten: `--record` exits 1 saying to
fix or remove it, and `requirement-coverage` and `exec-coverage` report it in their errors. They read the file; a score whose
machine has since changed is shown as stale. A part none of whose
mutants was judged is not recorded.

## OPTIONS
    --part <name>        composite only: mutate just this part
    --min-score <pct>    gate: exit 2 when the score (of any part, for a composite) is below it
    --config <C>         run on the model projected onto this Configuration: feature parameters written as {{Features::F.param}} in guards, assignments and durations take its values
    --record             keep the score(s) in .syscribe/mutation.json for requirement-coverage and exec-coverage
    --json               machine-readable report

## EXIT STATUS
0 done (and above `--min-score`) · 1 usage, no scenarios, or the scores could not be recorded (an unreadable
`mutation.json` is never overwritten) · 2 below `--min-score`, a
lowering diagnostic, or a scenario failing on the unmutated machine.
