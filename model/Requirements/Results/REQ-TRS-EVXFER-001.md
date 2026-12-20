---
type: Requirement
id: REQ-TRS-EVXFER-001
name: "A test result counts for another Configuration whose projected slice is identical"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - results
  - variability
---

A result recorded for one Configuration shall be reportable as evidence for another Configuration when the projection hash of the TestCase, of every requirement it verifies and of every element satisfying those requirements is the same in both. A transferred result shall be shown as transferred, with its source Configuration, and never as run on the target.

The rule that decides "identical", the opt-in modes, the refusals and the readers are decided in `ADR-SYS-EVXFER-001` and broken down into `REQ-TRS-EVXFER-002` (the slice at ingest), `-003` (the transfer rule and view), `-004` (readers), `-005` (`results transfer`), `-006` (`W618`/`W619`) and `-007` (baselines). Global (config-less) evidence under transfer is proposed in `ADR-SYS-EVXFER-002` (GH #587) and broken down, as drafts, into `-008` (the invariance check), `-009` (marking, `results transfer`, the warning), `-010` (the ingest notice, MCP `config`) and `-011` (`results attach`).

## Rationale

Candidate from the research survey of 2026-12-16 (GH #552), refined after the owner's decisions on the ADR (2026-12-19, GH #584).
