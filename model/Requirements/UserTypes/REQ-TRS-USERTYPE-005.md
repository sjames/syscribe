---
type: Requirement
id: REQ-TRS-USERTYPE-005
name: "A declared type shall hold only the link types and built-in relationship fields its declaration admits, with any other raising E771, and link and metadata declarations shall accept declared type names"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-USERTYPE-000]
breakdownAdr: ADR-SYS-USERTYPE-001
tags:
  - user-types
---

An element of a declared type **shall** accept the common fields of `ADR-SYS-USERTYPE-001` D2
and the built-in relationship fields named in the type's `traceLinks`, which **shall** be limited
to `satisfies`, `refines`, `allocatedTo` and `dependsOn` (any other entry: `W770`). Each admitted
field **shall** keep every built-in rule and reverse index it has on a built-in type.

- A `links:` key not in the type's `links` list (when the list is present) **shall** raise `E771`.
- A built-in relationship field not in `traceLinks` **shall** raise `E771`; any other built-in
  field outside the common set **shall** raise `W771`.
- `[linkTypes]` `sourceTypes`/`targetTypes`, `MetadataDef` `annotates:` and a reference-typed
  `MetadataDef` feature **shall** accept a declared type name without `W630`, `E318` or `E326`.

**Acceptance criteria:** a `Possession` with `links: { ownedBy: People::Ana }` and `[linkTypes.ownedBy]
targetTypes = ["Person"]` validates; `keptBy` on that `Possession` raises `E771`; a `Control` with
`traceLinks = ["satisfies"]` that satisfies an approved leaf requirement clears its `W300`;
`verifies:` on any declared type raises `E771`.
