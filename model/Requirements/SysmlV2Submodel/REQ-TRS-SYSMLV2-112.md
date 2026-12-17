---
type: Requirement
id: REQ-TRS-SYSMLV2-112
name: "Constraint, calc, requirement and action body members with a round-trip target are read into it; the rest are counted"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-000]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - ingestion
---

Ingestion of a `sysmlSubmodel` package shall read each of the following members into the Syscribe
construct named, such that `export-sysml` writes it back as text that ingestion reads to the same
elements and fields (GitHub #581):

1. **Constraint bodies.** An `attribute` or `part` usage, a keyword-less feature (`b : T;`) and a
   named nested `constraint` in the body of a `constraint def` or `constraint` usage are that
   element's child elements. `export-sysml` shall write a constraint's or calc's children before its
   expression, which must be the last member of the body.
2. **Asserted constraints.** A named `assert constraint n [: T] { … }` in a part, state, case,
   occurrence, connection definition, action or calc body is the owner's child `Constraint` with
   `isAsserted: true`, and `isNegated: true` for `assert not constraint`.
3. **Calc bodies.** An `attribute` or `part` usage, a keyword-less feature, a named nested `calc` or
   `constraint`, a nested `calc def` and a package in a `calc def`/`calc` body are its child elements.
4. **Requirement bodies.** An `attribute` usage or definition, a keyword-less feature, a named nested
   `requirement`, `requirement def`, `calc` or `constraint`, a `port`, `part`, `item`, `action` or
   `state` usage and a dependency in a requirement, concern or viewpoint body are its child elements.
5. **Action bodies.** An undirected `attribute` usage, a keyword-less feature, a named `calc`,
   `occurrence` or `state` usage, a nested `action def` and a dependency in an `action def`/`action`
   body are its child elements (a directed one stays a parameter, a step stays a step).
6. **Case bodies.** An `item def` or `part def` reached through the action-body member set of a case,
   analysis, verification or use case body is the case's child element; its action-flow statements
   are read into the case's action-flow fields since `REQ-TRS-SYSMLV2-113`.
7. **Port bodies.** A named `event occurrence e;` in a `port` usage body is the port's child
   `EventOccurrence`.
8. **Initial sub-state.** `first start then s;` in a state body, where `s` is a named sub-state of that
   body and the succession has no name, type, multiplicity or body, sets `isInitial: true` on `s`, as
   `entry; then s;` does.
9. **Package members.** A keyword-less package member with a name or a redefinition (`T1 = 10.0 [N*m];`,
   `kpl : DerivedUnit = km / L;`) is an `Attribute` of the package, as in a part body.

`export-sysml` shall not add an inferred type to an `Attribute` that redefines a feature (it has the
redefined feature's type, REQ-TRS-FMT-004), and shall not report a calc's `returnType:` as dropped when
a `return` parameter of that type is written.

Every other member of these bodies shall be counted in the file's `W543` under its own kind and not
dropped silently: in a requirement body a `require`/`assume` member with no `requires:`/`assume:` entry
form (`require constraint`; the others are entries since `REQ-TRS-SYSMLV2-113`), `frame`,
`concern`, a requirement actor (`requirement actor`), `variant`, a `ref` that is not an `isReference` attribute (`reference usage`, `REQ-TRS-SYSMLV2-113`), `allocate`,
`satisfy`, `succession`, `perform`, `connect` and an anonymous nested usage (`requirement body
member`); in a calc body an action-body statement (`calc action member`), an anonymous nested calc
(`calc body member`), a KerML member, a flow and an alias; in an action body a `bind`, `variant`,
such a `ref`, a transition (`action body transition`), a metadata usage (`action body metadata`) and an
anonymous `calc` or `occurrence`; and an anonymous `assert constraint` or one naming an existing
constraint (`constraint member`).
