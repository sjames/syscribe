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

A proposal of `syscribe sample` shall bind a required parameter of a selected feature that has no `default:` or `fallback:` to the lower bound of its `range:` (narrowed by a `--base` staging), or else to its first `enumValues:` literal, shall bind no other parameter, and shall satisfy every applicable `parameterConstraints:` entry (`ADR-SYS-SAMPLE-001` decision 5).

1. {#repair} **Repair.** A proposal that breaks a constraint is retried, for each parameter the broken constraint reads, with the next candidate in this order: the upper bound (last literal), then each number literal of a constraint that reads the parameter, then each value an authored Configuration binds it to, keeping only candidates inside the range or enumeration; after at most 8 rounds a proposal that still breaks a constraint is dropped and listed with the constraint id, and the tuples it was to cover are reported as uncovered.
2. {#nofactor} **No parameter factors.** Parameter values are not factors of the covering array.

**Acceptance criteria:**
- A required parameter with `range: "10..20"` and no default is bound to 10 in a proposal that selects its feature.
- A proposal that would break a constraint `p >= 15` binds `p` to 20.
- A proposal that would break a constraint `p == 13` binds `p` to 13.
- On `model_gti/`, where constraints fix `nominalLineVoltageV` at 208 or 415 by region, every proposal validates.
- A proposal that no candidate can satisfy is listed as dropped with the constraint id, and the exit status is 0.
