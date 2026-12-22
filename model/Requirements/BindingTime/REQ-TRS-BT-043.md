---
type: Requirement
id: REQ-TRS-BT-043
name: "A placeholder whose parameter is still open at a Configuration's stage is not reported unbound"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BT-000]
breakdownAdr: ADR-SYS-BT-002
tags:
  - variability
  - binding-time
---

In a staged Configuration, a feature-parameter placeholder (in a `features:` entry, an `Attribute` value, an `AttributeDef` default, a body, a typed field, a tagged value, a machine or a step) whose parameter is open at the Configuration's stage — its window reaches a later stage or contains `runtime` — shall raise no `E243`/`W245` for that Configuration (`ADR-SYS-BT-002` decision 3), as `REQ-TRS-BT-020` does for `W017`. A required parameter whose window has closed without a value stays `E243`/`W245`.

1. {#e242} **`E242`.** Where the placeholder's feature is undecided at the Configuration's stage rather than deselected, the message says *undecided*, names the Configuration's stage and the window in which a later stage can still deselect the feature.
2. {#w246} **`W246`** (owner decision 5). A placeholder whose parameter's window contains `runtime` is `W246` for a Configuration that activates it, gives the parameter no value by a binding of its chain, and leaves no stage before `runtime` in the window after its own (an unstaged Configuration counts as before every stage). A Configuration that a staged Configuration derives from is not checked: that one completes it. The message names the Configurations.

**Acceptance criteria:**
- An approved element with an entry bound to a required `compile..load` parameter is silent at a `compile` Configuration that leaves the parameter unbound, under `validate` and `validate --config`.
- The same entry bound to a required `compile`-only parameter is still `E243`.
- `E242` for an entry active where its feature is undecided says *undecided* and names the Configuration's stage.
- `W246` is silent for a parameter a `runtime`-stage Configuration binds, and names that Configuration when it does not.
