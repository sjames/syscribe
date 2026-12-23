---
type: Requirement
id: REQ-TRS-USERTYPE-009
name: "Renamed types, fields and statuses shall be accepted under their former names with W772, and types migrate shall rewrite them through the guarded-write engine"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-USERTYPE-000]
breakdownAdr: ADR-SYS-USERTYPE-001
tags:
  - user-types
---

- A former type name in `renamedFrom`, and a former field or status name in `renamed.fields` or
  `renamed.statuses`, **shall** be accepted, checked under the new name, and raise warning `W772`
  naming the old and new names.
- `types migrate [<Type>] [--drop <field>] [--dry-run] [--by <actor> --reason <text> --commit]`
  **shall** rewrite every former name to its new name and, with `--drop`, remove an undeclared
  field, through the guarded-write engine with protected paths and agent attribution applied;
  `--dry-run` **shall** print the changes and write nothing.
- `migrate` **shall not** rewrite an `id`, convert a value between field types, or change a status
  that has no `renamed` entry.

**Acceptance criteria:** with `renamed.fields = { freq = "cadence" }` an element using `freq: daily`
raises one `W772` and no `E004`; after `types migrate Habit` the element has `cadence: daily` and 0
findings; `--dry-run` leaves every file byte-identical.
