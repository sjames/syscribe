---
type: Requirement
id: REQ-TRS-SMVAR-004
name: "A feature condition on a sub-state or a transition is read from and written to SysML text"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-SMVAR-001]
breakdownAdr: ADR-SYS-SMVAR-001
tags:
  - variability
  - state-machine
  - sysmlv2
---

1. {#ingest} In a `sysmlSubmodel: true` package, a `@SyscribeFeature { featureId = '<expr>'; }`
   annotation in the body of a `state` that becomes a `subStates:` entry, or in the body of a
   transition, shall become `appliesWhen: <expr>` on that entry.
2. {#export} `export-sysml` shall write the `appliesWhen:` of a `subStates:` or `transitions:` entry
   as that annotation in the body of the state or transition when the value is one expression, so
   that the text read as a submodel has the same entries with the same conditions.
3. {#shape} An entry whose `appliesWhen:` is not one expression shall be written as a comment and
   counted as a behaviour entry that was not exported.

## Rationale

GH #649 and GH #644: 0.69.0 counted such an annotation in `W543` as having no effect. With
REQ-TRS-SMVAR-001 it has one.
