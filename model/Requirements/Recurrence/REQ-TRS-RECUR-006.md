---
type: Requirement
id: REQ-TRS-RECUR-006
name: "validate shall report W780-W783, I780 and I781 only when --as-of is given, draft-suppressed and --deny-gateable"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-RECUR-000]
breakdownAdr: ADR-SYS-RECUR-001
tags:
  - recurrence
  - validation
---

`validate --as-of D` **shall** raise `W780` for a recurring element `overdue` or `never` done at
`D`, `W781` for an expiry date passed at `D`, `I780` for a recurring element `soon` at `D`, `I781`
for an expiry date `expiring` at `D`, `W782` for a recurring element whose done date cannot be
determined, and `W783` for a TestEnvironment whose `calibrationDue` is before `D` while
`calibrationStatus` is `valid`. These codes **shall not** be raised on an element in draft status
and **shall** be gateable with `--deny`. `validate` without `--as-of` **shall** raise none of
them, and its findings **shall** be identical on any two days for the same repository content.

**Acceptance criteria:** on a model with one overdue recurring TestCase, `validate` exits 0 with no
`W780`; `validate --as-of 2027-06-01 --deny W780` exits 2; the same element in `draft` raises
nothing; running `validate` with the system clock set one year apart produces identical output.
