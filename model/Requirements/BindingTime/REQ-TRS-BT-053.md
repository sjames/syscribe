---
type: Requirement
id: REQ-TRS-BT-053
name: "A reference evaluator of the guard tree is tested against params check in the generator examples"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BT-000]
breakdownAdr: ADR-SYS-GEN-003
tags:
  - variability
  - binding-time
  - generators
---

`examples/generators/` shall contain a reference evaluator of the guard tree of `REQ-TRS-BT-051`, written in Python, with a test that compares its verdict on each guard with `params check` on values files generated from the example models, and the aconfig reference generator shall name the guard `id` in each diagnostic it writes for a rule it cannot express (`ADR-SYS-GEN-003` decision 6).

**Acceptance criteria:**
- The test runs the evaluator and `params check` on at least one passing and one breaking values file per guard of `examples/generators/aconfig` and finds no disagreement.
- The aconfig generator's diagnostics for `CONF-UAV-BUILD-001` contain the ids of all three guards.
