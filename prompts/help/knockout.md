# knockout — find the design values that no check notices

## SYNOPSIS
    syscribe knockout [<Elem>.<attr> | <Feature>.<param>]... [--under <package>] [--config <C> | --all-configs] [--detectors constraints,budgets,params,scenarios] [--findings] [--rings near|far|all] [--slack] [--min-score <pct>] [--record] [--json]

## DESCRIPTION
A knockout screen (GH #585, `ADR-SYS-KNOCKOUT-001`) changes one value at a time, in memory,
and records which in-process checks change their outcome. A value whose change nothing
notices is a value nothing in the model checks. The model files are never written; `mutate`
does the same for the scenarios of a state machine, this does it for the specification.

**Subjects.** Every scalar that can be written as `{{X.y}}`: a design value (a `features:`
entry's `value:`/`default:`, an `Attribute` child, a tagged value `Stereotype.key`, a budget
field such as `ram` or `period`) and every feature parameter `<Feature>.<param>` (its binding
under `--config`, else its fixed value, else its default; a `derivedFrom:` or driven (`drives:`,
`bindTo:`) parameter is recomputed from its source and is not a subject). Numbers, `true`/`false` and enumeration
literals are screened; anything else is `not-screened` with the reason. With no argument the
whole lens is screened (non-draft holders; `--under` restricts them to a package). The score
counts only values cited as `{{X.y}}` and feature parameters; the others are reported.

**Probes**, a fixed ladder computed in decimal on the written text (no seed, same answer
every run): *near* ×1.1 and ×0.9 (rounded to one more decimal than written, to an integer for
an integer value, ±1 when that gives the value back; ±1 unit of the last digit for 0);
*far* ×2 and ×0.5 and the bounds of a declared `range:`; *knockout* 0 and −v (not for an
affine temperature or a non-negative range). A boolean is negated; an enumeration takes every
other literal (near ring). Probes stay inside a declared range and keep the unit.
`--rings near|far` stops at that ring.

**Detectors** (each evaluated before any probe, then per probe): *constraint* — every
`constraints check` result moving between pass and fail/error; *budget* — each roll-up row's
over-limit state and each `budgetChecks:` outcome; *parameterConstraint* — each
`parameterConstraints:` entry of the Configuration; *scenario* — the executable scenarios of
active TestCases whose subject (machine, action, composite) reads the value, one fresh run per
probe (a scenario failing before any probe is excluded and listed). A subject reads a value when a
probe changes its lowered form or its TestCases' substituted steps: a feature-parameter
placeholder in the machine or in a scenario step (needs `--config`), or a design value
`{{Elem.attr}}` in a guard, timer, effect or scenario step (also on the base model; a machine that
writes the number does not read it). A step that reads the same value as the machine changes with
it and cannot kill the value: an independent expected value is still needed; *finding* (`--findings`) —
the validation findings, except the codes that react to any edit (listed in the report).
`--detectors` selects among the first four.

**Grades**, best first: `killed` (a near probe was noticed), `loose` (only far or knockout
probes), `exported` (nothing noticed, but the value is a build variable of the Configuration),
`mentioned-only` (nothing noticed or exported, a Requirement or TestCase cites it),
`unnoticed`, `not-screened`. Each row lists the detectors with the first probe that flipped each
above (↑) and below (↓) the value, the bracket `[last survived, first killed]` on each side
(`--slack` bisects it to the written precision, at most 20 runs a side), the mentions, the
build variables and the **unwired copies**: numeric literals equal to the value in a machine's
expressions, a scenario step or a constraint expression the holder links to — the machine
states the number instead of reading the value. Survivors (`unnoticed`, `mentioned-only`)
come first.

**Score** = (killed + loose) / (counted − not-screened). With `[references] knockout_ring =
"near"` in `.syscribe.toml`, `loose` does not count.

**Product lines.** `--config C` screens the projection of C (a holder gated out is
`not-screened: inactive`; a parameter probe replaces C's binding). Without it the base model
is screened, feature parameters at their defaults with the constraint and budget detectors
only. A design value is addressed by the position of its `features:` entry, so the
probe, the projected view and `--findings`' edited file all change the same entry.

**Values that differ between products** (GH #601). On the base model each entry of an
*alternative group* (same-name `features:` entries gated by `appliesWhen:`) is its own subject,
keyed `Elem.attr[when <condition>]` (`[ungated]` for an ungated member); it is screened in its
holder reduced to that alternative, so a constraint, a machine or a step that reads
`{{Elem.attr}}` reads that alternative's value (a scenario that reads it fails on the
unreduced base model, where the reference is variant-dependent, and is listed with the reason).
Name one alternative by its key: `knockout 'Inverter.maxV[when Features::Grid::US]'`. Under
`--config` the projected entry is the subject, keyed `Elem.attr`. A value bound to a feature
parameter (`value: "{{Features::F.p}}"`) is not a subject of its own: it is `not-screened` with
`bound to <Feature>.<param>`, and that parameter is probed instead; under `--config` the checks
read the substituted value. `refs Elem.attr` shows one knockout grade per alternative. `--all-configs` screens every Configuration (staged ones with open features are skipped)
and prints a subject × Configuration matrix; the overall grade is the worst.

**Record.** `--record` keeps each graded subject in `<model>/.syscribe/knockout.json` with a
hash over the holder, every element whose check noticed it and the machines and TestCases that
read it; an edit to any of them makes the entry stale. The newest 100 per subject are kept; a
file that cannot be read is never overwritten (exit 1). `refs <Elem>.<attr>` shows the recorded
grade; `validate` uses fresh records for `W333`.

**W333** (opt-in, `[references] knockout = true`): `validate` warns for a value cited by a
non-draft Requirement or TestCase, or a parameter bound by a non-draft Configuration, that is
`unnoticed` or `mentioned-only` under the constraint, budget and parameter-constraint checks and
any fresh record. In CI: `knockout --all-configs --record`, then `validate --deny W333`.

## OPTIONS
    --under <package>    whole-lens screen: only holders under this package
    --config <C>         screen the projection of Configuration C
    --all-configs        screen every Configuration; subject × Configuration matrix, worst grade overall
    --detectors <list>   constraints,budgets,params,scenarios (default: all four)
    --findings           also judge by the validation findings (slower)
    --rings <r>          near | far | all (default all)
    --slack              bisect each bracket to the value at which a check first flips
    --min-score <pct>    gate: exit 2 when the score is below it
    --record             keep the grades in .syscribe/knockout.json
    --json               {lens, subjects:[{subject, kind, holder, file, value, unit, grade, reason?, counted, probes:[{ring, value, noticedBy}], detectors, indicators, bracket}], baselineFailing, score, ...}

## EXIT STATUS
0 done · 1 usage error, unknown or ambiguous subject, or an unreadable `knockout.json` with
`--record` · 2 below `--min-score`.

## EXAMPLES
    syscribe -m examples/knockout/model knockout --config CONF-KO-US
    syscribe -m examples/knockout/model knockout Battery.capacityWh --slack
    syscribe -m examples/knockout/model knockout --all-configs --min-score 50
    syscribe -m model/ knockout --under Architecture --detectors constraints,budgets --json

## SEE ALSO
    refs, mutate, constraints, budgets, requirement-coverage, trace, explain W333
