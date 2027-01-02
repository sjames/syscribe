---
type: Requirement
id: REQ-TRS-SMVAR-002
name: "The condition of a sub-state or a transition is checked, and the completeness rules count conditioned entries as alternatives"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-SMVAR-001]
breakdownAdr: ADR-SYS-SMVAR-001
tags:
  - variability
  - state-machine
  - validation
---

1. {#operands} An `appliesWhen:` on a `subStates:` or `transitions:` entry that is malformed, or has
   an operand that resolves to no `FeatureDef`, shall raise `E209` on the element's file. The message
   shall name the entry: a sub-state by its dotted path, a transition by its source, its target and
   its position.
2. {#initial} Without a Configuration, the initial sub-states of one region that each carry
   `appliesWhen:` shall count as one initial sub-state for `W074`.
3. {#determinism} Without a Configuration, a transition that carries `appliesWhen:` shall take no
   part in `W072`.
4. {#product} Under a Configuration, `W070`–`W078` shall be evaluated on the projected machine, in
   which an entry whose condition holds counts as any other entry.
5. {#key} `appliesWhen` in a `subStates:` or `transitions:` entry shall raise no `W047`.

## Rationale

The base model holds the entries of every product at once, so two initial states for two exclusive
features are not a defect of any product. Whether they are exclusive is decided where a product is
validated (`validate --all-configs`).
