---
type: Requirement
id: REQ-TRS-GENVAR-003
name: "A feature is selected, deselected or undecided, and an item is open until a stage before runtime decides it"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-GENVAR-001]
breakdownAdr: ADR-SYS-GEN-002
tags:
  - plugins
  - generators
  - variability
---

The resolved contract shall state for each feature whether it is `selected`, `deselected` or `undecided`, and for each feature and parameter whether it is `open` to a later change, by one rule used wherever the contract is read.

## Behavior

- **Undecided.** A feature is `undecided` when no Configuration in the `derivedFrom:` chain decides it, it is a real choice (not abstract, not mandatory) and its binding window includes a stage later than the contract's stage, or the contract's stage is `runtime` and the window includes `runtime`. Any other feature the effective selection does not select is `deselected`.
- **Open.** A feature or parameter is `open` when its window includes a stage later than the contract's stage, or includes `runtime`, and no Configuration whose stage is before `runtime` has decided it.
- **Initial value.** A value set by a `runtime`-stage Configuration is an initial value: the item keeps its state or value and stays open.
- **Closed.** A value decided at a stage before `runtime` is closed, consistent with `E754`. A fixed or derived parameter and an item with no window are never open.
- **Defaults do not decide.** A parameter that has only a `default:` or `fallback:` is not decided by it.
- **Refined vocabularies.** "Before `runtime`" is read in the effective stage order, so a stage a project adds before `runtime` closes an item.

## Acceptance

For a Configuration at a stage before `runtime`, the open items equal the items `residual` lists as still bindable.
