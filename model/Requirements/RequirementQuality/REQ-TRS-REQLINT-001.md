---
type: Requirement
id: REQ-TRS-REQLINT-001
name: "Requirement statements are checked against ISO/IEC/IEEE 29148 quality characteristics"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - research
  - requirements
---

Syscribe shall offer opt-in checks of a requirement statement for the characteristics of ISO/IEC/IEEE 29148 that can be judged from the text: vague or weak wording, more than one obligation in a statement, a quantity with no unit, and wording that cannot be verified. A project shall be able to declare its defined terms, and a term the project defines shall not be reported as vague.

## Rationale

Candidate from the research survey of 2026-12-16 (GH #552), taken up as GH #586. Decided in
`ADR-SYS-REQLINT-001` and broken down into `REQ-TRS-REQLINT-002`..`010`.
