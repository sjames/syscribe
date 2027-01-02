---
type: Requirement
id: REQ-TRS-SMVAR-003
name: "Conditioned sub-states and transitions are listed by feature, compared between products and announced by simulate"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-SMVAR-001]
breakdownAdr: ADR-SYS-SMVAR-001
tags:
  - variability
  - state-machine
  - cli
---

1. {#gates} `feature <F>` shall list under Gates every sub-state and transition whose condition, or
   the condition of a sub-state it is nested in, names `F` or a feature beneath it, and `list
   --feature <F>` shall list the element that holds it.
2. {#diff} `diff --config A --config B` shall list, for a state machine that is in both products,
   the sub-states and transitions that are in one of them only.
3. {#superset} `simulate` run without `--config` on a machine that has a conditioned sub-state or
   transition shall write one note to stderr that every such entry is in the machine and that this
   is the behaviour of no single product. The exit code and stdout shall not change.
4. {#capability} A model in which a sub-state or a transition carries `appliesWhen:` shall use the
   capability `stateEntryConditions`, since `0.70.0`.

## Rationale

The same listings exist for a gated `features:` or `connections:` entry (REQ-TRS-VARVAL-002,
REQ-TRS-VARVAL-005). A tool older than 0.70.0 keeps the entries in every product, so the model must
not be read by one silently.
