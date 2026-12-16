---
type: Requirement
id: REQ-TRS-ENRICH-001
name: "Failing results are associated with the features that distinguish them"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - research
  - variability
---

Syscribe shall report, over the results recorded for a set of Configurations, the features and feature pairs that are selected significantly more often in Configurations with a failing result of a TestCase than in those where it passes, with the counts the association rests on.

## Rationale

Candidate from the research survey of 2026-12-16 (GH #552). A draft statement of intent: refine
it, and break it down under an ADR, before implementation starts.
