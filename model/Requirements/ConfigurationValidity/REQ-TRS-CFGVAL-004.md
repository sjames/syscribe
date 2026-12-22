---
type: Requirement
id: REQ-TRS-CFGVAL-004
name: "A partial Configuration is reported only for a constraint that no completion can satisfy locally"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CFGVAL-000]
breakdownAdr: ADR-SYS-CFGVAL-001
tags:
  - variability
  - feature-model
  - validation
  - binding-time
---

The checks of `REQ-TRS-CFGVAL-001` to `REQ-TRS-CFGVAL-003` shall be three-valued. Each
`Configuration` shall have one open set of features, defined once and shared by these checks,
`E219` and `E225`; a feature in it is unknown and every other absent feature is deselected. A
constraint shall be reported only when it is false for every value of its unknown features: for
example an explicitly deselected mandatory feature, two selected children of an `alternative`
group, or selected plus unknown children fewer than a group's lower bound.

The open set shall be:

1. {#draft} for a `Configuration` with `status: draft`, every feature its effective selection does
   not name;
2. {#staged} for a `Configuration` with `bindingStage:`, the features still open at its stage as
   projection defines them (`open_features`: a binding window that reaches a later stage and no
   `Configuration` of its `derivedFrom:` chain that decided them by then);
3. {#closed} for every other `Configuration`, empty.

An abstract feature whose derived value is not selected is unknown when a feature below it is
unknown. Whether the unknown features can still be completed together shall remain the job of
`feature-check --deep` (`E758`).
