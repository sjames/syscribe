---
type: Requirement
id: REQ-TRS-CFGVAL-011
name: "FeatureDef defaultValue is not part of the format"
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

The format specification shall not define a `defaultValue` field for `FeatureDef` or for a
`featureTree:` entry, and shall state that a feature a `Configuration` does not name takes its
value from the effective selection of `REQ-TRS-CFGVAL-007`. `defaultValue:` on a `FeatureDef` or a
`featureTree:` entry shall raise `W047`, and the message shall name `mandatory: true`, an explicit
`features:` entry and a shared `derivedFrom:` base as the replacements.
