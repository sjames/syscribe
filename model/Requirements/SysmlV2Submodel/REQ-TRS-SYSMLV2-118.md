---
type: Requirement
id: REQ-TRS-SYSMLV2-118
name: "A feature condition in SysML text gates every kind of element and a connection, is exported, and is reported where it gates nothing"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-000]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - ingestion
  - export
  - variability
---

In a `sysmlSubmodel: true` package, a `@SyscribeFeature { featureId = '<expr>'; }` annotation shall have the
effect `appliesWhen: <expr>` has in the native format, wherever the native format accepts that field:

1. {#elements} In the body of a definition or usage that becomes an element — a part, item, port, attribute,
   action, state, interface, connection, requirement, constraint, calculation, case or view definition or usage —
   and in the body of a `package`, the annotation shall become that element's `appliesWhen:`. This extends
   REQ-TRS-SYSMLV2-005, which covers `part def`, `part` and requirements.
2. {#connections} In the body of a `connect a to b { … }` statement or of a named `connection n connect a to b
   { … }` usage, the annotation shall become `appliesWhen:` on the `connections:` entry of the owning part, so
   the connection is part of the products in which the condition holds and of no other.
3. {#export} `export-sysml` shall write an element's `appliesWhen:` and a `connections:` entry's `appliesWhen:`
   back as that annotation in the body of the element or of the connection, when the value is one expression,
   so the exported text read as a submodel carries the same conditions. A value of another shape shall be
   reported as dropped.
4. {#silent} A `@SyscribeFeature` annotation that becomes no `appliesWhen:` — in the body of an element kind
   that holds none, such as an `enum def`, or of a sub-state that is an entry of its state machine — shall be
   counted in the file's `W543` as `@SyscribeFeature with no effect`. An annotation inside a comment is not
   counted.

## Rationale

GH #644. The annotation was read on `part def`, `part` and requirements only. On a `state def` it was ignored
with no finding, so the machine stayed active in a product without the feature, and a `connect` to a gated part
could not be gated, which left `E127` in that product. `export-sysml` dropped a connection's condition and lost
an element's without saying so. Conditions on the transitions and sub-states of a state machine are a separate
matter (GH #649).
