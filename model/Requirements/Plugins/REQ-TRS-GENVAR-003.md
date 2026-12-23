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
- **Window edge.** A feature no Configuration decides whose window closes exactly at the contract's stage, when that stage is before `runtime`, includes no later stage: it is `deselected` and closed, and `residual` lists it as closed, not as still bindable.
- **Implied selection.** A feature no Configuration in the chain decides is `selected` when a selected feature is its child, and is then decided by, and closed with, that child. A mandatory feature no Configuration decides takes its parent's state, so it is `selected` at a root and under a selected parent, and is never open. The parameters of such a feature are treated as those of any selected feature.
- **Open.** A feature or parameter is `open` when its window includes a stage later than the contract's stage, or includes `runtime`, and no Configuration whose stage is before `runtime` has decided it.
- **Initial value.** A value set by a `runtime`-stage Configuration is an initial value: the item keeps its state or value and stays open.
- **Closed.** A value decided at a stage before `runtime` is closed, consistent with `E754`. A fixed or derived parameter and an item with no window are never open.
- **Defaults do not decide.** A parameter that has only a `default:` or `fallback:` is not decided by it.
- **`drives:` and `bindTo:`.** A parameter that takes its value from a bound driver (the parameter whose `drives:` names it, or the target of its deprecated `bindTo:`) is decided by that binding: it has the stage and Configuration of the binding, and is closed when the source was bound before `runtime`. A source bound at `runtime` gives an initial value and the parameter stays open. Until the source is bound, the parameter's own window decides whether it is open.
- **Refined vocabularies.** "Before `runtime`" is read in the effective stage order, so a stage a project adds before `runtime` closes an item.

## Acceptance

For a Configuration at a stage before `runtime`, the open items equal the items `residual` lists as still bindable. `params export`, `params check`, the generator request, `configure` and `show` read the same states and values.
