# Frontmatter Reference

`FORMAT · FRONTMATTER`

All fields are optional unless marked **Required**. `type:` is required on every element.

## Common fields

| Field | YAML type | Default | Description |
|---|---|---|---|
| `type` | string | — | **Required.** Element type (see [Element Types](elements.md)) |
| `name` | string | filename stem (name-identified) | The single human-readable label on **every** element type. On name-identified types (SysML structural types, `Package`, `Diagram`, `FeatureDef`) it is also the identity/QName segment and defaults to the `.md` filename. On id-identified types (`Requirement`, `TestCase`, `ADR`, the safety/security types) it is **required** free prose. See [Label field](#label-field-name) below. |
| `title` | — | — | **REMOVED.** No longer a label field on any element; use `name`. A stray `title:` is error `E025` (see below). |
| `id` | string | absent | Stable opaque identifier — required on the id-identified types **and on `FeatureDef`** (mandatory `FEAT-*` id; `E201` if missing) |
| `supertype` | string or list | absent | Qualified name(s) of parent definition(s) |
| `subsets` | list of strings | absent | Features subsetted by this element |
| `references` | list of strings | absent | Usages only: features this usage references (SysML reference subsetting, `references X` / `::> X`); resolved like `subsets` (`E112`), `W047` on a non-usage (GH #580) |
| `crosses` | list of strings | absent | Usages only: features this usage crosses (SysML cross subsetting, `crosses X` / `=> X`); resolved like `subsets` (`E112`), `W047` on a non-usage (GH #580) |
| `redefines` | string or list | absent | Features redefined by this element |
| `multiplicity` | string | `"1"` | Cardinality, e.g. `"0..*"`, `"1..3"` |
| `isAbstract` | bool | `false` | Cannot be instantiated directly |
| `domain` | string | absent | `system`, `hardware`, or `software` — used in traceability rules §12 |
| `satisfies` | list | absent | Qualified names or REQ-* IDs of Requirements satisfied by this element |

## Label field: `name`

**`name` is the single, universal human-readable label on every element type** —
`Requirement`, `TestCase`, `ADR`, `PartDef`, `Package`, `FeatureDef`, the safety/security
types, everything. There is no longer a per-identity-class split.

- For **name-identified types** (all SysML structural types, `Package`, `Diagram`, and
  `FeatureDef`) `name` is **both** the label **and** the identity/QName segment, so the
  basic-name grammar (`W042`) applies to it.
- For **id-identified types** — those whose identity is a stable `id` (`REQ-*`, `TC-*`,
  `HE-*`, …): `Requirement`, `TestCase`, `TestPlan`, `Configuration`, `ADR`,
  `ConfirmationMeasure`, `ReviewRecord`, `TradeStudy`, `Baseline`, `PlanningItem`,
  and all safety/security types (`HazardousEvent`, `SafetyGoal`,
  `DamageScenario`, `ThreatScenario`, `CybersecurityGoal`, `SecurityControl`,
  `VulnerabilityReport`, `TARASheet`, `FaultTree`/`FaultTreeGate`/`FaultTreeEvent`,
  `FMEASheet`/`FMEAEntry`, `AttackTree`/`AttackTreeGate`/`AttackStep`, `Argument`,
  `AssumptionOfUse`) — `name` is **free prose** (spaces and punctuation allowed; `W042`
  does **not** apply) and is **required**.

**`title` is removed.** It is no longer a recognized label field. Declaring `title:` on
**any** element raises error **`E025`** ("the `title` field is removed — rename it to
`name`"). Error **`E024`** (formerly: a `name:` on an id-identified type) is **retired** —
a `Requirement` carrying `id` + `name` validates clean.

`FeatureDef` is name-identified (its `name` is its label *and* QName segment) and *also*
carries a **mandatory** stable `id` (its `FEAT-*` shortName; a feature with no `id` is
`E201`). The `id` axis and the `name` (label) axis are independent.

## Features (`features:`)

A list of inline owned features. Each entry is a mapping:

| Sub-field | Description |
|---|---|
| `name` | Feature name |
| `type` | Optional: `Port`, `Action`, `Attribute` — overrides the inferred kind |
| `typedBy` | Qualified name of the definition typing this feature |
| `direction` | `in`, `out`, `inout` — for ports and parameters |
| `multiplicity` | Cardinality of this feature |
| `unit` | Unit string (e.g. `SI::kg`, `SI::V`) |
| `isDerived` | `true` if the value is computed |
| `isConstant` | `true` if the value cannot change after initialisation |
| `value` | Literal value or expression |
| `redefines` | The inherited feature this one redefines, when the name changes |
| `doc` | Documentation of the entry (not `description:`) |

There is one way to say each thing (ADR-SYS-FMT-001):

- **`type:` is the kind, `typedBy:` the type.** Write `{name: mass, typedBy: ISQ::MassValue}`. `type: ISQ::MassValue` is warning `W066`; it is still read as `typedBy:`.
- **A value types itself.** An entry with a value and no type is `ScalarValues::Real` with a `unit:`, otherwise `Integer`, `Real` or `Boolean` by the literal. A string value stays untyped. `show` marks the type "(inferred)".
- **The same name redefines.** In a specialization, `{name: capacity, value: 100, unit: Ah}` redefines the inherited `capacity` and takes its type; `export-sysml` writes `:>> capacity`. Use `redefines:` only to rename. A restated type that is not the inherited type or a specialization of it is `W069`.
- **Units are checked loosely.** `kg`, `SI::kg` and `W/(m*K)` are known. A near miss such as `kgg` is `W057` with a suggestion; other domain units (`USD`, `percent`) are accepted. Declare a project unit in `.syscribe.toml`:

  ```toml
  [units]
  kWhr = "kilowatt-hour"
  ```

- **Unknown keys are flagged.** A key the format does not know is `W047`, since it would otherwise be dropped.

## Ports (`features:` with `type: Port`)

```yaml
features:
  - name: powerIn
    type: Port
    typedBy: Interfaces::PowerPortDef
    direction: in
  - name: telemetryOut
    type: Port
    typedBy: Interfaces::TelemetryPortDef
    direction: out
```

## Connections (`connections:`)

Internal connections between ports, declared on PartDef or Part files.

```yaml
connections:
  - from: avionics.telemetryOut
    to: telemetryOut
    typedBy: Interfaces::TelemetryConnectionDef
```

## Binding connections (`bindingConnections:`)

Binds two features to be identical (equality connector).

```yaml
bindingConnections:
  - left: airframe.telemetryOut
    right: telemetryOut
```

## Traceability fields (Requirements)

| Field | Description |
|---|---|
| `name` | Short human-readable label — free prose (spaces/punctuation allowed) |
| `status` | `draft` · `review` · `approved` · `implemented` · `verified` |
| `reqDomain` | `system` · `hardware` · `software` |
| `silLevel` | IEC 61508 SIL 1–4 |
| `asilLevel` | ISO 26262 ASIL A–D |
| `derivedFrom` | List of parent REQ-* IDs |
| `breakdownAdr` | Qualified name of the accepted ADR that justifies this derivation |
| `decompositionKind` | ASIL D / SIL 4 decomposition argument: `independent` · `redundant` · `diverse` (§22.3; siblings must satisfy distinct elements — `E865` — and number ≥2 — `W860`) |

## Native element fields (ReviewRecord, TradeStudy, PlanningItem, budget)

These id-identified native types carry their own field sets (full schema in [Element Types](elements.md) and `syscribe spec fields`):

| Type / field | Description |
|---|---|
| `ReviewRecord` (`RR-*`) | `reviewType`, `reviews:` (covered elements), `items[].disposition`, `recordedAt:` (URI to the external review — keep records thin), `reviewDate`, `reviewedBy` (§19) |
| `TradeStudy` (`TRD-*`) | `criteria:` (`weight` + `direction`), `alternatives:` (optional `element:`), `scores:` matrix, optional `objective:` / `decision:` (§15) |
| `PlanningItem` (`PI-*`) | `status` (`todo`/`in_progress`/`blocked`/`done`, required), `itemType` (`bug`/`task`/`feature`, optional), `priority` (`urgent`/`high`/`medium`/`low`, optional, absent = `medium`, `E729` otherwise; `next` orders by the effective priority inherited from the open work waiting on the item — GH #622, `ADR-SYS-PLANITEM-002`), `parent:` (single scalar — strict single-parent tree, not a DAG), `achieves:` (one or more `Requirement`s; required on a top-level item with no `parent:`), `blockedBy:` (one or more elements it's waiting on, resolved permissively like `evidence.ref:`; dangling/cycle are errors, non-empty while not `status: blocked` is a warning), `assignedTo:` (single Unix-style username — `^[a-z_][a-z0-9_-]{0,31}$`, always format-checked; also checked against the `[users]` roster in `.syscribe.toml` when that roster is non-empty, else roster membership is dormant), `evidence:` (list of duck-typed `ref:`/`path:`/`commit:` entries — `commit:` is a 7–40 hex git hash checked against the history, `E728`, with an optional `repo: <dir>` naming the git repository that holds it (a submodule or a sibling checkout, relative to the repository root; GH #588; a `repo:` that is not checked out is the warning `W334`) — each with an optional waiving `rationale:` and an optional `criterion:` naming the acceptance criteria it proves; required on a leaf item once `status: done`), `acceptance:` (optional `{id: A<n>, text}` list of what the item must deliver; a `done` item must meet each through evidence naming it, `E737`; GH #624, `ADR-SYS-PLANITEM-003`), `claimedBy:`/`claimedAt:` (advisory ownership markers for concurrent multi-agent work, never themselves format-validated — set/cleared by `syscribe claim`/`syscribe release`, not hand-authored) (`ADR-SYS-PLANITEM-001`) |
| `CalculationDef` budget | `bodyLanguage: budget` + `body:` (restricted arithmetic over inline attribute values) and `evaluate:` (a `ConstraintDef` bounding the result) (§22.2) |

## State machine transitions (`StateDef`/`State`)

The canonical transition schema (§8.8.3) is `source` / `target` / `accept{payload,via}` / `guard` / `effect`, authored either nested under a `subStates:` entry (implicit source) or top-level (explicit `source:`); `isInitial`/`isFinal` mark the initial/final substates. The legacy `from`/`to`/`trigger` keys are accepted as aliases but **deprecated** (`W075`). Hierarchy/region-aware completeness checks are `W070`–`W079`.

## Traceability fields (TestCases)

| Field | Description |
|---|---|
| `name` | Short human-readable label — free prose (spaces/punctuation allowed) |
| `status` | `draft` · `review` · `approved` · `active` · `retired` |
| `testLevel` | `L1` (unit) through `L5` (HIL) |
| `verifies` | List of REQ-* IDs verified by this test case |
| `testFunctions` | List of test-function names — each entry either a plain string or a `{function, scenario}` mapping. `function` is looked up in the TestCase's `sourceFile:` (W009 if absent); `scenario` must match a `Scenario:` title in a ```` ```gherkin ```` block of the body (E106) |

## TestPlan fields (`type: TestPlan`)

A `TestPlan` (stable `TP-*` id) groups reusable TestCases by product and scope.

| Field | Description |
|---|---|
| `name`, `status` | Required; `name` is free prose; status `draft` · `review` · `approved` · `active` · `retired` |
| `scope` | Recommended `unit·smoke·integration·hil·certification·security·regression` (other → `W610`); discriminates plans over the same config |
| `configurations` | A `Configuration` id or list of ids — the product variant(s) the plan is for; absent = config-agnostic. Each must resolve (`E606`) |
| `demonstrates` | Optional list of goals/requirements the plan is evidence for (`E603` if unresolved); not required |
| `testCases` | Explicit `TC-*` members (`E601` if not a TestCase) |
| `conditions`, `minUnits`, `mode`, `points` | Optional required coverage of the plan: condition axes and points, distinct units per point, how the axes combine (`each`/`product`) or an explicit point list (`E607`, `E608`) |
| `runsOn`, `requiresCapabilities` | Optional `TestEnvironment` id(s) the plan executes on (`E894`) and the capabilities it needs (`W891` when the rig lacks one); also valid on a `TestCase` |
| `selection` | Additive query: `testLevels` (L1–L5, `E602`), `domains` (system/hardware/software, `E605`), `tags` |

Effective members = `testCases` ∪ `selection` matches. Surfaced by `testplan` and the `--plan TP-X` lens on `matrix`/`verification-depth`/`audit`. Codes `E600`–`E606` / `W610`–`W616` in the [Rule Reference](../validation/rules.md).

## Multi-repository composition (`repoImports:`, §14)

A Package `_index.md` may mount a sub-tree from a peer repository declared in the `[repos]` table of the model-root `.syscribe.toml`. Cross-repo references resolve against the local model first, then each repo in declaration order (global stable ID or qualified name).

| Field | Description |
|---|---|
| `repoImports` | List of `{repo, qname, as}` mappings. `repo` is an alias from `[repos]` (`E513` if unknown); `qname` is the element/package to import (`E514` if unresolved in that repo); `as` is the optional local mount name (defaults to the last `qname` segment). |

```yaml
type: Package
name: Integration
repoImports:
  - repo: brakes
    qname: BrakeSystem
    as: Brakes
```

Validation rules `E510`–`E515`/`W510`–`W512` are active only when `[repos]` is configured — see the [Rule Reference](../validation/rules.md#multi-repository-composition-e510e515-w510w512-w514-14) and the [Multi-Repository Composition guide](../model-guide/multi-repo.md). A pinned repo (`ref:`) whose `HEAD` has drifted raises `W511`; a submodule peer whose `ref:` disagrees with the parent's gitlink raises `W512`. Gate CI on a reproducible composition with `validate --deny W511 --deny W512`. CLI: `repos list|status|sync`.

## Implementation trace (`implementedBy:`)

`Part`/`PartDef`/`Interface`/`InterfaceDef` elements may link to the source artifact(s) that realise them, closing the V-model leg `Requirement ─satisfies→ Architecture ─implementedBy→ Code ─verifies→ Test`.

| Field | Description |
|---|---|
| `implementedBy` | String or list of paths to the implementing source. Valid on `Part`, `PartDef`, `Interface`, and `InterfaceDef`. Resolved like a TestCase's `sourceFile` (model-/repo-relative, `model:`/`repo:` prefixes, absolute, `file://`, remote `scheme://`). A missing **local** path on a non-`draft` element emits **W023** (§12.8); remote URIs are accepted as external pointers. Opt-in, draft-suppressed, gate with `--deny W023`. |

```yaml
type: PartDef
satisfies: [REQ-SCHED-001]
implementedBy:
  - src/scheduler/mod.rs
  - repo:src/scheduler/bitmap.rs
```

## User-defined links (`links:`, §12.10)

Any element may carry project-defined relationships under a single `links:` map. Link types are declared per project in `[linkTypes.<name>]` tables of the model-root `.syscribe.toml` — list them with `syscribe -m <root> link-types`.

| Field | Description |
|---|---|
| `links` | Map from a declared link-type name to one reference or a list of references (stable id or qualified name, resolved like `satisfies:`). The holding element is the source (§12.1); the declared `inverse` is computed, never authored. An undeclared key is `E630` (the message lists the declared types); a malformed shape `E631`; a dangling target `E632`; declared source/target type, cardinality and acyclicity constraints raise `E633`–`E636`/`W631`. Never raises `W047`. |

<!-- syscribe-example: config="link-types.toml" -->
```yaml
type: PartDef
name: WatchdogMonitor
domain: software
links:
  mitigates: [REQ-BRK-002, REQ-BRK-003]
```

See the [Link Types guide](../model-guide/link-types.md) for declaring types, `extends`/`relax`/`coverage`, and the `follow` command.

## Diagram fields

| Field | Description |
|---|---|
| `diagramKind` | `BDD` · `IBD` · `StateMachine` · `Sequence` · `Requirement` · `Mermaid` · `PlantUML` |
| `subject` | Qualified name of the element this diagram depicts |
| `shapes` | YAML mapping of shape-id → shape descriptor |
| `edges` | YAML mapping of edge-id → edge descriptor |
| `layout` | YAML mapping of shape-id → `{x, y, w, h}` |
| `svgMode` | `inline` (default — SVG embedded in a fenced ```` ```svg ```` block in the body) · `companion` (composed-SVG workflow: the body `<img>`-links a companion `.svg` file named by `svgFile:`) |

See [Diagrams](diagrams.md) for full shape and edge schemas.

## Operations (`operations:`)

Callable operations and async receptions on PortDef, InterfaceDef, ConnectionDef.

See [Operations](operations.md) for the full schema.

## Variability / product-line fields (§9)

Opt-in: ignored when the model declares no `FeatureDef`. See the [Variability guide](../model-guide/variability.md).

| Field | Applies to | Description |
|---|---|---|
| `appliesWhen` | any element (incl. `TestCase`) **or a `Package`** | Boolean expression over `FeatureDef` qualified names (`and`/`or`/`not`/parens; bare QName or list = AND). The element is active only in variants where it holds. On a `Package` it gates the whole subtree transitively (effective condition = own, else nearest ancestor package's); at most one declaration per path (`E228`), empty gated package → `W026`. |
| `groupKind` | `FeatureDef` | How this feature's **children** are grouped: `optional` · `alternative` (XOR) · `or` · `mandatory` (legacy shorthand for a mandatory member) |
| `mandatory` | `FeatureDef` | Boolean **membership** vs the parent, orthogonal to `groupKind`: `true` = selected whenever the parent is (or always, if top-level). Lets a node be both `mandatory: true` and `groupKind: alternative` (a mandatory XOR group). |
| `cardinality` | `FeatureDef` (or/alternative) | Selected-children bound, e.g. `"1..*"` |
| `parentFeature` | `FeatureDef` | Explicit parent (else inferred from directory nesting) |
| `requires` | `FeatureDef` | Qualified names of features that must also be selected |
| `excludes` | `FeatureDef` | Qualified names of features that must not be co-selected |
| `parameters` | `FeatureDef` | Typed parameters: each `{name, type, unit, range:"min..max", enumValues, default, isFixed, isRequired, value, derivedFrom, drives, bindingTime, latestBindingTime, fallback, consumedBy, buildVar}` (§9.7). A `range` may be one-sided (`"lo.."`, `"..hi"`). `drives:` pushes this parameter's value into the dotted parameters it names (§9.7 *Parameter propagation*); `derivedFrom:` computes it from an expression; `bindingTime`/`latestBindingTime` give the window in which it is bound (§9.7 *Binding time*) |
| `featureTree` / `crossTreeConstraints` | `FeatureModel` | The whole feature tree on one sheet as a flat, dot-named list, and its `requires:`/`excludes:` edges in one section (§9.6a) |
| `buildExports` | `FeatureDef`, `featureTree:` entry | Build variables the feature sets: each `{var, whenSelected (default 1), whenDeselected}` (§9.10a; [Build System Integration](../model-guide/build-export.md)) |
| `exports` | catalogue `Package`/`LibraryPackage` `_index.md` | The features and dotted `<feature>.<param>` parameters an upper tier may name (`E524`/`E525`, §14.7) |
| `featureModel` | `Configuration`, `FeatureDef` | Qualified name of the feature-model package |
| `features` | `Configuration` | **Map** of `<FeatureDef qname>: true/false` (the selection; a feature not named takes its value from the **effective selection** — implied by a selected child, a mandatory member of a selected parent, or inherited through `derivedFrom:` — otherwise it is deselected; `ADR-SYS-CFGVAL-002`) |
| `parameterBindings` | `Configuration` | Map of `<FeatureDef qname>.<param>: <value>` (dotted member, e.g. `Payload::Camera.resolution: 4K`; a `::<param>` key is E222). Resolves transitively through `subConfigurations:` at any depth (§14.7). |
| `derivedFrom` | `Configuration` | One base `Configuration` this one extends: its effective `features:` and `parameterBindings:` are inherited, own entries win (§9.8 *Configuration inheritance*) |
| `overrides` | `Configuration` | The inherited decisions changed on purpose, each a feature or `<feature>.<param>` key; an unlisted override is `W234`, a stale entry `W235` (§9.8) |
| `bindingStage` / `parameterNarrowing` | `Configuration` | The binding-time stage this Configuration binds at, and the narrower `range:`/`enumValues` it leaves for later stages (§9.8 *Staged configuration*) |
| `buildOverrides` | `Configuration` | Map `<build variable>: <value>`, applied last by `build-config`; not inherited (§9.10a) |
| `subConfigurations` | `Configuration` | String or list of `Configuration` id/qnames this one consolidates — local or via `[repos]` (§14.7, `ADR-SYS-HPLE-001`); see the [Multi-Repository guide](../model-guide/multi-repo.md) |
| `parameterConstraints` | package `_index.md` | List of cross-feature constraints `{id, expression, severity, appliesWhen}` |
| `tags` | any element | Free-text labels; filter with `--tag` (orthogonal to the feature model) |

A `Configuration` requires `id` (`CONF-*`), `name`, `status`, and `featureModel`. Validation codes for these fields are in the [Rule Reference](../validation/rules.md) (PLE errors `E2xx`, projection `E226`/`E227`, warnings `W01x`–`W022`).

## Project element types (`[types.<Name>]`, §12.10a)

A `type:` may name a type the project declares in `[types.<Name>]` of `.syscribe.toml` — an id prefix, a
status lifecycle, typed fields with units, ranges and expiry, and the links it may hold. Its declared fields are
written under `custom_fields:` and checked against their declared type (`E770`); an undeclared key is `W771`.
`syscribe types` lists the declared vocabulary, `syscribe help <Type>` and `syscribe template <Type>` show one. See
[User-Defined Element Types](../model-guide/user-types.md).

## Recurrence (`recurs:`, `completions:`, `repeats:`, §12.15)

| Field | Applies to | Description |
|---|---|---|
| `recurs` | `TestCase`, `PlanningItem`, `ReviewRecord`, a declared type with `recurs = true` | The period (`P1Y`, `monthly`, `every 6 weeks`) or a map `{every, on, since, grace, lead, until}` (`E780`) |
| `completions` | a recurring `PlanningItem` or declared-type element | The occurrence log: `{date, outcome?: done\|skipped\|failed, by?, evidence?, note?}` (`E781`) |
| `repeats` | `ReviewRecord` | The first record (carrying `recurs:`) of the review this one repeats (`E782`) |

An expiry date is a declared `date` field with `expires = true`, `TestEnvironment.calibrationDue` or
`ResidualRisk.expires`. `syscribe due` lists the agenda; plain `validate` checks only the shape, `validate --as-of
<date>` adds the dated findings. See [Recurring Checks and Expiry Dates](../model-guide/recurrence.md).

## Custom fields (`custom_fields:`)

| Field | Description |
|---|---|
| `custom_fields` | On any element: a flat map of `string → scalar` or `list-of-scalars` for user-defined data. Freeform keys; serialised sorted. A value that is not a scalar/list-of-scalars warns `W041`. Query with `--where custom.<key>` on `ls`/`find`/`list`; rendered read-only by `show` and the web detail panel. See [Custom Fields](../model-guide/custom-fields.md). |

