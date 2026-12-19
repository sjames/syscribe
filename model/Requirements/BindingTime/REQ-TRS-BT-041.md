---
type: Requirement
id: REQ-TRS-BT-041
name: "The constraints that late-bound choices can break are reported before the product ships"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-BT-000]
breakdownAdr: ADR-SYS-GEN-002
tags:
  - variability
  - binding-time
---

For a staged Configuration, Syscribe shall report each feature or parameter constraint that some combination of its still-open items can break, because the running system has to enforce it.

## Behavior

- `residual` lists, for each `requires:`, `excludes:`, group or cardinality rule, whether the open features can break it, with one example combination. A rule the closed choices already guarantee is not listed.
- A `parameterConstraints:` entry is listed when values within the effective ranges of its open parameters can break it. One that cannot be decided this way is listed as `unknown`, never as safe.
- `residual --json` carries the same list, as an optional, compatible addition to its schema.
- An opt-in warning, gateable with `--deny`, is raised by `validate` for a Configuration that is not draft and has at least one such constraint. Its code and configuration key are assigned at implementation.
- The result is deterministic, including the example combination.

## Rationale

A flat flag file cannot express `requires`, `excludes` or ranges. Whoever integrates it needs to know which rules are left to the running system.
