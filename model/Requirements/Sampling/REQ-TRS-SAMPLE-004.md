---
type: Requirement
id: REQ-TRS-SAMPLE-004
name: "A proposal binds the parameters it has to and satisfies every parameter constraint"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-SAMPLE-000]
breakdownAdr: ADR-SYS-SAMPLE-001
tags:
  - variability
  - feature-model
  - verification
---

A proposal of `syscribe sample` shall bind a required parameter of a selected feature that has no `default:` or `fallback:` to the lower bound of its `range:`, or else to its first `enumValues:` literal, shall bind no other parameter, and shall satisfy every applicable `parameterConstraints:` entry (`ADR-SYS-SAMPLE-001` decision 5).

1. {#repair} **Repair.** A proposal that breaks a constraint with the lower bound is retried with the upper bound; one that still breaks it is dropped and listed with the constraint id, and the tuples it was to cover are reported as uncovered.
2. {#nofactor} **No parameter factors.** Parameter values are not factors of the covering array.

**Acceptance criteria:**
- A required parameter with `range: "10..20"` and no default is bound to 10 in a proposal that selects its feature.
- A proposal that would break a constraint `p >= 15` binds `p` to 20.
- A proposal that no bound can satisfy is listed as dropped with the constraint id, and the exit status is 0.
