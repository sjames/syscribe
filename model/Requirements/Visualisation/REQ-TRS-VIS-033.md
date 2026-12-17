---
type: Requirement
id: REQ-TRS-VIS-033
name: "A derived Component diagram draws provided interfaces as lollipops and required ones as sockets"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-VIS-000]
breakdownAdr: Decisions::VisualisationADR
tags:
  - visualisation
  - component
---

A `Diagram` with `diagramKind: Component` and a `subject:` shall be derived from the model: each part a component box, each port typed by a `PortDef` or `InterfaceDef` drawn as the interface the part provides (a lollipop) or requires (a socket), and each connection between them labelled with the interface name (GH #367, #363 item 5). Whether a port is provided or required is derived from conjugation alone; nothing new is stored.

## Behavior

- **Provided or required.** A port whose `typedBy:` resolves (after a leading `~`) to a `PortDef` or an `InterfaceDef` is an interface port. It is *required* when it is conjugated — `isConjugated: true`, a `~` type (`typedBy: "~Pkg::DrivePort"`), or a type that is a `PortDef` declaring `conjugates:`. Otherwise it is *provided*, whatever its `direction:` (`in`, `out`, `inout` or none): direction never decides it (PI-SEQ-365#Q5). This is the rule a derived Sequence diagram and the arch rules use to find the part that provides an operation (`REQ-TRS-SEQ-003`, `REQ-TRS-ARCH-009`), from one shared implementation. A conjugate `PortDef` (`conjugates: X`) stands for the interface `X`, and conjugating it again (`isConjugated`/`~` on a port typed by it) gives back the provided side.
- **Interface.** The interface of a port is its type, or for a conjugate `PortDef` the `PortDef` it conjugates; a lollipop and a socket of the same interface match.
- **Ports without an interface type** (untyped, or typed by anything else) are drawn as plain ports, as in the IBD, and take no part in matching.
- **Subjects.** A `PartDef`/`Part` subject is a boundary holding its own ports and a component per owned part usage (inline `features:` typed by a definition, child `Part` elements), each carrying its usage's and its definition's ports (inline port features and child `Port` elements); the edges are the subject's `connections:`, `flowConnections:` and `bindingConnections:`, resolved as the IBD resolves them. A `Package`/`LibraryPackage`/`Namespace` subject draws a component for every `PartDef` under it that has an interface port; an edge joins two drawn ports when a part definition in the model connects usages typed by those components (`from: a.p, to: b.q`). Any other subject, or a package with no such `PartDef`, is `W418` and the diagram is empty.
- **Grouping.** A package subject frames its components by their owning package; `groupBy: domain` frames them by `domain:` instead, and `groupBy: package` on a part subject frames its parts by the package of their definition. Any other `groupBy:` is `W420`.
- **Drawing.** An interface port is a `Port` node with the stereotype `provided` or `required`, its interface's name as its only line, and, unless its `side:` says otherwise, the east side when provided and the west side when required. An edge that touches an interface port is labelled with that interface's name.
- **Unmatched socket.** A socket that no edge reaches and whose interface no lollipop on the diagram provides is `W422` (a warning on the `Diagram`), naming the port and the interface.
- The IBD of the same subject is unchanged.
- Shape ids are deterministic (`s-` and the usage path, as in the IBD; a package subject's component is `s-` and the definition's qualified name), so `layout:` pins survive regeneration. `include:`/`exclude:` filter the components (`W417` for an entry naming none).
- PlantUML export draws components as `component`, a lollipop as `()` attached to its component and a socket joined to a lollipop as `-(` labelled with the interface; Mermaid export draws a flowchart with a lollipop as a circle and a socket as an open flag shape.
- The static SVG export and the browser editor draw a lollipop as a circle on a stem and a socket as a half circle on a stem, the stem toward the component.
