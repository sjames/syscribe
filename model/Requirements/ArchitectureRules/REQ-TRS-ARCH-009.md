---
type: Requirement
id: REQ-TRS-ARCH-009
name: "performs and operation calls are dependency sources"
status: draft
reqDomain: software
reqClass: system
tags:
  - architecture-rules
---

A part that performs another component's action, or calls an operation another component provides, shall depend on that component when a rule asks for it (GH #566, #369).

## Behavior

- `via:` accepts `performs` and `operations` besides `connections`, `typedBy` and `allocations`. Both are opt-in: a rule without `via:` uses `connections`, `typedBy` and `allocations`, as before.
- `performs`: a component `P` depends on a component `C` when a `performs:` entry of `P` names (as the string shorthand, `typedBy:` or `subsets:`) an action owned by `C`, or an action whose `typedBy:`/`subsets:` names an action definition owned by `C`. A component owns what lies under its qualified name; the owner is the nearest such component.
- `operations`: a component `P` depends on a component `C` when an action `P` performs (as above, including the actions its `PerformAction` steps name, transitively) has a `SendAction`/`PerformAction` step with `operation: <owner>::<name>` (REQ-TRS-OPCALL-001) and `C` provides that owner: `C` is the owner, or `C` has a port that is not conjugated typed by it (an inline `features:` port or a child `Port`). Conjugation alone decides (PI-SEQ-365#Q5): a port written `~T`, with `isConjugated: true`, or typed by a conjugate `PortDef` (`conjugates: T`) requires `T`, a conjugate `PortDef` conjugated again provides `T`, and `direction:` never decides it — the rule the Component diagram (`REQ-TRS-VIS-033`) uses too.
- A dependency of `P` on itself, on its own definition (a `Part`'s `typedBy:`) or on a component it contains is not an edge.
