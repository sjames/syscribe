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

1. {#show} **`show`.** Without `--config`, a bound value is followed by its parameter's window (`{{Features::P.x}} A [load..runtime]`) and a gate feature that declares a window by it (`not Features::T [load..runtime]`). With `--config`, an open value is marked with its source and what is still open (`40 A (default; open, load..runtime)`, `20 Hz (initial; open at runtime)`; `initial` for a value a `runtime`-stage Configuration set, `unbound` for none), an undecided gate with `(undecided)` and a decided gate that an open feature can still change with `(open)`.
2. {#json} **JSON.** `show --json --config` and MCP `get_element` with `config` carry an optional `entryBindings` list, one `{path, binding}` per variant-dependent entry (gated or bound), absent entries included: `binding` is `open`, `presence`, the value's `parameter`, `source`, `stage` and `decidedBy`, and `dependsOn` (item, kind, window, state, open). Only open entries are marked in the text (owner decision 1); the JSON carries every binding. `show --json` (with or without `--config`) is a published contract with a `schemaVersion`: its JSON Schema is `crates/syscribe/schemas/show.schema.json`, printed by `syscribe schema show` and listed in `docs/releases/json-contract.md`.
3. {#refs} **`refs`.** `refs Elem.attr` prints the bound parameter's window and, with `--config`, the same mark as `show`.
4. {#feature} **`feature <F>`.** Consumers are listed per entry path (`Design::Drone.telemRate`); `--json` keeps `parameterConsumers` (elements) and adds `parameterConsumerEntries`.
5. {#contract} **Contract.** In the generator request, a parameter's `consumedBy` keeps element qualified names and an optional `consumedByEntries` lists the bound entries (`Elem.path`; an `Attribute`/`AttributeDef` bound by its own value by its qualified name); each `features[]` item gains an optional `gates` list of the entries whose gate names it (owner decisions 2 and 3). Both are omitted when empty, so the `contractHash` of a model with no bound or gated entry does not change. `params export` stays values-only.

**Acceptance criteria:**
- At a `compile` Configuration an entry bound to a `load..runtime` parameter with a default shows its value marked as a default and open; at the `load` Configuration that binds it, it shows no mark.
- A model with no binding windows produces the same `show` output as before.
- The generator request of a model with no bound or gated entry has the same `contractHash` as before.
