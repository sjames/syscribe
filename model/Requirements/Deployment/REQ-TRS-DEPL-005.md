---
type: Requirement
id: REQ-TRS-DEPL-005
name: "A derived Deployment diagram draws the nodes and what runs on them"
status: draft
reqDomain: software
reqClass: system
tags:
  - deployment
  - visualisation
---

A `Diagram` with `diagramKind: Deployment` and a `subject:` shall be derived from the model: the deployment nodes nested in one another, and the components allocated to each node drawn inside it (GH #567, #370 item 2).

## Behavior

- The subject is a `Package`/`LibraryPackage`/`Namespace` (every deployment node under it that no other node contains is a root) or a `PartDef`/`Part` that declares a `deploymentKind` (that node). Any other subject, or a package with no node under it, is `W418` and the diagram is empty.
- Each node is a `Block` labelled with its name (a contained node: `usage : Definition`) and its `deploymentKind` as the stereotype; a node's declared `asilLevel`/`silLevel` is its mark value.
- A node contains, as child shapes, the nodes it contains through `features:` (typedBy) and child `Part` elements, recursively, and the components allocated to it in any §12.9 form (`Allocation` element, `allocatedTo:`, legacy `allocatedFrom:`), resolved the way `E732`/`E733` and the budget roll-up resolve them. Allocation to a child `Part` element or to its definition both count.
- A component shows its `asilLevel`/`silLevel` as its mark value and a `replicated` badge when `replicated: true`; the parts it contains through `features:` are listed in a compartment (`name : Type`).
- A component allocated to several nodes is drawn inside each of them. A component allocated to no node is not drawn (`W734` reports it).
- Shape ids are deterministic: `s-` and the node's usage path (`Hw::Soc::core0`), and for a component the node path followed by the component's qualified name, so `layout:` pins survive regeneration. `include:`/`exclude:` filter the components (`W417` for an entry naming none).
- PlantUML export draws nodes as `node` and components as `component`, nested; Mermaid export draws a flowchart with a `subgraph` per node.
