---
type: Requirement
id: REQ-TRS-SCHEMA-003
name: "Unrecognized keys inside a features: entry raise a warning"
status: draft
reqDomain: software
reqClass: system
tags:
  - schema
  - validation
---

The unrecognised-field warning `W047` of REQ-TRS-SCHEMA-001 shall also cover the keys of
every entry of an element's `features:` list, nested `features:` lists included. A key that
is not a recognised inline-feature field (§3.6.1 and the extensions the format defines for a
`features:` entry) shall raise `W047` on the element's file, naming the key and the entry by
its path (`outer.inner`).

When the key is a recognised field of an element but not of a `features:` entry (for example
`connections`), the message shall say that it belongs at the top level of the owning element
or in the usage's own file, so that an author or agent can move it.

A `Configuration`'s `features:` map is a feature selection, not a list of inline features, and
is not checked. The warning stays advisory and gateable with `--deny W047`, as in
REQ-TRS-SCHEMA-001.

## Rationale

`W047` covered only top-level keys, so content written inside a `features:` entry under a
wrong or misspelled key was dropped with no finding. The authoring benchmark (GH #552) showed
the cost: an agent nested a `connections:` list inside a feature entry, `validate` was clean,
and the connection was lost while the agent believed its model complete. Agents rely on
`validate` as their feedback loop, so a silent drop is worse than an error.
