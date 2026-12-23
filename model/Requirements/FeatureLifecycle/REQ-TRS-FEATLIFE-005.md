---
type: Requirement
id: REQ-TRS-FEATLIFE-005
name: "A feature or design element that the retirement of a feature makes dead is reported with W241"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-FEATLIFE-000]
breakdownAdr: ADR-SYS-FEATLIFE-001
tags:
  - variability
  - feature-model
---

Syscribe shall report `W241`, naming the retired feature, on a non-draft element that the retirement of a feature makes absent from every product (`ADR-SYS-FEATLIFE-001` decision 5).

1. {#feature} **Feature.** A feature that is not retired and is selectable only when a retired feature is selected: `validate` reports a descendant of a retired feature and a feature whose `requires:` names one; `feature-check --deep` reports every such feature in place of `E224`.
2. {#gate} **Design element.** An element whose effective `appliesWhen:` evaluates to false when every retired feature is deselected.
3. {#deprecated} **Deprecated.** A `deprecated` feature raises no finding on the elements that depend on it.

**Acceptance criteria:**
- A child of a retired parent, with no status of its own, is `W241` naming the parent; giving it `status: retired` clears the finding.
- A feature with `requires: [F]` where F is retired is `W241`.
- A `PartDef` with `appliesWhen: F` where F is retired is `W241`; with `appliesWhen: F or G` where G is active it is silent.
- A draft element in each of these cases raises no `W241`.
