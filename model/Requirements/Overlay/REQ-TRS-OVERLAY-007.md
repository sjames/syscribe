---
type: Requirement
id: REQ-TRS-OVERLAY-007
name: "Findings about an imported element shall be reported where they can be fixed"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-OVERLAY-000]
breakdownAdr: ADR-SYS-OVERLAY-001
tags:
  - overlay
  - import
---

After validation, findings about an imported element **shall** be placed where they can be
fixed:

- A finding whose subject is source-owned content **shall** stay on the base file, and its
  message **shall** add the hint "fix in <importedFrom label> and re-import". The set of such codes
  **shall** be one table in the code, containing at least `E001`, `E002`, `E006`, `E012`, `E023`
  and `W042`.
- Every other finding about an imported element **shall** be reported against its overlay when
  it has one, and otherwise against the base file.
- Draft suppression **shall** use the merged element's status, including the injected default
  (REQ-TRS-OVERLAY-005).
- `W324` **shall** be evaluated over the overlay file's git history, with a projection of the
  overlay's local fields: a guarded status set in the overlay followed by a later change to the
  overlay's local fields without an amendment raises it on the overlay. A change to
  source-owned content **shall never** raise `W324`; `W570` covers it.

**Acceptance criteria:** an approved overlaid requirement with no satisfier reports `W300` at the
overlay path; an imported requirement with an empty body reports `E012` at the base path with the
hint; in a git fixture with `require_amendments = true`, changing the base text of an approved
imported requirement raises `W570` and not `W324`, and changing its overlay `appliesWhen` without
an amendment raises `W324` on the overlay.
