---
type: Requirement
id: REQ-TRS-FMT-002
name: "A bare unit that is a near miss of a known unit is W057; project units are declared in [units]"
status: draft
reqDomain: software
reqClass: system
tags:
  - format
  - units
---

A `unit:` on a `features:` entry, a parameter or an `Attribute` element shall be judged against the
built-in unit table whether it is written qualified (`SI::kg`) or bare (`kg`); both spellings name
the same unit, and a compound unit (`W/(m*K)`, `kbit/s`, `kg*m/s^2`) is known when each of its
terms is.

A bare unit that is not known shall be warning `W057` when it is a near miss of a known unit (a
likely typo, such as `kgg` or `ma`), naming the nearest known unit. Any other unknown bare unit
stays permissive (REQ-TRS-LIB-002: domain units such as `USD` or `percent` are accepted). An
unknown `SI::` member stays `W057` as before.

A project may declare additional unit symbols in a `[units]` table of `.syscribe.toml`
(`<symbol> = "<description>"`); those are known, which also silences a near miss that is a real
project unit.

## Rationale

`ADR-SYS-FMT-001` point 4 (GH #562). A typo in a unit passed silently because only the `SI::`
form was judged. Flagging every unknown bare unit would contradict REQ-TRS-LIB-002, which keeps
domain units permissive, so only near misses are flagged.
