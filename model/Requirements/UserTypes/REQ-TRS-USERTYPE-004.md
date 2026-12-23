---
type: Requirement
id: REQ-TRS-USERTYPE-004
name: "A declared type's status: shall be one of its declared statuses, defaulting to draft, active, retired, with a status outside the list raising E007"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-USERTYPE-000]
breakdownAdr: ADR-SYS-USERTYPE-001
tags:
  - user-types
---

An element of a declared type **shall** accept `status:` values from the type's `statuses` list,
which **shall** default to `["draft", "active", "retired"]` when the key is omitted. An element
without `status:` **shall** be treated as having the first listed status. A value not in the list
**shall** raise `E007` listing the declared statuses; with `statuses = []` any `status:` **shall**
raise `E007`. A status named `draft` **shall** suppress the same draft-suppressed findings it
suppresses on built-in types.

**Acceptance criteria:** `status: paused` on a `Habit` declaring `active, paused, retired` gives
0 findings; `status: done` gives one `E007` naming the three statuses; a type with no `statuses`
key accepts `draft`, `active` and `retired` and rejects `approved`.
