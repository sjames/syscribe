---
type: Requirement
id: REQ-TRS-INDEP-001
name: "Verification evidence is independent of the agent that built the code"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - research
  - agents
---

Syscribe shall report when the same agent actor authored both the code an element names in `implementedBy:` and the TestCase that verifies it. A TestCase shall be markable as held out, so that `context` and the MCP read tools withhold it from an actor in a builder role. Syscribe shall report an agent commit that changes implementing code and, in the same change, weakens a scenario that verifies it.

## Rationale

Candidate from the research survey of 2026-12-16 (GH #552). A draft statement of intent: refine
it, and break it down under an ADR, before implementation starts.
