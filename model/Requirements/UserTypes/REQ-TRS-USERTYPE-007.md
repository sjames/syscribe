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
  accept declared types through the guarded-write engine.
- A declared numeric field **shall** be readable as a value reference `{{<Elem>.<field>}}`.
- `capabilities` **shall** list `[types]` as a model-format capability.

**Acceptance criteria:** `template Habit -m <life model>` validates after filling the placeholders;
`set HAB-001 custom.cadence=daly` exits 1 and leaves the file unchanged; `list Habit --where
custom.target>20` returns `HAB-001`; MCP `create_element` of a `Possession` without `name` reports
`E004` in its validation delta.
