---
type: Requirement
id: REQ-TRS-EVPACK-001
name: "A baseline and its evidence can be exported as one verifiable bundle"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - research
  - baselines
---

Syscribe shall export, for a Baseline, one bundle holding its manifest, the results recorded for its scope with their provenance, the hashes of referenced artefacts and the versions of the tools that produced them, in an established packaging format.

## Rationale

Candidate from the research survey of 2026-12-16 (GH #552). A draft statement of intent: refine
it, and break it down under an ADR, before implementation starts.
