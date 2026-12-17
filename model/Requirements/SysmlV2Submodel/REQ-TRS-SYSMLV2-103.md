---
type: Requirement
id: REQ-TRS-SYSMLV2-103
name: "SysML v2 action parameters, sub-action parameters and flows inside actions and interface defs are ingested"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-007]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - behavior
  - flows
---

1. **Parameters.** The directed parameters an `action def` or `action` declares in its own body
   (`in x : T;`, `out y : T;`, `in attribute z : T;`) shall be its `parameters:` entries, and those
   a sub-action declares (`action a { out x : Cmd; }`) shall be the `parameters:` of its
   `subActions:` entry. Each entry is `{name, typedBy, direction}` (§8.7.2), plus `multiplicity`
   when written and `value` (the expression text) for a binding such as `in x = 3;`.
2. **Flows.** Every `flow`, `message` and `succession flow` with endpoints inside an `action def`,
   an `action` or an `interface def` (including `flow of T from a.x to b.x;`) shall be a
   `flowConnections:` entry of that element, shaped as §8.6.2: `name` when declared, `from` and
   `to` as the dotted chains written (`a.x`, `p.cmd`), `kind` (`streaming`, `message`,
   `succession`) and `item` for `flow of T`. A `succession flow` between two steps also adds a
   `successionConnections:` entry `{after: <from step>, before: <to step>}`.
3. **Nothing vanishes.** A flow inside an action or an interface def that cannot be read (one with
   no endpoints, such as `flow f : FlowDef;`) shall be counted in the file's `W543` as `flow`,
   once per flow.

Found by the benchmark's SysML v2 control arm (GitHub #557, `PI-SYSMLV2-READ-001`).
