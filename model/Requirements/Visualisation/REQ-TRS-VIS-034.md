---
type: Requirement
id: REQ-TRS-VIS-034
name: "A derived Class diagram draws data types with associations, end multiplicities, attribute, literal and operation compartments"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-VIS-000]
breakdownAdr: Decisions::VisualisationADR
tags:
  - visualisation
  - class
  - data-types
---

A `Diagram` with `diagramKind: Class` and a `subject:` shall be derived from the model as a class and data diagram: each `PartDef`, `ItemDef`, `AttributeDef`, `EnumerationDef`, `PortDef` and `InterfaceDef` a class with an attribute compartment, an operation compartment and, for an enumeration, its literals; specialisation, composition, aggregation and association drawn between them with the multiplicity of each end (GH #366 item 1, #363 item 4). Everything is read from fields the format already has; nothing new is stored.

## Behavior

- **Subjects.** A `Package`/`LibraryPackage`/`Namespace` subject draws the class-kind definitions that are its direct members, and an `include:` entry may add a definition elsewhere by a name relative to the subject, a qualified name or an id. A definition subject of a class kind draws itself and the class-kind definitions directly under it. Any other subject is `W418` and the diagram is empty. `include:`/`exclude:` filter the classes and the `ConnectionDef`s (`W417` for an entry naming none).
- **External classes.** The types of the composite and referential part and item usages of a drawn class are drawn too, `depth:` levels deep (default 1), marked `external`, as in the BDD.
- **Specialisation.** `supertype:` between two drawn classes is an inheritance edge. An `AttributeDef` (a typedef) whose supertype is not drawn shows it as a first line `:> Base`.
- **Composition.** A part or item usage (an inline feature or a child `Part`/`Item` element) with no `direction:`, typed by a drawn class, is a composition edge from its owner, labelled with the usage's name; the owner end reads `1` and the part end the usage's multiplicity (default `1`).
- **Aggregation.** The same usage when it is referential — `isReference: true` or `isComposite: false`, or owned by a `PortDef`, `InterfaceDef`, `AttributeDef` or `EnumerationDef`, whose features are referential in SysML v2 — is an aggregation edge (hollow diamond, SysML v2 non-composite feature membership) whose owner end shows nothing.
- **Association.** A `ConnectionDef` whose first two `ends:` are typed by drawn classes is an association edge between them, labelled with its name, each end showing that end's `multiplicity:` (default `1`). A `ConnectionDef` is not itself a class.
- **Attribute compartment.** Attributes, directed (flow) features and ports, and part and item usages whose type is not drawn, one line each in declaration order (inline features, then child usage elements): an attribute `name: Type[m] [unit] = value {range}`, where `[m]` appears when the multiplicity is not `1`, the unit is the usage's `unit:`, else the effective `unit:` of its `AttributeDef` type, `= value` its `value:`, and `{range}` the effective `range:` of its `AttributeDef` type as written (`{pattern: …}` for a `pattern:`); a directed feature `in name: Type[m]`; a port `port name: Type`; an undrawn part `part name: Type[m]` (`item`, and `ref ` before either when referential). An `AttributeDef` adds its own `unit:`, `range:`, `pattern:` and `default:` as `key: value` lines.
- **Enumeration literals.** An `EnumerationDef`'s compartment lists its `values:`, `name` or `name = value [unit]`.
- **Operation compartment.** A second compartment lists the `operations:` of the class, `name(p: Type[m], out q: Type): Return`, with ` {query}` for `isQuery: true` and ` {async}` for `isAsync: true`; a parameter's direction is written when it is not `in`.
- **Ids.** A class is `derived_shape_id(<qualified name>)`; its compartments `<id>-compartment` and `<id>-operations`; edges `e-<kind>-<source>-<target>[-<usage or connection name>]`, so `layout:` pins survive regeneration.
- **Ends.** The IR carries the text at each end of an edge in `edgeEnds` (by edge id) and the sprotty model as the edge's `sourceEnd`/`targetEnd`; the static SVG and the browser editor write it beside the end of the route with the same geometry (`vis::shape::end_label`).
- **Exports.** PlantUML writes `class`/`enum` blocks with `{field}` and `{method}` members and `owner "1" *-- "0..*" Part : name`, `o--`, `--` and `<|--` edges; Mermaid a `classDiagram` with the same cardinalities.
- The BDD of the same subject is unchanged.
