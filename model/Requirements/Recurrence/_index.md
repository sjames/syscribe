---
type: Package
name: Recurrence
---

Requirements for recurring checks and expiry dates (GH #638): the `recurs:` field, the
completion record each recurring type keeps, expiry dates, the `syscribe due` agenda and
`validate --as-of`. All derive from `REQ-TRS-RECUR-000` and are governed by `ADR-SYS-RECUR-001`
(`Decisions::RecurrenceADR`). Plain `validate` stays clock-free (owner decision on GH #638).
