---
type: Requirement
id: REQ-TRS-VIS-035
name: "A derived BDD or IBD draws ports that are child elements, connection ends given as qualified names, and types named relative to their package"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-VIS-000]
breakdownAdr: Decisions::VisualisationADR
tags:
  - diagram
  - visualisation
  - ibd
  - bdd
  - sysmlv2
---

The derived `BDD` (REQ-TRS-VIS-004) and `IBD` (REQ-TRS-VIS-005) shall draw the same picture for a model
whichever of the forms the format allows it is written in, a `sysmlSubmodel: true` package included:

1. {#ports} A port of a definition or usage shall be drawn when it is a child `Port` element as well as when it
   is an inline `features:` entry: as a port node with its `direction` in an IBD, and as a `port` line of the
   block's compartment in a BDD. When both forms declare a port of one name, the inline entry shall be the one
   drawn.
2. {#ends} An IBD shall draw a connection whose end is the full qualified name of a port under the element that
   owns the connection (`S::Sys::s::out1`), as it draws one whose end is a chain relative to that element
   (`s.out1`).
3. {#types} The `typedBy:` of a part usage or an inline feature and the `supertype:` of a block shall be resolved
   in the namespaces that enclose the element, innermost first, before any model-wide lookup by name, as
   `validate` resolves them. An element of another kind that shares the basic name elsewhere in the model, such
   as a `FeatureDef`, shall not keep the definition out of the diagram.

## Rationale

GH #650 and GH #651. SysML v2 ingestion produces ports as child `Port` elements, connection ends as qualified
names and `typedBy:` as the relative name written in the text. The generators read only inline port features,
relative chains and a model-wide name lookup, so the IBD of a submodel had no ports and no connections, its BDD
no port compartments, and a BDD lost a part whose type shared its name with a feature. No finding was raised, so
the picture looked complete. `validate`, `show` and `connectivity` already read all three forms.
