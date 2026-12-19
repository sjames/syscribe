---
type: Requirement
id: REQ-PV-004
name: DC connector
status: review
reqDomain: hardware
derivedFrom: [REQ-PV-000]
breakdownAdr: ADR-PV-001
verificationMethod: inspection
lintWaivers:
  - code: W110
    match: suitable
    reason: "UL 6703 defines a connector suitable for PV systems; the word is the standard's"
    by: alice
---

The DC input shall use a connector suitable for PV systems to UL 6703.
