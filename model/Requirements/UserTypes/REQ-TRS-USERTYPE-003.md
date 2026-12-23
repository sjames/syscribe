---
type: Requirement
id: REQ-TRS-USERTYPE-003
name: "Declared fields shall be typed values under custom_fields:, with an absent required field raising E004, an ill-typed value E770 and an undeclared key W771"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-USERTYPE-000]
breakdownAdr: ADR-SYS-USERTYPE-001
tags:
  - user-types
---

A `[types.<Name>.fields.<field>]` table **shall** accept `type` (`string`, `integer`, `number`,
`boolean`, `date`, `datetime`, `enum`, `user`; default `string`), `values`, `unit`, `range`,
`pattern`, `list`, `required`, `default` and `description` with the meanings of
`ADR-SYS-USERTYPE-001` D3. On an element of that type the field's value **shall** be read from
`custom_fields.<field>`.

- An absent `required` field **shall** raise `E004` naming the field.
- A value of the wrong value type, outside `values`, `range` or `pattern`, with a unit of another
  dimension, or a list where a scalar is declared (or the reverse) **shall** raise `E770` naming
  the field, its declared type and the value.
- A `custom_fields:` key the type does not declare **shall** raise warning `W771`, unless the type
  sets `openFields = true` or the key starts with `mg_`.
- A `default` **shall** be used for an absent value by `show`, value references and `--where`,
  and **shall not** be written into the file.

**Acceptance criteria:** the `Habit` example of the ADR validates with 0 findings; `cadence: daly`
raises one `E770`; omitting `cadence` raises one `E004`; `cadance: daily` raises one `W771`;
`target: "30 h"` against `unit = "min"` is accepted and shown as 1800 min; `target: "30 kg"`
raises `E770`.
