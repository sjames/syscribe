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
2. otherwise by the literal: an integer literal `ScalarValues::Integer`, a decimal or exponent literal `ScalarValues::Real`, `true`/`false` `ScalarValues::Boolean`, a quoted string `ScalarValues::String`.

A value that is an expression (a string that is not a literal, such as `mass + 2`) stays
untyped. The inferred type shall be shown by `show` and emitted by `export-sysml`, and shall
not be written back to the file.

## Rationale

`ADR-SYS-FMT-001` point 1 (GH #559). Agents write a valued attribute as `{name, value, unit}`
and nothing else; the format gave it no type, so tools and readers each guessed.
