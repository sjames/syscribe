---
type: PlanningItem
id: PI-SYSMLV2-READ-001
name: "The SysML v2 reader drops redefinition shorthand, keyword-less directed features, and action parameters and flows"
status: todo
itemType: bug
extRef: ["GH:555", "GH:556", "GH:557", "GH:558"]
achieves: [REQ-TRS-SYSMLV2-048, REQ-TRS-SYSMLV2-030]
tags:
  - sysmlv2
  - benchmark
---

Found by the benchmark's SysML v2 control arm (`PI-BENCH-006`). The upstream SysML v2 of the five EPL tasks, read through `sysmlSubmodel:` and scored against the references they were ported from, scores 0.65 to 0.86 (`bench/sysml_ceiling.py`). Probing with syscribe 0.66.0 shows what is lost:

1. **Redefinition shorthand.** (GitHub #555) In `part def Car :> Base { attribute :>> mass = 1000 [kg]; part :>> engine { ... } attribute redefines extra = 5; }`, and in the upstream `redefines mass = 1000 [kg];` and `part redefines engine { ... }`, the usage takes its name from the feature it redefines. The `:>>` forms produce no element and no finding; the `redefines` keyword form is a parse error (`W541`) and is skipped. `REQ-TRS-SYSMLV2-048` asks for `redefines:` on these usages.
2. **Directed features without a keyword.** (GitHub #556) `port def P { out cmd : Cmd; }` (upstream Flashlight and Vehicle examples) produces no feature. `W543` counts it as a "directed parameter". `in attribute ack : Cmd;` is read, but without `direction: in`.
3. **Action parameters and flows.** (GitHub #557) In `action a { out x : Cmd; }` the parameter is dropped; `flow f from a.x to b.x;`, `succession flow ...` and `flow of T from ... to ...` inside an action or an interface def produce no `flowConnections:` entry. Three such flows give one `W543 … flow x1`.
4. **`perform action n :> T;`** (GitHub #558) on a part def becomes `performs: [{name: n}]`, losing `:> T`.

The fix is in the SysML v2 mapper; each case needs its expected native shape (spec §8) and a regression test. The benchmark re-runs `bench/sysml_ceiling.py` afterwards, and the SysML arm is re-scored with `run.py --rescore`.
