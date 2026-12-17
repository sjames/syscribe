---
type: Requirement
id: REQ-TRS-SYSMLV2-106
name: "Directed SysML v2 item and part usages inside an action are its parameters"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-007]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - behavior
---

A directed `item` or `part` usage (`in item fuel : Fuel;`, `out part tanks : Tank[2];`,
`inout item spare : Fuel;`) in the body of an `action def` or `action` shall be one of that
action's `parameters:` entries, and one in the body of a sub-action (`action pump { in item x :
Fuel; }`) one of the `parameters:` of its `subActions:` entry, exactly as `REQ-TRS-SYSMLV2-103`
reads a directed attribute: `{name, typedBy, direction}`, plus `multiplicity` when written and
`value` for a binding. Such a usage is no longer a child element of the action. An undirected
`item`/`part` usage in an action body stays a child element.

Such a parameter keeps its usage kind as `type: Item` or `type: Part` on the entry, as `type:` names
the usage kind of a `features:` entry (`ADR-SYS-FMT-001` point 3); a directed attribute or
keyword-less parameter (`in x : T;`) carries no `type:`. The SysML v2 export shall write an entry
with `type: Item` or `type: Part` as `<direction> item <name> ...;` or `<direction> part <name>
...;`, for an action's own `parameters:` and for those of a `subActions:` entry, so ingest → export
→ ingest gives back the same entries (GitHub #569).

Left over after GitHub #557 (GitHub #568).
