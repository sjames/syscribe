# budgets — memory use against capacity per hardware part

## SYNOPSIS
    syscribe -m <root> budgets [--json]

## DESCRIPTION
For every hardware `PartDef`/`Part` that declares a capacity (`ramCapacity`, `flashCapacity`,
`nvmCapacity`), reports each resource: what is used, the capacity, the margin, the limit
(`capacity × margin / 100`), the utilisation and the largest contributors. The contributors are the
software components allocated to the part (`allocatedTo:`, `allocatedFrom:` or an `Allocation`) and
everything they contain, each counted once; RAM includes `stack`. Sizes are a number of bytes or text
with a unit (`B`, `kB`/`MB`/`GB`, `KiB`/`MiB`/`GiB`). The margin is the part's own `margin`, else
`[budgets] margin` in `.syscribe.toml`, else 100. The same computation backs `E690` (use above the
limit) and `E691` (a malformed size or margin) in `validate`. A hardware part that declares `cpuMargin` and/or `scheduling` is also checked for CPU
utilisation: its tasks (software parts with a `period` and a `wcet` duration) sum `wcet / period` against the
bound (1 for `edf`, Liu–Layland for `rate-monotonic`) × `cpuMargin` (`E692`); a `wcet` above a `deadline` is
`E693`. Always exits 0.

A margin `Requirement` names the rows that check it in `budgetChecks:`, a list of `{element, resource, maxUtilisation?}`
(`element` a hardware part, resolved like `satisfies:`; `resource` `ram`, `flash`, `nvm` or `cpu`). Without
`maxUtilisation` the limit is the row's own (the part's margin, or its CPU bound × `cpuMargin`); with it, the check is
utilisation ≤ `maxUtilisation` %. A check above its limit is `W694`; a bad entry, an unresolved element or one with no
capacity for the resource is `E694`; a row with nothing to count has no data and verifies nothing. When the requirement
has `verificationMethod: analysis` and every check passes, it is verified by the roll-up: `validate` raises no `W002`/
`W003` for it and `requirement-coverage` grades it `budget-pass` (or `budget-fail`), labelled as budget analysis. With
another `verificationMethod` the checks are reported but do not stand in for a TestCase. `trace` and `show` list them.

    ---
    type: Requirement
    id: REQ-SYS-072
    name: "Computing resource margin"
    status: approved
    verificationMethod: analysis
    budgetChecks:
      - {element: Hw::Mcu, resource: ram}
      - {element: Hw::Mcu, resource: cpu, maxUtilisation: 70}
    ---

## OPTIONS
    --json   {budgets: [{element, resource, usedBytes, capacityBytes, marginPercent, limitBytes, utilisation,
             contributors: [{element, bytes}]}], cpu: [{element, scheduling, marginPercent,
             utilisation, boundPercent, limitPercent, tasks: [{element, wcetSeconds, periodSeconds, utilisation}]}]}
             Each row also has checkedBy: [{requirement, limitPercent, outcome}] — the requirements whose
             budgetChecks name it (outcome pass, fail or no data).

## EXAMPLES
    syscribe -m model/ budgets
    syscribe -m model_gti/ budgets --json

## SEE ALSO
    validate, meta, requirement-coverage, trace
