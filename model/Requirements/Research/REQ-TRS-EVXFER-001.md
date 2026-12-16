---
type: Requirement
id: REQ-TRS-EVXFER-001
name: "A test result counts for another Configuration whose projected slice is identical"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - research
  - variability
---

A result recorded for one Configuration shall be reportable as evidence for another Configuration when the projection hash of the TestCase, of every requirement it verifies and of every element satisfying those requirements is the same in both. A transferred result shall be shown as transferred, with its source Configuration, and never as run on the target.

## Rationale

Candidate from the research survey of 2026-12-16 (GH #552). A draft statement of intent: refine
it, and break it down under an ADR, before implementation starts.
