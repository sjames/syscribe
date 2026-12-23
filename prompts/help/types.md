# types — element type inventory and the project's declared element types

## SYNOPSIS
    syscribe -m <root> types [--json]
    syscribe -m <root> types migrate [<Type>] [--drop <field>]... [--dry-run]

## DESCRIPTION
Lists every element type present in the model with a count of each. Use
`syscribe spec types` for the full type catalogue (including types not yet used).

A model whose `.syscribe.toml` declares element types in `[types.<Name>]` tables
(ADR-SYS-USERTYPE-001) also gets a "Declared element types" section: for each type its
identity (id prefix or name-identified), lifecycle, typed fields, admitted link types and
trace fields, and its element count; every ignored declaration is listed with its `W770`
reason. Run it before authoring an element of a project type, and never invent a type.

A declaration may make its elements recur (`recurs = true`, with an optional `doneField = "<date field>"` holding
the done date instead of a `completions:` log) and a `date` field an expiry date (`expires = true`, optional
`lead = "P6M"`); `syscribe help due` lists the agenda they feed (ADR-SYS-RECUR-001).

`--json` returns `{types, ignored, inventory}`: the same declared vocabulary the MCP
`element_types` tool returns, plus the per-type counts.

`types migrate` rewrites what a renamed declaration still names in the files: a former
type name (`renamedFrom`), former field and status names (`[types.<Name>.renamed]`), and
with `--drop <field>` removes an undeclared field. Limit it to one type with `<Type>`.
The edit goes through the guarded-write engine (re-validated before anything is
written); `--dry-run` lists the changes and writes nothing. `--by`, `--reason` and
`--commit` work as on every writing command.

## EXAMPLES
    syscribe -m model/ types
    syscribe -m examples/life/model types --json
    syscribe -m examples/life/model types migrate --dry-run
    syscribe -m examples/life/model types migrate Habit --drop mood

## SEE ALSO
    untyped, list, template, link-types, spec types
