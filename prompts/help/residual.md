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
through `bindTo:` by a bound source parameter. Items with no window are not listed.

Also shows the state of each applicable `parameterConstraints:` entry on the
partial binding: `satisfied` or `violated` whatever the open parameters become, or
`undetermined`. A staged Configuration is judged this way by `validate` too
(`E221`/`W025` once a constraint is violated regardless of the open parameters).

## OPTIONS
    --config <Configuration>   the Configuration, by CONF-* id or qualified name (required)
    --json                     {configuration, bindingStage, groups[{stage, binder, closed,
                               items[{kind, key, id, name, window{earliest,latest},
                               required, hasDefault}]}], constraints[{id, expression, state,
                               severity, open}]}

## EXAMPLES
    syscribe -m examples/staged-configuration/model/ residual --config CONF-UAV-BUILD-001
    syscribe -m examples/staged-configuration/model/ residual --config CONF-UAV-DEPLOY-001 --json

## SEE ALSO
    configure, binding-times, validate, mcp
