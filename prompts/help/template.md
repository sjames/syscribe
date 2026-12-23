# template — print a frontmatter skeleton for a type

## SYNOPSIS
    syscribe -m <root> template <type> [--prefix <id-prefix>] [--stereotype <MetadataDef>]

## DESCRIPTION
Prints a ready-to-fill YAML frontmatter skeleton for the given element type, with
the required and common fields. Combine with `next-id` and `check-ref` before
writing a new element.

Every element type has a skeleton (the type name is case-insensitive) except
`FMEAEntry`, whose rows are authored inside `template FMEASheet`. Skeletons use the
current schema — e.g. `StateDef` transitions use `source`/`target`/`accept`/`guard`/
`effect` and mark an `isInitial` state; `Baseline` shows the fields `baseline create`
writes (prefer that command, which computes the seal). An unknown type exits 1 and
lists every known type.

`template Requirement` prints an `id:` using the first prefix configured under
`[ids.prefixes] Requirement` (else `REQ`); `--prefix P` picks `REQ` or any configured
prefix and rejects others. `--prefix` is valid for `Requirement` only.

A type the model declares in `[types.<Name>]` of `.syscribe.toml` (ADR-SYS-USERTYPE-001)
has a skeleton too, built from its declaration: the id placeholder with its prefix, the
initial status, every required field uncommented and the optional ones commented with
their type, the required links, and the package new elements go under (`home`).

`--stereotype <MetadataDef>` adds a `metadata:` application of one of the model's
stereotypes to the skeleton, listing every tagged value (inherited ones included) with its
type and multiplicity; a value with a lower bound of 1 and no default is uncommented. The
stereotype is found by qualified name or by its unique last name, and it is refused when
its `annotates:` does not admit the type. `syscribe help <MetadataDef>` describes one.

`template` needs no model: with no model directory it still prints the skeleton (only the
configured `[ids.prefixes]` are unavailable). A mistyped type suggests the nearest known one.

## EXAMPLES
    syscribe -m model/ template Requirement
    syscribe -m model/ template TestCase
    syscribe -m model/ template TestPlan
    syscribe -m model/ template StateDef
    syscribe -m model/ template Baseline
    syscribe -m model/ template ConfirmationMeasure
    syscribe -m model/ template PartDef --stereotype DALAnnotation
    syscribe -m examples/life/model template Habit

## SEE ALSO
    next-id, check-ref, spec types, spec fields
