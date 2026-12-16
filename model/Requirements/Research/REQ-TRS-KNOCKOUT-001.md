---
type: Requirement
id: REQ-TRS-KNOCKOUT-001
name: "A design value can be perturbed to find what verifies it"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - research
  - verification
---

Syscribe shall provide a command that perturbs the value of one attribute addressable as `{{Elem.attr}}` and reports every constraint, executable scenario and TestCase whose outcome changes. An attribute whose perturbation changes no outcome shall be reported as unverified.

## Rationale

Candidate from the research survey of 2026-12-16 (GH #552). A draft statement of intent: refine
it, and break it down under an ADR, before implementation starts.
