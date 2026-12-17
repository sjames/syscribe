---
type: Requirement
id: REQ-TRS-FMT-001
name: "A valued feature with no type is typed by its value"
status: draft
reqDomain: software
reqClass: system
tags:
  - format
  - schema
---

A `features:` entry or an `Attribute` element that has a `value:` and neither a `typedBy:` nor a
`type:` naming a definition or scalar type shall be typed by its value:

1. with a `unit:`, `ScalarValues::Real`;
2. otherwise by the YAML literal: an integer `ScalarValues::Integer`, a decimal or exponent
   number `ScalarValues::Real`, `true`/`false` `ScalarValues::Boolean`.

A string value stays untyped: the format cannot tell an expression (`mass + 2`) from a string
literal. A `type: Attribute` with no `typedBy:` is inferred the same way. The inferred type shall be shown by `show` and emitted by `export-sysml`, and shall
not be written back to the file.

## Rationale

`ADR-SYS-FMT-001` point 1 (GH #559). Agents write a valued attribute as `{name, value, unit}`
and nothing else; the format gave it no type, so tools and readers each guessed.
