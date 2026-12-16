---
type: Requirement
id: REQ-TRS-EVCODE-002
name: "An element records the provenance of its trace links"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-EVCODE-001]
breakdownAdr: ADR-SYS-LINKPROV-001
tags:
  - traceability
---

An element shall accept `linkProvenance:`, a map from a link target as authored to `{method, by?, date?, note?, check?, reviewedBy?, reviewedAt?}` with `method` one of `manual`, `agent`, `imported`, `inferred`, `unknown`. A malformed map or entry shall be `E332`. An entry for a target the element does not link to shall be `W330`. The field shall not take part in the suspect projection.
