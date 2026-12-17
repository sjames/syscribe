# Diagrams

`FORMAT · DIAGRAMS`

Diagrams are `type: Diagram` elements. The `diagramKind:` field selects the rendering path.

## Diagram kinds

| `diagramKind` | Rendering | Description |
|---|---|---|
| `BDD` | SVG (server / PlantUML) | Block Definition Diagram — part/item type hierarchy and compositions |
| `IBD` | SVG (server / PlantUML) | Internal Block Diagram — part usages, ports, and connections within a block |
| `StateMachine` | SVG (server / PlantUML) | State machine — states, transitions, and guards |
| `Action` | SVG (server / Mermaid) | Action diagram — action steps, fork/join/decision/merge control nodes, successions and flows |
| `FeatureModel` | SVG (server / Mermaid / PlantUML) | Feature diagram in FODA notation — the feature tree with mandatory/optional marks, XOR and OR groups and `requires`/`excludes` constraints; derived from `FeatureDef`s |
| `Requirement` | SVG (server / PlantUML) | Requirement diagram — requirements, derivation, and verification links |
| `Sequence` | SVG (PlantUML) | Sequence diagram — lifelines, messages, asynchronous calls, returns, fragments |
| `Deployment` | SVG (server / Mermaid / PlantUML) | Deployment diagram — deployment nodes (SoC, core, partition, container, process, thread) nested by composition, with the components allocated to each drawn inside it; derived only |
| `Component` | SVG (server / Mermaid / PlantUML) | Component diagram — parts as components; a port typed by a `PortDef`/`InterfaceDef` is a lollipop when the part provides the interface and a socket when it requires it (conjugated; `direction` never decides); connections labelled with the interface; derived only |
| `Class` | SVG (server / Mermaid / PlantUML) | Class and data diagram — part, item, attribute, enumeration, port and interface definitions as classes with attribute (`name: Type [unit] {range}`), literal and operation compartments; specialisation, composition, aggregation (`isReference`) and association (`ConnectionDef`) with the multiplicity at each end; derived only |
| `Mermaid` | Mermaid.js (client) | Any diagram expressible in Mermaid graph syntax |

## Structured diagrams (BDD, IBD, StateMachine, Action, Requirement, Sequence)

These diagrams carry their content in YAML frontmatter, from one of two sources. A `BDD`, `IBD`, `StateMachine`, `Action`, `Sequence`, `Requirement` or `Allocation` diagram with a `subject:` and no `shapes:` is **derived** from the model (next section) — the preferred form for those kinds. A diagram with a `shapes:` block is **manifest**-sourced: the hand-listed alternative, where the author enumerates the `shapes`, `edges`, and optional `layout` pins, and the only form for kinds that have no generator yet. The presence of `shapes:` selects the source; there is no mode field.

### `shapes:` — mapping of shape-id to descriptor

```yaml
shapes:
  s-uavsystem: {ref: "UAV::UAVSystem", kind: PartDef}
  s-avionics:  {ref: "UAV::Avionics::AvionicsBay", kind: PartDef}
  s-fc:        {ref: "UAV::Avionics::FlightController", kind: Part, parent: s-avionics}
```

Each shape descriptor:

| Sub-field | Description |
|---|---|
| `ref` | Qualified name of the model element this shape represents; validated by W402 |
| `kind` | Rendering hint: `PartDef`, `Part`, `Port`, `boundary`, `state`, `initial`, `Requirement`, etc. |
| `parent` | Shape-id of the enclosing boundary shape (for IBD nesting) |

Sub-feature refs (e.g. `UAV::Avionics::FlightController::powerIn`) do not resolve as top-level elements — W402 suppresses the warning for these.

### `edges:` — mapping of edge-id to descriptor

```yaml
edges:
  e-comp:  {source: s-uavsystem, target: s-avionics, kind: composition}
  e-power: {source: s-fc-power,  target: s-imu,      kind: flowConnection}
```

Each edge descriptor:

| Sub-field | Description |
|---|---|
| `source` | Shape-id of the source end; validated by W403 |
| `target` | Shape-id of the target end; validated by W403 |
| `kind` | `composition`, `flowConnection`, `derivedFrom`, `verifies`, `allocatedTo`, `transition` |
| `ref` | Optional: model element this edge represents (e.g. a feature or connection usage) |

### `layout:` — pixel coordinates

```yaml
layout:
  s-uavsystem: {x: 20,  y: 20,  w: 200, h: 56}
  s-avionics:  {x: 20,  y: 140, w: 200, h: 56}
```

`layout:` is optional. It holds pinned positions: a manifest diagram without it is laid out automatically (ELK) on export, and a `layout:` block only pins the shapes it names, leaving the rest to the auto-layout.

## Derived diagrams (BDD, IBD, StateMachine, Action, Sequence, Requirement, Allocation, FeatureModel, Deployment, Component, Class)

A `FeatureModel` diagram takes a `FeatureDef`, a `FeatureModel` sheet or a package of features as its `subject:` and draws the feature tree in FODA notation (spec §8.16.8.9); the same graph is the browser's `/features` page. A `BDD`, `IBD`, `StateMachine`, `Action` or `Sequence` diagram needs no manifest at all. Declare the kind
and the subject, and the generator reads the content from the model every time the diagram is
built:

```yaml
---
type: Diagram
name: PowerSystemDerivedIBD
diagramKind: IBD
subject: UAV::Power::PowerSystem
---
```

Adding a part, a port or a `supertype:` to the model changes the picture; nothing in the
diagram file needs editing. The demo model ships one of each: `Diagrams::UAVSystemDerivedBDD`
(subject: the `UAV` package) and `Diagrams::PowerSystemDerivedIBD` (subject:
`UAV::Power::PowerSystem`; compare the hand-listed `Diagrams::PowerSystemIBD`, the same view
as a manifest).

### What the generator draws

**BDD** — subject: a `Package`, `PartDef` or `ItemDef`.

- One block per `PartDef`, `ItemDef`, `PortDef`, `InterfaceDef` or `ConnectionDef` that is a
  direct member of the subject package (for a definition subject: the definition itself plus
  its direct sub-definitions). Actions, states and requirements never appear.
- A compartment listing the block's attribute features (`mass : Real [kg]`) and ports
  (`port powerOut : PowerPort (out)`).
- `inheritance` edges from `supertype:`; `composition` edges from part usages (inline
  `features:` typed by a definition, and child `Part`/`Item` elements), labelled with the usage
  name and a non-1 multiplicity (`motor [2]`); an `association` edge for a `ConnectionDef`
  whose two end types are blocks on the diagram.
- An edge is drawn only when both of its ends are on the diagram.

**IBD** — subject: a `PartDef` or `Part`.

- A boundary for the subject with its own ports (a `Part` subject also shows its definition's
  ports).
- One block per owned part usage — inline `features:` typed by a `PartDef`, or child `Part`
  elements — labelled `name : Type [mult]`, with ports from the usage's own features and from
  its definition, each carrying its `direction`.
- Edges from the subject's `connections:` (connection), `flowConnections:` (flow),
  `bindingConnections:` (binding) and `successionConnections:` (succession). Endpoints are the
  usual dotted chains: `engine.powerOut` is port `powerOut` of usage `engine`; a single segment
  is a usage or a boundary port. A chain that reaches nothing draws no edge — the generator
  never invents a port.

**StateMachine** — subject: a `StateDef` (or a `State`/`ExhibitState` usage, which reads the
`StateDef` it is typed by). Demo: `Diagrams::FlightStatesDerivedSM`.

- One rounded state per `subStates:` entry, with `entry / …`, `do / …` and `exit / …`
  compartment lines from `entryAction`/`doAction`/`exitAction`. A substate typed by a `StateDef`
  with its own `subStates:` becomes a container holding that machine's states, one level deep.
- An initial pseudostate per region with a transition to each `isInitial: true` state, and a
  final node every `isFinal: true` state transitions to.
- One transition edge per transition in either placement (nested under its source substate, or
  top-level with `source:`; the deprecated `from`/`to`/`trigger` keys are read like the
  canonical ones), labelled `accept [guard] / effect` with the absent parts omitted — the
  payload's last segment (or `after …`/`when …`/`at …` for a time or change trigger), the guard
  in brackets, the effect's name or type. A transition whose endpoint is not on the diagram draws
  nothing (that is W929's job).

**Action** — subject: an `ActionDef` (or an `Action` usage, which reads its definition). A new
`diagramKind: Action` (spec §8.16.8.8). Demo: `Diagrams::MissionExecutionDerivedAction`.

- One rounded step per `subActions:` entry, stereotyped by its kind (`perform`, `send`,
  `accept`, `assign`, `terminate`, or plain `action`), with a compartment for its `typedBy`,
  `payload`, trigger and `via`/`to` chains.
- An `IfAction` as a decision diamond labelled by its condition, its `then`/`else` steps joined
  to it by `[then]`/`[else]` successions and rejoining at a merge; a `LoopAction` as a container
  stereotyped `loop`, labelled `name [for v in seq]` (or `[while c]`/`[until c]`, or `[loop]` for
  the unconditional `loopKind: loop`), holding its
  body in order.
- A fork/join bar or decision/merge diamond per `controlNodes:` entry.
- A succession edge per `successionConnections:` entry (labelled `[guard]` when present; an
  `IfAction` endpoint enters at its decision and leaves from its merge) and a flow edge per
  `flowConnections:` entry.
- An initial node feeding every step with no incoming succession and a final node reached from
  every step with no outgoing one — only when the action declares at least one succession;
  otherwise the steps are drawn unordered.

**Requirement** — subject: a `Package`, `RequirementDef` or `Requirement`
(`REQ-TRS-VIS-020`; demo: `Diagrams::RequirementsDerived`).

- One requirement box per native `Requirement`, `RequirementDef` or SysML `Requirement` that is
  the subject or lies under it at any depth, labelled by `name` (else id), with a compartment
  showing `id = …` and `status = …` when present.
- `derive` edges from each requirement to its `derivedFrom:` targets and `refine` edges to its
  `refines:` targets (child below parent — the layout puts the target above the source).
- `satisfy` edges from every element whose `satisfies:` names a requirement on the diagram,
  drawn as a block with its real type's stereotype, and `verify` edges from every `TestCase`
  whose `verifies:` names one. These context nodes appear only through such an edge.
- `containment` edges from a `RequirementDef` to the requirements it owns.
- `include:`/`exclude:` apply to requirements and context nodes alike, by qualified name,
  stable id (`REQ-UAV-FC-001`, `TC-UAV-FC-001`) or short name — the way to keep a large
  requirements package readable.

**Allocation** — subject: a `Package`, `AllocationDef` or `Allocation`
(`REQ-TRS-VIS-022`; demo: `Diagrams::FunctionAllocationDerived`).

- Every allocation pair under the subject: an `Allocation` element's `allocatedFrom:`/
  `allocatedTo:`, its `features:` entries of `type: Allocation`, an `AllocationDef`'s
  `allocations:` entries, and `allocatedTo:` on a `Part`/`PartDef`/`Action`/`ActionDef` (the
  element itself is the source).
- Two swimlanes, *Logical* (sources) and *Physical* (targets), each holding one block per
  distinct element with its real type's stereotype; an end that does not resolve is a dashed
  block labelled by the reference text; an element on both sides appears once in each lane.
- One `«allocate»` edge per pair, labelled by the usage name when it has one.
- `include:`/`exclude:` apply to the end elements; an edge is drawn only when both ends are
  kept.

**Sequence** — subject: an `ActionDef` or `Action` (or a `UseCaseDef`/`UseCase` with
`actors:`), or a `PartDef`/`Part` that `performs:` an action — its sequence is the messages of
the performed actions, in the order `performs:` declares them (`REQ-TRS-SEQ-001`; a part that
performs nothing is `W418`) (`REQ-TRS-VIS-021`; demo: `Diagrams::MissionExecutionDerivedSeq`, compare the
hand-listed `Diagrams::MissionExecutionSeq`; a part subject with calls, a timeout and nested
fragments: `Diagrams::SupervisorFaultSeq` in `model_gti/`).

- One lifeline per participant, in first-appearance order: the subject first, then every
  element a `SendAction`'s `to:` chain or an `AcceptAction`'s/`SendAction`'s `via:` chain
  resolves to — a port chain resolves to the part that owns the port (an inline feature of the
  subject, a port element's owner, or the part in the model that owns a port of that name,
  preferring one that `performs:` the subject); an unresolved chain is a dashed lifeline
  labelled by the chain text — then each entry of the subject's `actors:` as an actor.
- One message per `SendAction` (subject → participant, labelled `name(Payload)`; a send with a
  `payload:` and no `operation:` is a signal, drawn **asynchronously** with an open arrowhead) and per
  `AcceptAction` (participant → subject, labelled by the payload, else the trigger), in
  execution order: `successionConnections:` topological order when declared (a succession
  through a control node orders the steps on either side of it), else declaration order,
  descending into an `IfAction`'s `then`/`else` and a `LoopAction`'s `body`. A nested
  `PerformAction` is a step in the order but is not expanded; no create or destroy messages
  are generated.
- Operation calls (`REQ-TRS-SEQ-002`, `-003`): a `SendAction` or `PerformAction` that names an
  operation (`operation: <owner>::<name>`) is a message labelled with the operation's signature,
  `read(channel: Integer): Real`. It goes to the participant `to:`/`via:` names, else to the part
  that provides the operation (the rule `REQ-TRS-ARCH-009` uses: the owner, or a part with an
  unconjugated port typed by it; conjugation as for the Component diagram, never `direction:`). When the subject part provides it (or a `Part` usage's
  definition does) the call is a **self-call**, a loop on the subject's own lifeline; else the one
  part in the model that provides it; else, with none or several, the owner. An **asynchronous**
  operation (`isAsync: true`) is an `asyncMessage` (open arrowhead) with no return. A synchronous
  operation that declares a `returnType` or `out`/`inout` parameters is followed by a dashed
  **return** labelled `Real`, `value: Real` or `Packet ! Fault` (declared `errors:`).
- Fragments (`REQ-TRS-SEQ-004`), each enclosing the messages it contains and labelled with its
  first operand's guard: an `IfAction` with `else:` is `alt` with an `[else]` operand (a dashed
  divider across the fragment, the guard under it); without `else:` it is `opt`, or `break` when
  its `then:` ends with a `TerminateAction`; a `LoopAction` is `loop`, and one with
  `isParallel: true` is a `loop` labelled `[parallel]` before its guard (`[parallel] [n < 4]`),
  with no `par` around it. At the top level of an
  action, a `ForkNode` with two or more branches is `par` (one operand per branch) and a
  `DecisionNode` with two or more is `alt` (each operand labelled by its succession's `guard:`).
  Fragments nest as their actions do.
- Timeouts (`REQ-TRS-SEQ-005`): an `AcceptAction` with `after:` is labelled
  `awaitAck(Packet) {timeout 2 s}`; one with no `via:` that only waits for time is a self-message
  `tick(after 1 s)`. An operation call with `timeout: "50 ms"` is labelled
  `fetch(): Packet {timeout 50 ms}` (see operations.md; the executor does not honour it yet).
- An activation on the subject's lifeline spans its messages.
- The generator places everything itself — lifelines left to right at a fixed pitch, messages
  top to bottom in order, fragments around their span — as pins, with horizontal waypoints on
  every message, so every renderer (SVG export, the browser editor, Mermaid, PlantUML) draws it
  with the `fixed` algorithm and no layout-engine run. A `layout:` block can still move a
  lifeline or fragment by its id (`s-<subject>-<participant>`, `s-<subject>-<action>`).
- `include:`/`exclude:` name participants (qualified or short name; never the subject); a
  dropped participant takes its messages with it. `W080` (manifest completeness) is never raised
  on a derived Sequence diagram.

**Deployment** — subject: a `Package` (every deployment node under it that no node contains
is a root) or a `PartDef`/`Part` with a `deploymentKind` (that node) (`REQ-TRS-DEPL-005`,
GH #567; spec §8.16.8.12; worked example: `model_gti` `Diagrams::GtiDeployment`).

- Each deployment node (§8.22, a part with `deploymentKind:`) is a block stereotyped by its
  kind (`«soc»`, `«core»`, `«partition»`, `«container»`, `«process»`, `«thread»`), labelled by
  its name, or `usage : Definition` when it is contained; a declared `asilLevel`/`silLevel`
  is shown under the name.
- Inside it: the nodes it contains, through `features:` (typedBy) and child `Part` elements,
  recursively; and the components allocated to it in any §12.9 form (`allocatedTo:`, an
  `Allocation` element, a legacy `allocatedFrom:` on the node) — allocation to a `Part` usage
  or to its definition both count.
- A component shows its `asilLevel`/`silLevel`, a `[replicated]` badge when
  `replicated: true`, and a compartment listing the parts it contains (`name : Type`), so a
  firmware image shows its tasks. A replicated component is drawn in each of its hosts.
- A component allocated to no node is **not drawn**; `W734` reports it.
- Ids: `s-` + the node's usage path (`s-hw-soc-core0`); a component is the node path followed
  by its qualified name (`s-hw-soc-core0-sw-control`). `include:`/`exclude:` filter components.
- PlantUML draws `node "…" <<kind>>` blocks nesting `component`s; Mermaid a `flowchart TD` with a
  `subgraph` per node.

```yaml
---
type: Diagram
name: GtiDeployment
diagramKind: Deployment
subject: System
---
```

**Component** — subject: a `PartDef`/`Part` (its parts, inside a boundary) or a `Package` (every
`PartDef` under it with an interface port) (`REQ-TRS-VIS-033`, GH #367; spec §8.16.8.13; worked
example: `model_gti` `Diagrams::GtiComponents`).

- A port whose `typedBy:` is a `PortDef` or an `InterfaceDef` (a leading `~` allowed) is an
  *interface port*. Which side of the interface it is on is **derived, never stored**:
  - **required** (a socket) when it is conjugated — `isConjugated: true`, a `~` type
    (`typedBy: "~Interfaces::DrivePort"`), or a type that is a conjugate `PortDef`
    (`conjugates: Interfaces::DrivePort`);
  - **provided** (a lollipop) otherwise, whatever its `direction:` (`in`, `out`, `inout` or
    none): conjugation alone decides. Conjugating a conjugate `PortDef` gives back the
    provided side. A derived Sequence diagram and the architecture rules' `operations`
    source find the part that provides an operation by the same rule.
- The *interface* is the port's type, or the `PortDef` a conjugate `PortDef` conjugates, so
  `DriveRx` (`conjugates: DrivePort`) requires `DrivePort`.
- A port with no interface type is a plain port, as in the IBD.
- Connections come from the subject's `connections:`/`flowConnections:`/`bindingConnections:`
  (a part subject), or from wherever a part definition connects usages of two drawn
  components (a package subject). A connection touching an interface port is labelled with the
  interface's name.
- A package subject frames its components by package; `groupBy: domain` frames by `domain:`
  (on a part subject, `groupBy: package` or `domain`).
- **`W422`**: a socket no connection reaches whose interface no lollipop on the diagram
  provides — something is required that nothing provides.
- Lollipops sit on the east side, sockets on the west (unless the port's `side:` says
  otherwise), so providers are laid out left of their consumers. The editor and the static SVG
  draw a ball and a cup on a stem; PlantUML `() "port"` and `consumer --( provider : Interface`;
  Mermaid a circle and a flag node.

```yaml
---
type: Diagram
name: GtiComponents
diagramKind: Component
subject: System
---
```

**Class** — subject: a `Package` (its definitions; `include:` may add one elsewhere by
qualified name) or one definition (`PartDef`, `ItemDef`, `AttributeDef`, `EnumerationDef`,
`PortDef`, `InterfaceDef`) (`REQ-TRS-VIS-034`, GH #366; spec §8.16.8.14; worked example:
`model` `Diagrams::InterfaceDataClass`). Nothing new is stored; it reads the fields you already
write:

- **Classes**: `PartDef`, `ItemDef`, `AttributeDef`, `EnumerationDef`, `PortDef`,
  `InterfaceDef`. The types the drawn classes compose are pulled in `depth:` levels (default 1)
  and marked *external*, as in the BDD.
- **Specialisation**: `supertype:` between two drawn classes. An `AttributeDef` whose supertype
  is not drawn (a typedef of `ScalarValues::Real`, say) shows `:> Real` instead.
- **Composition** (filled diamond): a part or item usage without `direction:`. The owner end
  reads `1`, the part end the usage's `multiplicity:` (default `1`).
- **Aggregation** (hollow diamond): the same usage with `isReference: true` (or
  `isComposite: false`), or owned by a `PortDef`/`InterfaceDef`/`AttributeDef`, whose features
  are referential in SysML v2. The owner end is left blank.
- **Association** (plain line): a `ConnectionDef` whose first two `ends:` type drawn classes,
  each end showing its `multiplicity:` (default `1`).
- **Attribute compartment**: `name: Type[m] [unit] = value {range}`. The unit is the
  feature's `unit:` or else its `AttributeDef`'s, and `{range}` is the `range:` of the
  `AttributeDef` (or the nearest supertype that declares one; `{pattern: …}` for a `pattern:`).
  Directed features read `in name: Type`, ports `port name: Type`, and a part whose type is not
  drawn `part name: Type` (`ref part` when referential). An `AttributeDef` lists its own
  `unit:`/`range:`/`pattern:`/`default:`; an `EnumerationDef` its literals (`name = value [unit]`).
- **Operation compartment**: `operations:` as `name(p: Type, out q: Type): Return {query}`
  (`{async}` for `isAsync: true`).
- The editor and the static SVG write the multiplicities beside the ends of each edge; PlantUML
  writes `class`/`enum` blocks and `Car "1" *-- "4" Wheel : wheels`; Mermaid a `classDiagram`
  with the same cardinalities.

```yaml
---
type: Diagram
name: InterfaceDataClass
diagramKind: Class
subject: Interfaces
include: [TelemetryPortDef, TelemetryPortReceiverDef, TelemetryConnectionDef, ControlPortDef,
          Items::TelemetryPacket, Items::ControlCommand, Items::GPSFix, Enumerations::FlightMode]
---
```

`UseCase` and `Custom` have no generator; a derived diagram of such a kind is drawn empty, so
keep using a manifest for them.

### Composition across packages: `depth:`

A derived BDD pulls in the blocks that its blocks compose, even from other packages, as
*external* blocks (marked `external`). `depth: N` sets how many composition levels are followed
beyond the subject's own blocks (default `1`; `0` = only the subject's members). A member that
`include:`/`exclude:` left out is never pulled in by composition. On a package subject, `include:`
also accepts a name qualified relative to the subject (`Hardware::Box`), a full qualified name or
a stable id (never a bare display name of a definition elsewhere). The Mermaid and PlantUML
exports tag such blocks `<<external>>`.

### Narrowing the view: `include:` / `exclude:`

```yaml
diagramKind: BDD
subject: UAV
include: [UAV::UAVSystem, Airframe]   # qualified name, or name relative to the subject
exclude: [Airframe]                    # applied after include
```

`include:` keeps only the named members (BDD: definitions in the package; IBD: owned part
usages) and the edges joining them; `exclude:` removes members, and every edge touching them,
from an otherwise complete view. Either takes a string or a list. An entry that names no member
of the subject is **W417**; `include:`/`exclude:` on a manifest diagram is one **W417** and is
ignored.

### Pins

Derived shape ids are deterministic: `s-` plus the element's qualified name lower-cased with
`::` and other non-alphanumerics replaced by `-` — `UAV::Power::PowerSystem::pdu` becomes
`s-uav-power-powersystem-pdu`. A `layout:` block therefore works on a derived diagram exactly as
on a manifest one: pins survive regeneration, and a renamed element simply loses its pin (W416)
and is laid out automatically again.

```yaml
layout:
  s-uav-power-powersystem-pdu: {x: 320, y: 80}
```

### Nesting, deployment, marks and domain frames (IBD)

A derived IBD reads more of the model than its subject's direct parts:

- `depth: 2` (or more, up to 16) draws each part's own parts inside it, inline or child `Part` files,
  with their ports and the connections their definition declares. A part that contains itself is
  opened once.
- Software with `isDeploymentPackage: true` that is allocated to hardware (an `Allocation`, or
  `allocatedTo:`) is drawn inside that hardware. If the hardware is not drawn at this depth, the
  software goes inside the part that contains it. With two boards, each board's firmware goes into
  that board's MCU.
- A part with `silLevel:`, `asilLevel:` or a `safety` stereotype gets a heavy amber outline and a
  `SIL 2`/`ASIL B` badge. A part with `appliesWhen:` is drawn dashed with an `optional` badge and
  `when <feature>`. The SVG adds a legend when any part is marked.
- `groupBy: domain` frames the subject's parts by `domain:` (system, hardware, software). Deployed
  software stays inside its hardware and shows its domain as a banner.
- `syscribe diagram export <qname> --config <CONF>` draws only the parts active in that product, and
  badges none of them optional.

<!-- syscribe-example: skip reason="an excerpt of model_gti; the subject lives there" -->
```yaml
type: Diagram
name: GtiIbd
diagramKind: IBD
subject: System::GridTieInverter
depth: 2
```

### System context: actors (IBD, BDD)

A context is an ordinary `PartDef` holding the system beside the actors it deals with. An actor is a part usage marked `role: external` (spec §12.13), one field shared with the `role: environment` parts of a verification set-up:

<!-- syscribe-example: skip reason="an excerpt of model_gti; the inverter and actor definitions live there" -->
```yaml
---
type: PartDef
name: Inverter Context
features:
  - {name: inverter, typedBy: System::GridTieInverter}
  - {name: pvArray, typedBy: Context::PvArray, role: external}
  - {name: grid, typedBy: Context::UtilityGrid, role: external}
connections:
  - {from: pvArray.dcOut, to: inverter.pvIn}
  - {from: inverter.gridOut, to: grid.acIn}
---
```

A derived IBD of the context draws each actor «actor» beside the system, an environment part «environment» with a dashed outline, and the connections between their ports; a derived BDD marks an actor's definition «actor». In a context, a port of a product part that no connection, flow or binding reaches is `W996`, so a port added to the system without saying who is on the other side is caught. A part with no actor is not a context and is not checked.

### Flow kinds and port sides

An architecture picture reads faster when the lines say what they carry. Put `flowKind:` on a
`PortDef` (a sub-`PortDef` inherits it through `supertype:`), on a `Port`, on a port feature, or on
a `connections:`/`flowConnections:` entry or a manifest `edges:` entry. The kinds are `power`,
`signal`, `command`, `data`, `protection` and `mechanical`. An edge takes the entry's own kind, else
the source port's, else the target port's. Bindings and successions carry nothing and keep their look.

```yaml
# Inverter/DcPort.md
type: PortDef
name: DcPort
flowKind: power
```

```yaml
connections:
  - from: ctl.gateOut
    to: bridge.gate
    flowKind: command
```

`signal` draws as every edge did before. Power is a heavy orange line, command dashed blue,
data dotted green, protection red and mechanical heavy grey. SVG, sprotty, DOT, Mermaid
(`linkStyle` plus a `%% flow:` comment) and PlantUML (a coloured arrow and a `<<kind>>`
stereotype) all carry the kind. A model with no `flowKind:` draws exactly as before.

A `[diagram]` table in `.syscribe.toml` restyles a kind and can place ports by kind. A port's
own `side:` (`north`, `east`, `south`, `west`) always wins.

```toml
[diagram.styles.power]   # stroke (or color), width, dash ("" is solid)
width = 3

[diagram.portSides]
power = "direction"      # in west, out east: the default
signal = "south"
```

`stroke` must be `#rgb`, `#rrggbb` or a colour name and `dash` a list of numbers. An unknown kind or
side, a malformed `[diagram]` entry, or a `flowKind:`/`side:` where nothing reads it, is W419 and is
ignored.

### Views: what a diagram is about

On a derived IBD, `include:` may be a mapping that says what the diagram is about rather than which members to keep. The parts it selects, and the edges between them, are drawn as usual; the parts that contain them stay as frames; everything else is faded (spec §8.16.10).

<!-- syscribe-example: skip reason="an excerpt of model_gti; the subject and the named style live there" -->
```yaml
type: Diagram
name: GtiPowerView
diagramKind: IBD
subject: System::GridTieInverter
include: {kinds: [power]}          # also domains:, tags:, features:, depth:, members:
style: focus                       # a [diagram.style.focus] table of .syscribe.toml
layout: {flow: left-to-right, layers: [power, sensing]}
```

| `include:` key | Selects |
|---|---|
| `kinds` | parts joined by an edge of that flow kind, and those edges |
| `domains` | parts whose usage or definition has that `domain:` |
| `tags` | parts whose usage or definition has that tag |
| `features` | parts whose `appliesWhen:` names that feature (qname or `FEAT-*` id) or one beneath it |
| `stereotypes` | stereotype selectors (`Safety`, `Safety where integrity >= 2`; a specialisation counts): parts, or their definitions, that apply one. An entry that is malformed or names no `MetadataDef` is `W421` and ignored |

A named style lives in `.syscribe.toml`:

```toml
[diagram.style.focus]
context = "fade"            # or "hide": leave the context out

[diagram.style.safety]
extends = "focus"
[diagram.style.safety.flows.protection]
width = 4
```

Styles layer as project `[diagram.styles]`, then `[diagram.style.default]`, then the `extends` chain, then the named style; pins apply on top. `layout.flow` sets the layout direction and `layout.layers` orders each container's parts by band (a part name, a flow kind or a domain frame label).

**Style by stereotype** (`REQ-TRS-META-040`, `-043`, `-044`). `[diagram.stereotypes.<Def>]` gives the nodes of the elements that apply a stereotype — or a specialisation of it — their own presentation, in every writer (browser, SVG, DOT, PlantUML, Mermaid):

```toml
[diagram.stereotypes.Safety]
stroke = "#d00000"          # fill, stroke: #rgb, #rrggbb or a colour name
fill   = "#ffe5e5"
width  = 3                  # outline width
when   = "integrity >= 2"   # optional: only where the application's tagged values satisfy this

[diagram.stereotypes.Optional]
dash     = "6,3"            # a dashed outline ("" is solid)
banner   = false            # hide the «Optional» banner
priority = 5                # higher wins a property two styles set; ties go to the later definition name
```

Several stereotypes on one element compose property by property. The graph carries a legend of the stereotypes that actually styled a node (strongest first), which the SVG writer draws under the diagram. With no table a diagram draws exactly as before. A malformed entry is `W419` and is ignored. `frame = true` makes a stereotype a swimlane for an IBD with `groupBy: stereotype` (the part's, or its definition's, stereotype; strongest first). A stereotype applied on a `connections:` entry (`metadata:`), or on its `typedBy` `ConnectionDef`, restyles that edge (`stroke`, `width`, `dash`) in every writer. Not yet: `icon` and `badge`.

`syscribe diagram export <qname> --config A --config B` draws two products in one diagram: what only `A` has is marked `only A`, what only `B` has `only B`. Parameter values that change no element are not shown; `syscribe diff --config A --config B` reports them.

### Committed renders: `diagram export --all`

`syscribe diagram export --all` renders every diagram in the model into `generated/` beside the
model (SVG by default), one file per diagram named after its qualified name. Commit that directory
and run `syscribe diagram export --all --check` in CI: it fails, naming the file, whenever an edit
changed what a diagram draws and nobody regenerated it. The output does not depend on the machine.
Box sizes come from Liberation Sans advance widths compiled into syscribe (a metric twin of
Helvetica and Arial), plus a margin, so a browser drawing the SVG with its own sans font does not
clip a label. Hand-drawn companion diagrams are skipped, and the export only ever removes files it
recorded in `generated/.syscribe-generated`, so a hand-drawn picture kept there is safe. With
`--config CONF-X` the renders go to `generated/CONF-X/`. See `model_gti/generated/` for the
grid-tie inverter's renders.

### Codes

| Code | Condition |
|---|---|
| W417 | `include:`/`exclude:` on a manifest diagram (ignored), or an entry that names no member of the subject |
| W418 | A derived diagram's `subject:` type is not valid for its `diagramKind:` (BDD: `Package`/`PartDef`/`ItemDef`; IBD: `PartDef`/`Part`; StateMachine: `StateDef`/`State`/`ExhibitState`; Action: `ActionDef`/`Action`; Requirement: `Package`/`RequirementDef`/`Requirement`; Allocation: `Package`/`AllocationDef`/`Allocation`; Sequence: `ActionDef`/`Action`/`UseCaseDef`/`UseCase`, or a `PartDef`/`Part` with `performs:`; Deployment: a `Package` covering a deployment node, or a `PartDef`/`Part` with a `deploymentKind`; Component: a `PartDef`/`Part`, or a `Package` with a `PartDef` that has an interface port; Class: a `Package` or a `PartDef`/`ItemDef`/`AttributeDef`/`EnumerationDef`/`PortDef`/`InterfaceDef`); the diagram is drawn empty |
| W419 | A `flowKind:` or `side:` names no flow kind or side, or a `[diagram]` entry is malformed; the value is ignored |
| W420 | `groupBy:` is not `domain` (on a Component diagram, `domain` or `package`), or is set on a diagram that is not an IBD or a Component diagram; ignored |
| W421 | A view is malformed: an unknown `include:` key or a value of the wrong shape, a kind, domain or feature that is none, the mapping form on a diagram that is not a derived IBD, a `style:` that names no style or sits on an element that is not a `Diagram`, a bad `layout:` hint; ignored |
| W422 | A Component diagram's socket (a required interface) that no connection reaches and that no lollipop on the diagram provides |

An unresolved `subject:` is still W401, and a derived diagram never raises W402/W403 for the
shapes it generates.

## Mermaid diagrams

Set `diagramKind: Mermaid` and include a fenced ` ```mermaid ` block in the document body. The validator fires **E400** if the block is absent.

````markdown
---
type: Diagram
name: RequirementTrace
diagramKind: Mermaid
subject: Requirements
---

Requirement derivation tree.

```mermaid
graph TD
  %% ref: REQ-UAV-PERF-000
  PERF["REQ-UAV-PERF-000<br/>Mission Performance"]
  %% ref: REQ-UAV-COMM-001
  COMM["REQ-UAV-COMM-001<br/>Data Link ≥ 5 km"]
  PERF --> COMM
```
````

The Mermaid.js runtime is loaded from CDN and renders the diagram client-side when the tab is activated.

## PlantUML companion diagrams

`pumlMode: companion` opts a diagram into the PlantUML workflow. Syscribe generates
a `.puml` source file; your PlantUML toolchain (JAR, CI step, IDE plugin) renders it
to SVG. Every shape emits a `[[URL]]` hyperlink back to the element's detail page in
the web browser.

### Frontmatter fields

| Field | Description |
|---|---|
| `pumlMode: companion` | Opt in; the only supported value |
| `pumlFile: ./MyDiagram.puml` | Override companion path (default: `<stem>.puml`) |

The body must reference the anticipated SVG so the diagram is visible on GitHub
and other Markdown renderers. `syscribe plantuml` injects a Markdown image link
automatically if the body has no image reference yet. Both `![name](path.svg)` and
`<img src="path.svg">` satisfy W413.

```yaml
---
type: Diagram
name: UAVSystemBDD
diagramKind: BDD
pumlMode: companion
pumlFile: ./UAVSystemBDD.puml
subject: UAV::UAVSystem
shapes:
  s-uavsystem: {ref: "UAV::UAVSystem", kind: PartDef}
  s-avionics:  {ref: "UAV::Avionics::AvionicsBay", kind: PartDef, parent: s-uavsystem}
edges:
  e-comp: {source: s-uavsystem, target: s-avionics, kind: composition}
---

![UAVSystemBDD](./UAVSystemBDD.svg)
```

### CLI workflow

```bash
# 1. Generate .puml source files for all companion diagrams
syscribe -m model/ plantuml

# 2. Render .puml → .svg (needs plantuml on PATH or PLANTUML_JAR env var)
syscribe -m model/ plantuml render
syscribe -m model/ plantuml render --jar /opt/plantuml/plantuml.jar

# Generate a single diagram
syscribe -m model/ plantuml Diagrams::UAVSystemBDD --output -
```

### Style configuration (`.syscribe.toml`)

```toml
[plantuml]
theme = "spacelab"                    # any PlantUML built-in theme
# style_file = "style/custom.puml"   # !include — takes precedence over theme
# base_url   = "https://my-server"   # clickable link prefix (default: http://localhost:3000)
# jar        = "/opt/plantuml.jar"   # JAR path for `plantuml render`
```

### Supported `diagramKind` values for PlantUML generation

| `diagramKind` | PlantUML output |
|---|---|
| `BDD` | Class diagram — `class "Name" <<part def>>`, `*--` composition |
| `IBD` | Component diagram — `rectangle` boundary, `component` blocks |
| `StateMachine` | State diagram — `[*]` initial, `state "Name" as id` |
| `Sequence` | Sequence diagram — `actor`/`participant`, `->` messages, `->>` asynchronous calls, `-->` returns; a derived diagram also writes its `alt`/`else`/`opt`/`loop`/`break`/`par` fragments (a parallel loop as `loop [parallel] <guard>`) and `end`; a signal send is `->>` |
| `Requirement` | Class diagram — `<<requirement>>` stereotype, `..>` edges |
| `Action` | Activity-style diagram of the action's steps and flows |
| `Allocation` | Allocation diagram — allocated elements and their targets |
| `Deployment` | Deployment diagram — `node "…" <<soc>>` nesting nodes and the `component`s allocated to them |
| `Component` | Component diagram — `component`s in `rectangle` frames, `() "port"` lollipops, sockets as `--(` labelled with the interface |
| `Class` | Class diagram — `class`/`abstract class`/`enum` blocks with `{field}` and `{method}` members, `*--`/`o--`/`--`/`<|--` edges with the end multiplicities as cardinalities |
| `UseCase` | Use-case diagram — `usecase` nodes, actors (manifest-sourced; there is no derived generator) |

`Mermaid` and unknown kinds are skipped with a warning.

## Validation rules for diagrams

| Code | Severity | Condition |
|---|---|---|
| E400 | Error | `diagramKind: Mermaid` but body has no ` ```mermaid ` block |
| E402 | Error | `svgFile:` path does not exist on disk |
| E403 | Error | `pumlMode` has an unrecognized value (only `companion` is supported) |
| E404 | Error | `pumlMode: companion` set but `diagramKind` is absent |
| W400 | Warning | Diagram element has no `diagramKind` — rendering mode ambiguous |
| W401 | Warning | `subject:` does not resolve to a known element |
| W402 | Warning | A shape `ref:` does not resolve (and is not a sub-feature of a known element) |
| W403 | Warning | An edge `source` or `target` is not a defined shape id in this diagram |
| W417 | Warning | `include:`/`exclude:` on a manifest diagram (ignored), or an entry that names no member of the subject |
| W418 | Warning | A derived diagram's `subject:` type is not valid for its `diagramKind:`; the diagram is drawn empty |
| E405 | Error | `shapes:`, `edges:` or `layout:` is present but malformed; the entry is skipped |
| W413 | Warning | `pumlMode: companion` but body has no `<img` tag |
| W414 | Warning | `pumlMode: companion` but the `.puml` companion file does not exist yet |
| W415 | Warning | `[plantuml] style_file` in `.syscribe.toml` does not exist on disk |

This table is not exhaustive: `W404`–`W412` (operation types, SVG/Mermaid annotation consistency, shape links) and `W416` (stale `layout:` pin) are also raised for diagrams. See the [validation rules](../validation/rules.md) for the complete list.
