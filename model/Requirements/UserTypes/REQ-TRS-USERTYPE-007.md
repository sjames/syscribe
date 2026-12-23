---
type: Requirement
id: REQ-TRS-USERTYPE-007
name: "A declared type shall be authored and read through template, set, list, show, find, MCP, the web UI and export-html with its declared fields checked before every write"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-USERTYPE-000]
breakdownAdr: ADR-SYS-USERTYPE-001
tags:
  - user-types
---

- `template <Type>` with a model root **shall** print a valid skeleton of a declared type: the
  identity fields, every required field with a placeholder, enum values and units as comments,
  and the `home` package as the suggested location.
- `set <id> custom.<field>=<value>` and `custom.<field>.add` **shall** check the value against the
  declaration and write nothing when it raises `E770`; a key of an undeclared custom field
  **shall** stay read-only as today.
- `list <Type>`, `ls`, `find` and `show` **shall** accept a declared type; `--where
  custom.<field>` **shall** compare numbers and dates by value for declared numeric and date
  fields; `show`, the web detail panel and `export-html` **shall** render declared fields as a
  labelled table with units and mark defaults.
- MCP `create_element`, `update_element` and `apply_changes` and the web create form **shall**
  accept declared types through the guarded-write engine, and that engine **shall** refuse a write
  that introduces a new `E004`, `E770` or `E771` on an element of a declared type, writing
  nothing; a dry run **shall** still report it, and a finding present before the write, or an
  `E004` on an element of a built-in type, **shall not** refuse it.
- A declared numeric field **shall** be readable as a value reference `{{<Elem>.<field>}}`.
- `capabilities` **shall** list `[types]` as a model-format capability.

**Acceptance criteria:** `template Habit -m <life model>` validates after filling the placeholders;
`set HAB-001 custom.cadence=daly` exits 1 and leaves the file unchanged; `list Habit --where
custom.target>20` returns `HAB-001`; MCP `create_element` of a `Possession` without `name` is
refused with `E004` and writes no file; MCP `update_element` setting `custom_fields.cadence: hourly` on
`HAB-001` is refused with `E770`; MCP `create_element` of a `Requirement` without `name` commits; an
edit of `HAB-001` commits while `HAB-002` already carries an `E770`.
