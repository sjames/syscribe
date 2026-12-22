---
type: Requirement
id: REQ-TRS-CFGVAL-002
name: "validate reports an alternative or or group whose selected-child count is outside its cardinality"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-CFGVAL-000]
breakdownAdr: ADR-SYS-CFGVAL-001
tags:
  - variability
  - feature-model
  - validation
---

For each `Configuration` and each selected group feature, `validate` shall count the selected
children and shall report:

1. {#alternative} `E217` when the group is `groupKind: alternative` and the count is outside its
   cardinality (default exactly 1, or its own `cardinality:`);
2. {#or} `E218` when the group is `groupKind: or` and the count is outside its cardinality
   (default `1..*`, or its own `cardinality:`).

`cardinality:` shall be read as a multiplicity (§6): `lo..hi`, `lo..*`, or an exact number `n`
meaning `n..n`. `feature-check --deep` shall encode the same cardinality, so that `validate` and
`--deep` never disagree about a group. The count shall be computed directly, not through the
solver's subset clauses.
