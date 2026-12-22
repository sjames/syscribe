---
type: Requirement
id: REQ-TRS-BT-044
name: "show, refs, feature and MCP get_element report the binding an entry derives"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BT-000]
breakdownAdr: ADR-SYS-BT-002
tags:
  - variability
  - binding-time
---

Syscribe shall report, for each variant-dependent entry, the binding derived by [[REQ-TRS-BT-042]] (`ADR-SYS-BT-002` decision 4).

1. {#show} **`show`.** Without `--config`, a bound value is written with its parameter's window (`bound to Features::P.x [load..runtime]`) and a gate feature that declares a window is followed by it. With `--config`, an open value is marked with its source and window and an undecided gate with `(undecided)`.
2. {#json} **JSON.** `show --json --config` and MCP `get_element` with `config` carry an optional `binding` object per variant-dependent entry: `open`, `presence`, the value's `source` and `stage`, and `dependsOn` (item, window, state, open).
3. {#refs} **`refs`.** `refs Elem.attr` prints the bound parameter's window and, with `--config`, the same mark as `show`.
4. {#feature} **`feature <F>`.** Consumers are listed per entry path (`Design::Drone.telemRate`).

**Acceptance criteria:**
- At a `compile` Configuration an entry bound to a `load..runtime` parameter with a default shows its value marked as a default and open; at the `load` Configuration that binds it, it shows no mark.
- A model with no binding windows produces the same `show` output as before.
