---
type: Requirement
id: REQ-TRS-BT-014
name: "Values bound by a staged ancestor are closed for every descendant and may only be narrowed"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-BT-000]
breakdownAdr: Decisions::BindingTimeADR
tags:
  - variability
  - binding-time
---

A selection or value bound by a `derivedFrom:` ancestor that declares a `bindingStage:` shall be closed for every descendant, staged or not: a descendant that gives the key a different value than the nearest ancestor that authors it shall raise `E754`, and listing the key in `overrides:` shall not reopen it (`E754` is raised all the same). Restating the same value shall raise no finding (numbers compare by value, `1000` = `1000.0`). An ancestor without a `bindingStage:` closes nothing: a descendant that changes its decision makes an override, which `REQ-TRS-CFGVAL-013` and `REQ-TRS-CFGVAL-014` govern (`W234` unless declared in `overrides:`). A Configuration narrows a still-open parameter with an optional `parameterNarrowing:` map — `<feature>.<param>` to a `lo..hi` range string or a list of enum values — which shall lie inside the parameter's declared `range:`/`enumValues:` and inside every ancestor's narrowing (`E755`, which also covers a malformed entry or one naming no parameter); a binding shall lie inside the narrowing in force along the chain (`E756`).

**Acceptance criteria:**
- A child that rebinds a parameter its staged base bound to a different value is `E754`; the same value (`1000.0` for `1000`) raises no finding.
- A child that sets a feature selection its staged base decided otherwise is `E754`.
- A child without a `bindingStage:` that flips a feature or rebinds a parameter its staged base decided is `E754`; with the key also listed in `overrides:` it is still `E754` and raises no `W234`.
- A child, staged or not, that rebinds a parameter its unstaged base bound raises `W234` and no `E754`.
- A child whose `parameterNarrowing:` shrinks the range, and whose binding lies inside it, is clean; one that widens it is `E755`; a binding outside the narrowed range is `E756`. The same holds for an enum list.
