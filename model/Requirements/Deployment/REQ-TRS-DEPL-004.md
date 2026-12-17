---
type: Requirement
id: REQ-TRS-DEPL-004
name: "Every software component is deployed somewhere"
status: draft
reqDomain: software
reqClass: system
tags:
  - deployment
---

When a model declares deployment nodes, a software component that is deployed on none of them shall be reported (GH #567, the first check of #370 item 3).

## Behavior

- The check runs only when at least one `PartDef`/`Part` declares a `deploymentKind`; a model with no deployment nodes raises nothing.
- A component is a `PartDef`/`Part` with `domain: software` and no `deploymentKind`.
- A component is deployed when it, a part that contains it, or a part it contains is allocated (`allocatedTo:`, `allocatedFrom:` or an `Allocation`) to a deployment node; containment is through `features:` (typedBy) and child `Part` elements, followed transitively. So a firmware image allocated to a SoC deploys every task it contains.
- A component that is not deployed is `W734`, naming it. Allocation to a part with no `deploymentKind` does not count.
- A component allocated to two nodes without `replicated: true` (`E732`) and a host of lower integrity than its component (`E733`) stay as `REQ-TRS-DEPL-002`/`-003` specify.
