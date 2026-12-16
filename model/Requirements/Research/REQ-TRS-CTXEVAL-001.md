---
type: Requirement
id: REQ-TRS-CTXEVAL-001
name: "The effect of generated agent context on task success is measured"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - research
  - agents
---

The project shall have a repeatable procedure that runs a fixed set of model-authoring tasks with and without the output of `agent-guide` and `context`, and reports task success and cost for each arm.

## Rationale

Candidate from the research survey of 2026-12-16 (GH #552). A draft statement of intent: refine
it, and break it down under an ADR, before implementation starts.
