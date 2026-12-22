---
type: Requirement
id: REQ-TRS-CFGVAL-007
name: "Each Configuration has one effective selection closed under the feature tree"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CFGVAL-000]
breakdownAdr: ADR-SYS-CFGVAL-002
tags:
  - variability
  - feature-model
  - validation
---

Every `Configuration` with a non-empty selection shall have one *effective selection*: its own,
inherited and derived abstract entries, closed under the feature tree until nothing changes, by
these rules:

1. {#ancestor} an ancestor the selection does not name, of a selected feature, is selected;
2. {#mandatory} a `mandatory` member the selection does not name takes its parent's state
   (selected, deselected or open), and a `mandatory` top-level feature the selection does not
   name is selected;
3. {#explicit} an entry the Configuration or one of its `derivedFrom:` ancestors writes (`true` or
   `false`) is never changed by rules 1 and 2.

The effective selection shall be computed by one function, and each selected feature it adds shall
carry its source (`implied` with the selected child, or `mandatory`). The open set of
`REQ-TRS-CFGVAL-004` shall be applied to the features rules 1 and 2 leave unnamed. A `Configuration`
with no selection (`W016`) shall have no closure applied. The authored file shall not be modified.
