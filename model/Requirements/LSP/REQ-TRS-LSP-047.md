---
type: Requirement
id: REQ-TRS-LSP-047
name: "Workspace symbols carry the package as containerName, a kind per element type, and the id in the name"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - lsp
  - editor
---

The server shall answer `workspace/symbol` with symbols an editor can group and filter sensibly.

## Behavior

1. {#container} `containerName` is the qualified name of the element's package (its qualified name
   without the last segment); an element at the model root has none. Peer elements keep their
   display name as the container (`REQ-TRS-REPO-011`).
2. {#kind} `kind` follows the element type: packages `Package`; `Namespace` and `FeatureModel`
   `Namespace`; `Requirement`, `RequirementDef` and the goals `Interface` (a contract the design
   meets); `TestCase` `Method`; `TestPlan` `Module`; `ADR` and `Document` `String`; `PlanningItem` and
   `ReviewRecord` `Event`; `FeatureDef` `Boolean`; `Configuration` `Struct`; `Baseline` `Constant`;
   `StateDef` `Enum` and `State` `EnumMember`; `ActionDef`, `Action` and `CalculationDef`/`Calculation`
   `Function`; `AttributeDef` and `Attribute` `Property`; `Diagram`, `View` and `ViewDef` `File`; any
   other definition (`…Def`) `Class`; anything else `Object`. The same kinds are used by the outline
   and by the hierarchy items.
3. {#name} For an id-identified type whose label differs from its id, the symbol's name is
   `<id> <label>`, so an editor that filters the results by name keeps a match on the id. Every
   other name is unchanged.
