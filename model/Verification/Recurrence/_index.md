---
type: Package
name: Recurrence
---

Test cases for recurring checks and expiry dates (`ADR-SYS-RECUR-001`, GH #638): the `recurs:`
grammar, the schedules, the done date of each recurring type, expiry dates, `syscribe due`,
`validate --as-of`, the interactions with `next`, `done`, suspect links and baselines, and
discoverability. Every agenda assertion passes an explicit `--as-of`.
