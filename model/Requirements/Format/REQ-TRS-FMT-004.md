---
type: Requirement
id: REQ-TRS-FMT-004
name: "A same-named features: entry redefines the inherited feature implicitly"
status: draft
reqDomain: software
reqClass: system
tags:
  - format
  - schema
---

A `features:` entry with no `redefines:` whose `name` equals the name of a feature the owning
element inherits shall redefine that feature, as SysML v2's `:>>` does. A feature is inherited
through the owner's `supertype:`, `typedBy:` or `subsets:`, transitively, whether the base declares
it as a `features:` entry or as an owned usage element.

1. An entry that redefines a feature (by name, or with an explicit `redefines:`) and states no
   type (no `typedBy:`, and no `type:` other than a usage kind) shall have the type of the
   redefined feature. That type takes precedence over the type inferred from the entry's value
   (REQ-TRS-FMT-001).
2. An explicit `redefines:` naming a feature of the same name stays valid; `redefines:` is needed
   only when the name changes.
3. A type stated on a redefining entry that is neither the redefined feature's type nor a
   specialization of it shall be warning `W069`. It is not reported when the relation between the
   two types cannot be determined (an unresolved type, or two library types the tool cannot
   compare).
4. `W068` shall check an implicit redefinition as it checks an explicit one.
5. `show` shall mark an inherited type as inherited and name the redefined feature, and
   `export-sysml` shall write an implicit redefinition as `:>> name`.

An entry whose name the owner does not inherit is a new feature, not a redefinition.

## Rationale

`ADR-SYS-FMT-001` point 2 (GH #560), accepted by the owner in `PI-FMT-001#Q1` with a conflicting
type as a warning, so that no existing model starts failing. Authors bound an inherited value in
three different ways that all validated and disagreed about typing and redefinition; `name` plus
`value` is now the single way.
