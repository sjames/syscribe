---
type: Requirement
id: REQ-TRS-USERTYPE-006
name: "An unknown type: shall raise E005 listing the declared types, and a declared type shall be listed by a types command, MCP element_types, help and the agent instructions"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-USERTYPE-000]
breakdownAdr: ADR-SYS-USERTYPE-001
tags:
  - user-types
---

- `E005` **shall** list the declared type names, or state that none are declared and name the
  `[types.<Name>]` table that declares one.
- A `types [--json]` command and a read-only MCP `element_types` tool **shall** print each declared
  type with its description, identity, statuses, fields (type, unit, values, required, default)
  and admissible links, and every ignored declaration with its `W770` reason.
- `help <Type>`, `help --search <word>` and `help tasks` **shall** include declared types when a
  model root is given.
- `--agent-instructions` given a model root **shall** append a `## Project element types`
  section listing each declared type, and the authoring prompt **shall** tell the agent to run
  `types` before authoring and to use only a listed type.
- The generated model guide's ids table **shall** list each id-identified declared type and its
  `next-id` command.

**Acceptance criteria:** `type: Habbit` raises `E005` naming `Habit, Person, Possession`; `types --json`
is valid JSON with one object per declared type; `--agent-instructions -m <life model>` contains
the section with 3 types; the section is absent for a model with no `[types]` table.
