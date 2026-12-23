---
type: Requirement
id: REQ-TRS-FEATLIFE-003
name: "validate reports a Configuration that selects a deprecated, proposed or retired feature"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-FEATLIFE-000]
breakdownAdr: ADR-SYS-FEATLIFE-001
tags:
  - variability
  - feature-model
  - validation
---

`syscribe validate` shall judge the effective selection of each Configuration against the status of every feature it selects (`ADR-SYS-FEATLIFE-001` decision 3).

1. {#deprecated} **Deprecated.** A Configuration whose status is `review`, `approved` or `released` that selects a `deprecated` feature is `W236`, naming the replacement.
2. {#proposed} **Proposed.** A Configuration whose status is `approved` or `released` that selects a `proposed` feature is `W237`.
3. {#retired} **Retired.** A Configuration whose status is not `retired` that selects a `retired` feature is `E246`.
4. {#implied} **Implied selection.** A feature selected only through the feature tree (an implied parent or a mandatory member) is judged like a named one, and the message names the feature that implies it.
5. {#retiredconf} **Retired Configuration.** A `retired` Configuration raises none of these codes.

**Acceptance criteria:**
- An approved Configuration naming a deprecated feature is `W236` with the `replacedBy:` target in the message; the same Configuration as `draft` is silent.
- A released Configuration selecting a child of a deprecated parent is `W236` on the parent, naming the child.
- A draft Configuration naming a retired feature is `E246`; a retired Configuration naming it is silent.
- `validate --deny W236` exits 2 on a model whose only finding is `W236`.
