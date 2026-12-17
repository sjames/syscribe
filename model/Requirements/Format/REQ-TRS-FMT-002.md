---
type: Requirement
id: REQ-TRS-FMT-002
name: "A bare unit symbol is checked against the unit table, with project units in [units]"
status: draft
reqDomain: software
reqClass: system
tags:
  - format
  - units
---

A `unit:` on a `features:` entry, an `Attribute` or a parameter shall be checked against the
built-in unit table whether it is written qualified (`SI::kg`) or bare (`kg`); both spellings
name the same unit. Compound units built from table units with `*`, `/` and `^` are known.

A project may declare additional unit symbols in a `[units]` table of `.syscribe.toml`
(`<symbol> = "<description>"`); those are known too. A unit that is neither in the table nor
declared is warning `W057`, as an unknown `SI::` unit already is, naming the nearest known unit
when one is close.

## Rationale

`ADR-SYS-FMT-001` point 4 (GH #562). Free-text units are easier to write than SysML v2 library
units, but a typo or an unknown unit passed silently; `W057` judged only the `SI::` form.
