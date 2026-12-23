---
type: Requirement
id: REQ-TRS-USERTYPE-001
name: "A project shall be able to declare element types in a [types] table of .syscribe.toml, with a malformed declaration reported as W770 and ignored as a whole"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-USERTYPE-000]
breakdownAdr: ADR-SYS-USERTYPE-001
tags:
  - user-types
---

A project **shall** be able to declare element types in `<model_root>/.syscribe.toml` as
`[types.<Name>]` tables accepting the optional keys `description`, `idPrefix`, `statuses`,
`fields`, `openFields`, `links`, `traceLinks`, `sysmlKind`, `home`, `renamedFrom` and `renamed`,
written camelCase or snake_case, with the meanings and defaults of `ADR-SYS-USERTYPE-001` D1.

A type name **shall** match `^[A-Z][A-Za-z0-9]*$` and **shall not** equal, compared
case-insensitively, a built-in element type name or alias, `Unknown`, a declared link type, or
another declared type name or `renamedFrom` entry. An `idPrefix` **shall** match
`^[A-Z][A-Z0-9]{1,11}$` and **shall not** equal a built-in prefix, another declared type's
prefix or an `[ids.prefixes]` prefix.

A declaration with a defect listed in D1 **shall** raise warning `W770` naming the type and the
defect, and the declaration **shall** be ignored as a whole. An unknown key **shall** raise `W770`
and be otherwise ignored.

**Acceptance criteria:** a well-formed table produces 0 findings; each D1 defect produces exactly
one `W770` naming it; an element of an ignored type raises `E005`; a model with no `[types]` table
produces the same findings as before this change.
