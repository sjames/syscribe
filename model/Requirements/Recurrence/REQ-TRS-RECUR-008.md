---
type: Requirement
id: REQ-TRS-RECUR-008
name: "Recurrence and expiry shall be discoverable through template, help, search, tasks, explain, agent instructions, docs and the web Agenda page"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-RECUR-000]
breakdownAdr: ADR-SYS-RECUR-001
tags:
  - recurrence
  - docs
---

The `recurs:` and `completions:` fields **shall** appear in `template` and `help` for each type
that admits them; `help due`, `help --search recur`, `help --search overdue` and
`help --search expiry` **shall** find the command; `help tasks` **shall** list "schedule a
recurring check" and "log an occurrence"; `explain` **shall** describe each of `E780`–`E782`,
`W780`–`W783`, `I780` and `I781`, which **shall** appear in `prompts/spec/validation.md` and
`docs/validation/rules.md`; the agent instructions **shall** tell an agent to run `due` instead of
computing dates; `docs/model-guide/recurrence.md` **shall** document the format; the web UI
**shall** serve an Agenda page at `/due` with an as-of date input; and `examples/life/` **shall**
gain the recurring and expiring elements of `ADR-SYS-RECUR-001` D9.

**Acceptance criteria:** each listed command returns a non-empty result naming `recurs` or `due`;
the catalogue tests pass with the new codes.
