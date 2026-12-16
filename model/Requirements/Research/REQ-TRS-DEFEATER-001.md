---
type: Requirement
id: REQ-TRS-DEFEATER-001
name: "A safety-case node can carry defeaters that must be resolved"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - research
  - safety
---

A `Defeater` element shall be attachable to a node of a safety case, stating a reason the node may not hold, with a status of open or resolved and, when resolved, the evidence or argument that resolves it. An open defeater on the safety case of a released scope shall be reported.

## Rationale

Candidate from the research survey of 2026-12-16 (GH #552). A draft statement of intent: refine
it, and break it down under an ADR, before implementation starts.
