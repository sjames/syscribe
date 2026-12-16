---
type: Requirement
id: REQ-TRS-REQPAT-001
name: "A requirement can carry a structured statement that syscribe checks"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - research
  - requirements
---

A Requirement shall be able to carry an optional structured statement of its behaviour (scope, condition, component, response, timing). Syscribe shall check a set of such statements for mutual consistency, check one against an executable state machine of the element that satisfies the requirement, and evaluate one as a monitor over an ingested trace.

## Rationale

Candidate from the research survey of 2026-12-16 (GH #552). A draft statement of intent: refine
it, and break it down under an ADR, before implementation starts.
