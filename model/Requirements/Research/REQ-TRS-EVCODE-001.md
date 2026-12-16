---
type: Requirement
id: REQ-TRS-EVCODE-001
name: "Trace links record how they were asserted and whether a person reviewed them"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - research
  - traceability
---

A trace link (`satisfies:`, `verifies:`, `derivedFrom:`, `refines:` or a user-defined link) shall be able to carry its assertion provenance: the method (`manual`, `agent`, `imported`, `inferred`) and, when reviewed, who reviewed it. A project shall be able to opt in to coverage checks (`W300`, `W002`) that do not count a link asserted by an agent and not yet reviewed. Syscribe shall export candidate links for external validation and ingest the verdicts, without calling a language model itself.

## Rationale

Candidate from the research survey of 2026-12-16 (GH #552). A draft statement of intent: refine
it, and break it down under an ADR, before implementation starts.
