# Syscribe Element Types

## Definition Types (§2.1)

| `type:` | SysML keyword | Description |
|---|---|---|
| `PartDef` | `part def` | Physical or logical system component classifier |
| `ItemDef` | `item def` | Classifies things that flow through a system |
| `PortDef` | `port def` | Interaction point classifier |
| `ConnectionDef` | `connection def` | Structural link classifier |
| `InterfaceDef` | `interface def` | Compatible connection-end classifier |
| `ActionDef` | `action def` | Behavioral step classifier |
| `CalculationDef` | `calc def` | Parameterized expression with return value |
| `ConstraintDef` | `constraint def` | Boolean-valued condition classifier |
| `RequirementDef` | `requirement def` | Textual/formal requirement classifier (SysML usage) |
| `ConcernDef` | `concern def` | Stakeholder concern classifier |
| `CaseDef` | `case def` | Base for analysis/verification/use-case definitions |
| `AnalysisCaseDef` | `analysis def` | Analysis procedure classifier |
| `VerificationCaseDef` | `verification def` | Verification procedure classifier |
| `UseCaseDef` | `use case def` | System use-case classifier |
| `OccurrenceDef` | `occurrence def` | Temporal-extent classifier |
| `EventOccurrenceDef` | `event occurrence def` | Momentary, instantaneous occurrence classifier |
| `IndividualDef` | `individual def` | Specific individual occurrence classifier |
| `FlowDef` | `flow def` | Flow connection carrying items |
| `SuccessionDef` | `succession def` | Temporal ordering classifier |
| `StateDef` | `state def` | State machine node classifier |
| `AttributeDef` | `attribute def` | Data value classifier (scalars, quantities) |
| `EnumerationDef` | `enum def` | Discrete-value classifier |
| `AllocationDef` | `allocation def` | Allocation relationship classifier |
| `MetadataDef` | `metadata def` | Annotation structure classifier |
| `ViewDef` | `view def` | Model view classifier |
| `ViewpointDef` | `viewpoint def` | Stakeholder viewpoint classifier |
| `RenderingDef` | `rendering def` | Rendering method classifier |

## Usage Types (§2.2)

| `type:` | SysML keyword | Description |
|---|---|---|
| `Part` | `part` | Usage of a PartDef |
| `Item` | `item` | Usage of an ItemDef |
| `Port` | `port` | Usage of a PortDef |
| `Connection` | `connection` | Usage of a ConnectionDef |
| `Interface` | `interface` | Usage of an InterfaceDef |
| `Action` | `action` | Usage of an ActionDef |
| `Calculation` | `calc` | Usage of a CalculationDef |
| `Constraint` | `constraint` | Usage of a ConstraintDef |
| `Requirement` | `requirement` | SysML usage of a RequirementDef |
| `Concern` | `concern` | Usage of a ConcernDef |
| `Case` | `case` | Usage of a CaseDef |
| `AnalysisCase` | `analysis` | Usage of an AnalysisCaseDef |
| `VerificationCase` | `verification` | Usage of a VerificationCaseDef |
| `UseCase` | `use case` | Usage of a UseCaseDef |
| `Occurrence` | `occurrence` | Usage of an OccurrenceDef |
| `EventOccurrence` | `event occurrence` | Momentary observation or signal (`direction: in` = observed, `out` = emitted) |
| `Individual` | `individual` | Time-slice/snapshot of an IndividualDef |
| `Flow` | `flow` | Usage of a FlowDef |
| `Succession` | `succession` | Temporal ordering between actions/occurrences |
| `BindingConnector` | `binding` | Equality binding between two features |
| `State` | `state` | Usage of a StateDef |
| `ExhibitState` | `exhibit state` | Referential usage exhibiting a StateDef |
| `Attribute` | `attribute` | Usage of an AttributeDef |
| `Enumeration` | `enum` | Usage of an EnumerationDef |
| `Allocation` | `allocation` | Usage of an AllocationDef |
| `Metadata` | `metadata` | Application of a MetadataDef |
| `View` | `view` | Usage of a ViewDef |
| `Rendering` | `rendering` | Usage of a RenderingDef |
| `TestCase` | *(native)* | Native test case — stable `TC-*` ID, Gherkin, lifecycle |
| `TestPlan` | *(native)* | Native test plan — stable `TP-*` ID, groups TestCases by config/scope |
| `FeatureDef` | *(PLE native)* | Feature model node (Product Line Engineering) |
| `Configuration` | *(PLE native)* | Complete feature selection producing one product variant |

## Record and infrastructure types

| `type:` | Category | Description |
|---|---|---|
| `ADR` | Record | Architecture Decision Record — stable `ADR-*` ID |
| `ReviewRecord` | Record | Formal review event + traceability anchor — stable `RR-*` ID |
| `TradeStudy` | Record | Weighted-criteria evaluation of alternatives — stable `TRD-*` ID |
| `PlanningItem` | Record | Native work-item tracking (§23) — stable `PI-*` ID; single-parent tree, `achieves:` a Requirement (or goal / ADR / argument / plan / baseline), `evidence:` proves `status: done` |
| `Baseline` | Record | Sealed release snapshot — stable `BL-*` ID (need not end in a number, e.g. `BL-2026-07`); written by `baseline create`, drift-checked on every validate (`E520`–`E522`, `W520`) |
| `FeatureModel` | PLE | Single-file feature model: a flat `featureTree:` list (dotted `name:` paths) exploded into ordinary `FeatureDef` elements (§9.6a); optional `crossTreeConstraints:` / `parameterConstraints:` |
| `Package` | Namespace | Named container; `_index.md` in a directory. With `importedFrom: <label>` an imported package: its subtree holds read-only base files written by an importer, local fields go in `Overlay` files |
| `LibraryPackage` | Namespace | Package marked as a model library |
| `Namespace` | Namespace | Root namespace; `_index.md` at model root |
| `Overlay` | Overlay file (not an element) | The local half of a requirement or package in an `importedFrom:` package (`ADR-SYS-OVERLAY-001`): `overlays:` names the read-only base (stable id, or a package's qualified name), `baseHash:` is written by Syscribe, every other field is local (`status`, `appliesWhen`, `derivedFrom`, …) and the body is local notes. Merged into its base at load time; never listed or referenced. `syscribe help Overlay`, `syscribe spec import`; codes `E570`–`E574`, `W570`–`W572` |
| `Dependency` | Relationship | Directed client → supplier link; fields: `clients:`, `suppliers:` |
| `Diagram` | Diagram | SVG diagram with model-element manifest |
| `Document` | Document | A document built from a template and the model (a design description, a report): `template:`, `rendered:`, `artefacts:`, `version:`, `audience:`, `config:`; built by `doc build`, checked for drift by `doc build --check` (`E508`, `W505`) |
| `PlantDef` | Executable | In-process continuous plant (GH #340): `parameters:`, `inputs:`, `outputs:`, `states:` and `equations:` (`der(x) = …`, `y := …`), integrated with `method: rk4` (default) or `euler`; a part becomes it with `plant:` (a `PlantDef` or a `library:` plant) |

## Safety/security native types — see `syscribe spec safety`

`HazardousEvent` (HE-*) · `SafetyGoal` (SG-*) · `Asset` (ASSET-*) ·
`DamageScenario` (DS-*) · `ThreatScenario` (TS-*) · `CybersecurityGoal` (CSG-*) ·
`Zone` (ZN-*) · `Conduit` (CD-*) ·
`SecurityControl` (SC-*) ·
`VulnerabilityReport` (VR-*) · `TARASheet` (TARA-*) · `FaultTree` (FT-*) ·
`FaultTreeGate` (FTG-*) · `FaultTreeEvent` (FTE-*) · `FMEASheet` (FMEA-*) ·
`FMEAEntry` (row of an FMEASheet) · `AttackTree` (AT-*) ·
`AttackTreeGate` (ATG-*) · `AttackStep` (ATS-*) ·
`ConfirmationMeasure` (CM-*) — confirmation review / FS audit & assessment /
cybersecurity assessment, with independence level I1–I3 ·
`Argument` (ARG-*) — a GSN node (claim/strategy/solution) ·
`AssumptionOfUse` (AOU-*) — safety-related application condition (SRAC)
`SafetyMechanism` (SM-*) — diagnostic mechanism: `covers`, coverages, `reactionTime`
`TestEnvironment` (TE-*) — a rig a test runs on; `runsOn:` on TestCase/TestPlan
`ResidualRisk` (RISK-*) — the decision on a fault set an `inject` campaign defeats: `faultSet`, `status` (proposed | accepted | mitigated | rejected), `goal`, `mitigatedBy`, `approvedBy`, `expires`, `campaignHash`
`DependentFailureAnalysis` (DFA-*) — ISO 26262-9 clause 7 independence argument (`analyses`, `sharedResources`)
`Term` (TERM-*) — a glossary term: `name`, `synonyms`, `acronym`, `avoid`, `status` (draft | approved | deprecated), `replacedBy`; the body is the definition; quietens the requirement lint where its words appear
`Glossary` — a sheet of Terms: a flat `terms:` list exploded into `Term` elements (like a FeatureModel's `featureTree:`)

## Key per-type schemas

### PartDef / Part

```yaml
type: PartDef            # or Part
name: FlightController
supertype: Parts::Part   # (PartDef) specialization
typedBy: Avionics::FlightControllerDef  # (Part) type
domain: software         # system | hardware | software
isAbstract: false
isDeploymentPackage: false
asilLevel: C             # must be authored (E843 if a satisfied requirement carries an integrity level and this element has none)
satisfies: [REQ-UAV-FC-001]
features:
  - name: powerIn
    type: Port
    typedBy: Interfaces::PowerPortDef
    direction: in
connections:
  - from: fc.controlOut
    to: motors.controlIn
performs: [Behavior::MissionExecution]
exhibitsStates: [Behavior::FlightStates]
```

A `features:` entry with a single `value:` (else `default:`) and `unit:` is an attribute other bodies
cite as `{{FlightController.<name>}}` (qualified name or id, then the feature name; nested features by
dotted path) instead of copying the number; budget fields (`ram`, `flash`, `period`, `wcet`, …) and an
`Attribute` child's `value:` are cited the same way (GH #452, spec §5.8).

### PortDef / InterfaceDef / Port

```yaml
type: PortDef
name: PowerPortDef
supertype: Ports::Port
features:                    # directed features carried by the port
  - name: voltage
    type: Attribute
    direction: out
---
type: InterfaceDef
name: PowerInterface
ends:                        # typed ends (an InterfaceDef is a ConnectionDef between ports)
  - name: supplier
    typedBy: Interfaces::PowerPortDef
  - name: consumer
    typedBy: Interfaces::PowerPortDef
    isConjugated: true       # receiving end = conjugate of the supplier
---
type: Port
name: powerIn
typedBy: Interfaces::PowerPortDef
direction: in    # in | out | inout
isConjugated: false
```

### Ports & Interfaces — decision guide

Mental model (SysML v2): a **`PortDef`** is a reusable *kind* of connection point carrying directed features; a **`Port`** is a usage of one on a part (in `features:`, `type: Port`, `typedBy:` the PortDef). An **`InterfaceDef` is a kind of `ConnectionDef`** — *a connection whose ends are ports* — used to package a reusable, compatible pairing; a **`ConnectionDef`** connects arbitrary features/parts.

Which construct → when:

| You want to… | Use |
|---|---|
| expose an interaction point on a part | a `Port` (in `features:`) typed by a `PortDef` |
| define a reusable compatible pairing of two ports | `InterfaceDef` (ends typed by PortDefs) |
| connect arbitrary features/parts (not necessarily ports) | `ConnectionDef` |
| wire two specific ports inside a part | a connection usage: `connections:` with `from`/`to` feature chains (optionally `typedBy:` the InterfaceDef) |
| move items between connected ports | `FlowDef` / `flowConnections:` |
| equate two features | `bindingConnections:` |

**Conjugation:** the receiving end is the **conjugate** of the sending end — every directed feature flips (`in`↔`out`; `inout` is self-conjugate). Express it with `conjugates:` on a dedicated receiver `PortDef`, or `isConjugated: true` on a `Port` usage / interface end. Connected directed features must be conjugate-compatible. (See `syscribe spec safety`-style depth in format spec §8.3.)

### Allocation

```yaml
type: Allocation
name: schedulerToFC
allocatedFrom: Software::SchedulerModule   # upstream source
allocatedTo: Hardware::FlightComputer      # downstream target
```

To link a `SecurityControl` to the architecture that realises it, put `allocatedTo:` on the control (or use a standalone `Allocation`). `allocatedFrom` is the derived reverse; authoring it on a non-`Allocation` element is a legacy input form only.

### native Requirement

```yaml
type: Requirement
id: REQ-UAV-FC-001           # required; REQ(-[A-Z0-9]{2,12})*-[0-9]{3,8}
name: "..."                 # required
status: approved             # draft | review | approved | implemented | verified
reqDomain: software          # system | hardware | software
asilLevel: B                 # A–D  OR  silLevel: 1–4  (not both — W006)
plLevel: c                   # a–e (ISO 13849-1)
verificationMethod: test     # test | inspection | analysis | demonstration
derivedFrom: [REQ-UAV-SAFE-000]
breakdownAdr: ADR-UAV-001    # required when derivedFrom is set (E310)
derivedFromSafetyGoal: SG-BRAKE-001
derivedFromCybersecurityGoal: CSG-BRAKE-001
tags: [safety, contingency]
```
Body must contain at least one `shall` statement (W001 if absent).

Top-level numbered items of the body are citable (GH #453, spec §5.7, §8.11.6). Anchor an item by
writing `{#slug}` after its number (`1. {#grant-keys} **Server keys.** …`; slug `[a-z][a-z0-9-]*`);
cite it from any element body as `REQ-X#grant-keys` (preferred), `REQ-X#5` or `REQ-X item 5` (by
position). `W092` flags a dangling item reference or a duplicate/malformed anchor. A PlanningItem
question is cited as `PI-X#Q3` (`W093` open question cited by a non-draft element, `W094` answered
question still cited as "to confirm").

**Value references (GH #452, spec §5.8).** State a design value in a body as `{{Elem.attr}}`
instead of copying the number — `Elem` a stable id, qualified name or unique basic name, `attr` one of its attributes
(a `features:` entry's `value:`/`default:`, nested by dotted path; an `Attribute` child's `value:`; a
tagged value `Stereotype.key`; a budget field such as `ram`, `period`, `wcet`). Read outside code,
and inside ` ```gherkin ` scenario blocks; `show`/`export-html` render the value and its unit.
Executable scenario steps and a state machine's guards, `after:` timers, effects and initial values
read the value too (GH #590): a number with a known `unit:` enters as a quantity (`(600 ms)`), so
write no unit after the reference; under `--config` the projected value is read. A feature-parameter
placeholder `{{Features::F.p}}` in an executable step line or `Examples:` row (TestCase with a `subject:`)
takes the product's value under `--config`, as written like in the machine (GH #609); titles keep it.
`E331` an unresolvable reference (the message lists the attributes with a value); `W095` (opt-in,
`[references] copied_values = true`) a numeric literal equal to the current value of an attribute of
an element the body's holder links to; `W096` a literal equal to a previous value from git history (a
stale copy). `refs Elem.attr` lists uses, literal copies and stale copies.

### native TestCase

```yaml
type: TestCase
id: TC-UAV-FC-001            # required; TC(-[A-Z0-9]{2,12})*-[0-9]{3,8}
name: "..."                 # required
status: active               # draft | review | approved | active | retired
testLevel: L2                # L1–L5
securityTestMethod: fuzz     # optional (ISO/SAE 21434 §13.3): fuzz · penetration_test ·
                             #   security_regression · vulnerability_scan · threat_modeling (else W809)
verifies: [REQ-UAV-FC-001]
sourceFile: tests/test_fc.py
testFunctions:
  - function: test_safe_landing
    scenario: "Safe landing on battery critical"
```
Body must contain at least one ` ```gherkin ` fenced block (E011). Write design values in
scenarios as value references (`Given a snapshot of {{PolicydBounds.snapshotFixedBytes}}`), not as
copied numbers — see *Value references* under native Requirement.

### ADR

```yaml
type: ADR
id: ADR-SW-SCHED-001         # required; ADR(-[A-Z0-9]{2,12})*-[0-9]{3,8}
name: "..."                 # required
status: accepted             # proposed | accepted | deprecated | superseded
amendments:                  # optional (GH #454): each change made after acceptance
  - date: 2026-03-01         # ISO date
    by: alice
    reason: "Name the timeout unit"
    kind: clarification      # clarification | scope-change
    # ref: PI-X-001#Q2       # answered question, ReviewRecord id or commit (needed for scope-change, W325)
```
Body sections: `## Context`, `## Decision`, `## Consequences`.

An accepted ADR is **amended, never silently edited**: change the text and append an `amendments:`
entry (`syscribe set ADR-X amendment.add kind=clarification|scope-change reason="…" [ref=…] --by <you>`;
`date` = today). `E330` malformed entry or unresolved `ref`; `W325` a scope-change whose `ref` is not
an answered question, a `ReviewRecord` or a person's commit; `W324` (opt-in, `[traceability]
require_amendments = true`) the body or normative fields changed since the commit that set `accepted`
with no amendment dated on or after the change. A `Requirement` at `approved`/`implemented`/`verified`
takes `amendments:` the same way. To replace a decision rather than amend it, use `supersedes:`.

### native TestPlan

```yaml
type: TestPlan
id: TP-DELIVERY-INTEGRATION-001   # required; TP(-[A-Z0-9]{2,12})+-[0-9]{3,8}
name: "..."                      # required
status: approved                  # draft | review | approved | active | retired
scope: integration                # unit|smoke|integration|hil|certification|security|regression (W610 if other)
configurations: [CONF-X-001]      # optional; product variant(s); absent = config-agnostic
demonstrates: [SG-X-001]          # optional; goals/requirements this plan is evidence for
testCases: [TC-X-001]             # explicit members
selection:                        # optional additive query (unioned with testCases)
  testLevels: [L3, L4]
  domains: [software]
  tags: [integration]
```
Effective members = `testCases` ∪ `selection` matches. Run `testplan` (list/detail/`--json`)
and use the `--plan TP-X` lens on `matrix`/`verification-depth`/`audit`. Validation:
`E600`–`E608`, `W610`–`W617` (duplicate id is `E101`).

### native PlanningItem

```yaml
type: PlanningItem
id: PI-RTH-IMPL-SW-002       # required; PI(-[A-Z0-9]{2,12})*-[0-9]{3,8}
name: "..."                 # required
status: blocked              # required; todo | in_progress | blocked | done
itemType: task                # optional; bug | task | feature
priority: high                # optional; urgent | high | medium | low (absent = medium, E729); next orders by the effective priority
acceptance:                   # optional; what the item must deliver, {id: A<n>, text} (E734/E735; W335 on another type)
  - id: A1
    text: "The flight-path replanner has an L1 TestCase"
parent: PI-RTH-IMPL-001       # optional; single scalar (strict single-parent tree, not a DAG)
achieves: [REQ-RTH-002]       # required (non-empty) when parent: is absent (top-level)
blockedBy: PI-RTH-DESIGN-001  # optional; any element, unrestricted by kind (like evidence.ref: below), or a question PI-X#Qn
assignedTo: alice             # optional; Unix-style username (^[a-z_][a-z0-9_-]{0,31}$), always format-checked
evidence:
  - ref: TC-RTH-BATT-001                          # any resolvable element, unrestricted by kind
    criterion: A1                                 # optional; the acceptance criteria it proves (A1 or [A1, A2]; E736)
  - path: "repo:crates/syscribe/src/rth/mod.rs"    # local path checked to exist, or remote URI
  - path: "docs/design/rth-timing.pdf"
    rationale: "not yet committed; reviewed in RR-RTH-001"   # waives this one entry's own check
  - commit: "3f9c2a1e7b"                          # the delivering commit, 7-40 hex, resolved against git (E728)
```
```toml
# .syscribe.toml — optional [users] roster; assignedTo: is checked against it
# only when non-empty (dormant otherwise). Maps username -> display name.
[users]
alice = "Alice Nakamura"
```
A **leaf** item (empty computed `children` — no other `PlanningItem` names it via `parent:`) at
`status: done` needs at least one non-waived, resolving `evidence:` entry (`E719`); a non-empty
`blockedBy:` while `status` isn't `blocked` warns (likely stale), but `status: blocked` with no
`blockedBy:` raises nothing — being blocked needs no proof, unlike claiming done. A `blockedBy:`
entry citing a question (`PI-X#Q1`) holds the item back while the question is open and is met once
it is answered or deferred; that warning never counts it. `assignedTo:`
must be username-shaped regardless of `[users]` (`E723`), and additionally a declared roster
member when `[users]` is non-empty (`E722`); `show` prints the resolved display name. A `done`
item whose `achieves:` Requirement lacks the verification bar `W002`/`W305` apply (active TestCase
for a leaf, active L3–L5 TestCase for a parent) warns `W310`; two *active* items (`in_progress` or
claimed) that share an `achieves:` Requirement or an `evidence[].path` warn `W311`. Advisory
ownership for concurrent (multi-agent) work: `syscribe claim <PI-id> --by <agent-id>` sets
`claimedBy:`/`claimedAt:` (refused on a `done` item or one claimed by someone else) and
`syscribe release <PI-id>` clears them. Everything else goes through the generic
`list`/`show`/`ls`/`find`/`refs`/`set` commands (§23, `ADR-SYS-PLANITEM-001`). Validation:
`E706`–`E717`, `E719`–`E723`, `W308`–`W311`.

### Baseline

<!-- syscribe-example: expect E520 reason="the seal: values are placeholders, so the seal cannot match" -->
```yaml
type: Baseline
id: BL-2026-07               # required; BL(-[A-Z0-9]{2,12})+ — no numeric suffix needed
name: "Release 2026.07"      # required
status: released             # draft | approved | released | superseded
gitTag: REL-2026-07          # VCS tag — distinct from the BL-* id
frozenScope:                 # omit for the whole model; clauses combine
  package: Requirements
seal:                        # generated by `baseline create` — never hand-edit
  aggregateHash: "blake3:..."
  elementCount: 42
  manifest: baselines/BL-2026-07.manifest.json
```
Create with `syscribe -m model/ baseline create …` (it computes `seal:`, `gitCommit:` and the
manifest); inspect with `baseline verify`/`diff`/`list`/`show`. Drift is graded by status:
`released` → `E520`, `approved` → `W520`, `draft` silent, `superseded` skipped.
