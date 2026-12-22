---
id: REQ-TRS-BT-019
type: Requirement
name: "feature-check --deep verifies that a staged chain remains satisfiable"
status: draft
reqDomain: software
verificationMethod: test
---

`feature-check --deep` shall verify, for a staged `derivedFrom:` chain, that each stage's bindings leave at least one valid completion in the later windows; an unsatisfiable stage shall be an error (`E758`) naming the Configuration that closed the last valid completion — the earliest in the chain, not the ones that merely inherit its choices. A staged Configuration that leaves features open at its stage (their window reaches a later stage and no Configuration of its chain decided them, `ADR-SYS-CFGVAL-001`) is deliberately partial, so it is judged by this check and not by the completeness rules: `E225` does not apply to it, and `E219` is not raised for a required feature that is still open. A staged Configuration with nothing open, and an unstaged one, are judged as complete.

**Acceptance criteria:**
- A `compile` Configuration whose bindings leave no valid completion of a later feature is reported, naming it.
- A satisfiable chain is clean, and a partial Configuration whose required feature is bound later raises neither `E219` nor `E225`.
- A staged Configuration whose required feature is still open at its stage raises no `E219`, whether or not another Configuration refines it, and `residual --config` lists that feature as open.
- An unstaged Configuration missing a required feature is still `E219`.
