# residual — the variability a Configuration leaves open

## SYNOPSIS
    syscribe -m <root> residual --config <Configuration> [--json]

## DESCRIPTION
Lists every feature and parameter that declares a binding window
(`bindingTime:`/`latestBindingTime:`, spec §9.7) and that the Configuration's
effective (inherited plus own) selection and bindings do not decide — the
*residual variability* a later stage still has to bind (ADR-SYS-BT-001).

Open items are grouped by the stage at which they can next be bound (the later of
the window's start and the Configuration's `bindingStage:`) and by that stage's
`binder`. An item no later stage can bind is listed apart as *closed*: its window
closed before the Configuration's stage or closes exactly at it, or what decides it
was decided before `runtime`. These are exactly the items the resolved variability
contract (`generate --print-request`, `params export`) calls closed. A feature takes
part only when it is a real choice (not abstract or mandatory); a parent the feature
tree selects through a selected child is listed only while it is still open. A
parameter takes part only when its feature is selected (a mandatory or implied one
included) or still undecided, and it is not fixed, derived, bound, or given its value
by a bound driver (`drives:`, or a deprecated `bindTo:`). Items with no window are not listed.

Also shows the state of each applicable `parameterConstraints:` entry on the
partial binding: `satisfied` or `violated` whatever the open parameters become, or
`undetermined`. A staged Configuration is judged this way by `validate` too
(`E221`/`W025` once a constraint is violated regardless of the open parameters).

For a staged Configuration it then lists the constraints its open choices can break,
which a flat values file cannot express and the running system has to enforce
(REQ-TRS-BT-041). A feature rule — parent, group cardinality, `requires:`, `excludes:` —
is listed when some values of the open features break it, with one such combination
found by the SAT solver; a rule the closed choices already guarantee, or one that reads
no open feature, is not. A mandatory member follows its parent (an abstract one too), so
the mandatory rule cannot break and is never listed. A `parameterConstraints:` entry is listed when
values inside the effective ranges of its open parameters (the declared `range:`
narrowed along the `derivedFrom:` chain) can break it: interval evaluation proves the
safe ones, and the first corner of the ranges that breaks it is the example (with the
open features that make its `appliesWhen:` hold). An entry neither proved safe nor
broken at a corner — an unbounded or non-numeric parameter, a sibling-derived value, an
expression the evaluator cannot read — is listed as `unknown`, never left out as safe.
The output is deterministic, example included. Each is also a runtime guard of the
generator contract (`syscribe help generate`, `guards[]`): `--json` gives its `guard` id,
the stages it must be checked at (`checkAt`) and the rule as a tree over the open items
(`expr`, `null` with a `reason` when it cannot be one). `validate` warns about such a
Configuration (W756, non-draft only) when `.syscribe.toml` sets
`[variability] residual_constraints = true`.

## OPTIONS
    --config <Configuration>   the Configuration, by CONF-* id or qualified name (required)
    --json                     {configuration, bindingStage, groups[{stage, binder, closed,
                               items[{kind, key, id, name, window{earliest,latest},
                               required, hasDefault}]}], constraints[{id, expression, state,
                               severity, open}], breakable[{kind, id, label, appliesWhen,
                               items, severity, status, example[{item, value}], guard,
                               checkAt, expr, reason?}]}

## EXAMPLES
    syscribe -m examples/staged-configuration/model/ residual --config CONF-UAV-BUILD-001
    syscribe -m examples/staged-configuration/model/ residual --config CONF-UAV-DEPLOY-001 --json

## SEE ALSO
    configure, binding-times, validate, mcp
