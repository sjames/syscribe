---
type: Requirement
id: REQ-TRS-BT-008
name: "A dependent's binding window may not close before the window of what it depends on opens"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-BT-000]
breakdownAdr: Decisions::BindingTimeADR
tags:
  - variability
  - binding-time
---

For a parameter, against the sibling parameters named in its `derivedFrom:` expression and its driver (the parameter whose `drives:` names it, or its deprecated `bindTo:` target), and for a feature, against the features it `requires:`, the tool shall report `E229` when the dependent's window closes before the dependency's window opens (`latest(dependent) < earliest(dependency)`, so no choice of stage can satisfy the dependency); checked only when both ends declare a window. This generalises `E229` of [[REQ-TRS-PARAM-004]].

**Acceptance criteria:**
- A parameter whose window closes at `compile`, `derivedFrom` a sibling whose window opens at `load`, is an error; the reverse is clean.
- A feature that `requires:` a feature whose window opens after its own closes is an error.
- A parameter `derivedFrom` a target, or driven by a driver, whose window overlaps its own is feasible and silent.
- A parameter driven (`drives:` or `bindTo:`) by a system parameter that binds later is `E229`.
- An edge with an unspecified end is not checked.
