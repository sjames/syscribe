---
type: Requirement
id: REQ-TRS-KNOCKOUT-001
name: "A design value can be perturbed in memory to find which in-process checks notice it"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - research
  - verification
  - value-references
---

Syscribe shall provide a read-only knockout screen that perturbs one design value or feature parameter at a time, in memory, along a fixed ladder of probes, and records which in-process checks change their outcome: constraints, the budget roll-up, `parameterConstraints:`, executable scenarios and, on request, validation findings. Each screened value shall be graded `killed`, `loose`, `exported`, `mentioned-only`, `unnoticed` or `not-screened`, so that a value nothing in the model checks is reported as such. The model files are never written.

The subjects, probes, detectors, grades, record, warning and readers are decided in `ADR-SYS-KNOCKOUT-001` (accepted with the owner's nine decisions, GH #585) and broken down into `REQ-TRS-KNOCKOUT-002` (subjects and probes), `-003` (constraint, budget and parameter-constraint detectors, and indicators), `-004` (executable scenarios), `-005` (validation findings), `-006` (grades, score and the `knockout` command), `-007` (product lines), `-008` (the record), `-009` (`W333`), `-010` (readers and MCP) and `-011` (design values that machines and scenario steps read).

## Rationale

Candidate from the research survey of 2026-12-16 (GH #552), refined after the owner's decisions on the ADR (2026-12-19, GH #585). A hand-run screen of `model_gti` found values that are checked, checked only loosely, unnoticed, mentioned only in prose, and one stated as a hard-coded literal in a machine instead of read from its parameter.
