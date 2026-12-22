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

- The open items are the ones the resolved variability contract calls open. A mandatory member follows its parent and nothing else, including an abstract mandatory member. A non-mandatory abstract feature is selected exactly when one of its children is. Every other feature keeps its resolved state. The other rules are not assumed to hold, because a flat values file can set any combination.
- `residual` lists each parent, group cardinality, `requires:` and `excludes:` rule that some values of the open features break, with one example combination found by the SAT solver. A rule the closed choices already guarantee, or one that reads no open feature, is not listed.
- The `mandatory` rule is not listed, because a mandatory member follows its parent and no value of the open features breaks it.
- A `parameterConstraints:` entry is listed when values within the effective ranges of its open parameters can break it. The effective range is the declared `range:` narrowed along the `derivedFrom:` chain, and is unbounded when none is declared. Interval evaluation proves an entry safe; otherwise the corners of the ranges are tried, lower bound first, and the first one that breaks the entry is its example. An entry that neither is proved safe nor breaks at a corner is listed as `unknown`, never as safe.
- `residual --json` carries the same list as `breakable`, an optional, compatible addition to its schema. An unstaged Configuration has an empty list.
- With `[variability] residual_constraints = true` in `.syscribe.toml`, `validate` raises warning `W756` for a Configuration that is not draft and has at least one such constraint; `--deny W756` gates it. A malformed `[variability]` entry is warning `W757` and is ignored.
- The result is deterministic, including the example combination.

## Rationale

A flat flag file cannot express `requires`, `excludes` or ranges. Whoever integrates it needs to know which rules are left to the running system.
