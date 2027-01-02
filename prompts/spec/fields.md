# Syscribe Frontmatter Field Reference

The frontmatter fields the parser recognises. Optional unless marked **required**.
`serde(rename_all = "camelCase")` — use camelCase in YAML. Any other top-level key is kept
but warned `W047` (unknown key) — put project-specific data under `custom_fields:`, computed
values under `derive:`, and project-declared relationships under `links:` instead. Reverse
indices (`verifiedBy`, `derivedChildren`, `children`, …) are
computed by the tool and never authored.

## Identity and classification

| Field | Applies to | Type | Default | Notes |
|---|---|---|---|---|
| `type` | All | string | **required** | Element type from the type inventory |
| `name` | **All** | string | filename stem (name-identified) | The single human-readable label on **every** element type. For name-identified types (SysML structural, `Package`, `Diagram`, `FeatureDef`) it is only a label: the QName segment is the file/directory stem (which `W042` checks as a basic name), and a `name:` differing from the stem is `W058`. For id-identified types (native Req/TC/TP/Config/ADR/safety/security) it is **required** free prose — spaces/punctuation allowed, `W042` does not apply. |
| `shortName` | All | string | absent | Abbreviated name for display |
| `qualifiedName` | All | string | absent | Never an identity override — the qname is always path-derived. Only meaningful on a §3.10 locale variant (with `locale:`), where it names the documented element (`E026` if unresolved); elsewhere a differing value is `W049` and ignored |
| `visibility` | All | string | `public` | `public` or `private` |
| `id` | id-identified types + `FeatureDef` | string | **required** | Stable opaque ID matching the type's pattern. **Mandatory `FEAT-*` id on `FeatureDef`** too (E201 if missing) — a feature stays name-labelled but must carry a stable id. |
| `title` | — | — | — | **REMOVED.** No longer a label field on any element; use `name`. A stray `title:` on any element is error `E025`. |
| `status` | id-identified types (Req/TC/TP/ADR/Config/Baseline/PlanningItem/RR/TRD/Zone/Conduit/most safety & security types) | string | **required** | Lifecycle status; vocabulary is per type (`syscribe template <Type>` shows it) |
| `extRef` | All | string or list | absent | External reference(s) — this element represents an artifact in another tool (DNG, a SysML tool). Opaque (URI or `tool:id`). Look up with `extref <ref>`; duplicate across elements warns `W028`. Not a model cross-ref target. |

## Classification flags

| Field | Applies to | Type | Default |
|---|---|---|---|
| `isAbstract` | All | bool | `false` |
| `isVariation` | Def/Usage | bool | `false` |
| `isVariant` | Usage | bool | `false` |
| `isComplete` | Usage, Package `_index.md` | bool | absent — opt-in: the usage (every usage beneath the package or the usage) gives every mandatory inherited attribute a value, every mandatory reference a target and every mandatory part/item/port enough usages, else W685 |
| `realisedAt` | Def/Usage | string | absent — on a SysML definition or usage (not a requirement, concern, view or metadata kind: `W047`); the latest stage of `binding-times` at which the element's realisation accepts a variability decision (`compile` #ifdef, `load` read at boot, `runtime`); inherited via `typedBy:` then `supertype:`; unknown stage `E230`, elsewhere `W047`; checked against what it consumes: `E765`/`W758`/`E766` (§9.10a) |
| `isIndividual` | Occurrence | bool | `false` |
| `isReadonly` | Usage | bool | `false` |
| `isDerived` | Usage | bool | `false` |
| `isEnd` | Usage | bool | `false` |
| `isPortion` | Occurrence usage | bool | `false` |
| `isReference` | Usage | bool | `false` (on an `Attribute`: a kindless SysML `ref x : T;`) |
| `isComposite` | Usage | bool | `true` |
| `isConstant` | Usage | bool | `false` |
| `isOrdered` | Usage | bool | `false` |
| `isNonunique` | Usage | bool | `false` |
| `isConjugated` | Port | bool | `false` |
| `isParallel` | StateDef/State | bool | `false` |
| `isAsserted` | Constraint | bool | `false` |
| `isNegated` | Constraint | bool | `false` |
| `isSemantic` | MetadataDef | bool | `false` |
| `isDeploymentPackage` | PartDef/Part | bool | `false` |
| `range` | AttributeDef | string | absent | Numeric interval of the type's values: `lo..hi`, `[lo, hi)`, … (GH #366); `*` is an open end with a round bracket — `[0, *)`, `(*, 85]`, `0..*`, `*..85` — checked on the given end only (`[0, *]` and `inf` are `E680`; a subtype may close an open end, never open a closed one, `E683`; GH #628); also bounds a literal event payload value of an `ItemDef` field it types (`E935`, GH #571) |
| `pattern` | AttributeDef | string | absent | Regular expression a string value must match in full (GH #366) |
| `default` | AttributeDef | any | absent | Value taken when none is given; must satisfy `range`/`pattern` (GH #366). May be bound to a feature parameter, `"{{Features::F.p}}"` (§9.10, GH #601) |
| `ram`, `flash`, `nvm`, `stack` | PartDef/Part | size | absent | Static memory a software part uses; `stack` counts toward RAM (GH #368) |
| `ramCapacity`, `flashCapacity`, `nvmCapacity` | PartDef/Part | size | absent | Memory a hardware part offers (GH #368) |
| `period`, `deadline` | PartDef/Part | duration | absent | Timing of a software part, e.g. `10 ms`; with `wcet` it is a task (GH #368) |
| `priority` | PartDef/Part | integer | absent | Scheduling priority of a software part (GH #368); on a PlanningItem the key is `urgent`/`high`/`medium`/`low` (see PlanningItem fields) |
| `cpuMargin` | PartDef/Part | percent | absent | Percentage of the schedulability bound a hardware part's tasks may use; opts in to the CPU check (GH #368) |
| `scheduling` | PartDef/Part | `edf`\|`rate-monotonic` | `edf` | Schedulability bound of a hardware part (GH #368) |
| `margin` | PartDef/Part | percent | `[budgets] margin`, else 100 | Percentage of capacity that may be used (GH #368) |
| `kind` | ArchitectureRule | string | **required** | `forbid-dependency`, `independence`, `allow-only`, `layering` or `max-depth` (GH #369) |
| `layers` | ArchitectureRule | list | required for `layering` | The layers, top first |
| `maxDepth` | ArchitectureRule | integer | required for `max-depth` | Longest allowed dependency chain |
| `waivers` | ArchitectureRule | list | none | `{element, rationale, expires}`; suppresses findings on `element` until `expires` (YYYY-MM-DD), judged only under `validate --as-of <date>` (`W664`; plain `validate` applies every waiver) |
| `layer` | PartDef/Part | string | absent | The architecture layer of the part; also a selector key (GH #369) |
| `level` | PartDef/Part | enum | absent | Design level of a software part: `component` or `unit`; a non-draft unit must be traced to code, a requirement, an L1 test and a component (GH #371) |
| `deploymentKind` | PartDef/Part | enum | absent | Makes the part a deployment node: `soc`, `core`, `partition`, `container`, `process`, `thread` (GH #370); drawn by `diagramKind: Deployment` (GH #567) |
| `replicated` | PartDef/Part | bool | false | A software part deliberately deployed on several nodes (GH #370) |
| `from` | ArchitectureRule | map | required except for `layering`, `max-depth` | Selector of the components the rule starts from: `package` (qname prefix), `tag`, `domain`, `stereotype`, ANDed |
| `to` | ArchitectureRule | map | required for `forbid-dependency`, `independence`, `allow-only` | Selector of the components the rule is about (same keys as `from`) |
| `via` | ArchitectureRule | list | `[connections, typedBy, allocations]` | Edge sources that count: `connections`, `typedBy`, `allocations`, and the opt-in `performs` (an action owned by another component) and `operations` (an operation call to a component that provides it) (GH #566) |
| `profile` | Package | bool | `false` | `true` marks a stereotype profile; enabled by `[metadata] profiles` (`W316`) |
| `version` | Package | string | absent | The version of a stereotype profile |
| `checks` | MetadataDef | list | absent | Expressions run on every carrier: a string, or `{expr, message, severity: error\|warning}` (`E650`/`W650`) |
| `autoApply` | Package (profile) | list | absent | Rules `{select: {type, where}, apply: {type, key: value}}` deriving stereotype applications |

## Typing and specialization

| Field | Applies to | Type | Default |
|---|---|---|---|
| `supertype` | Def | string or list | absent |
| `typedBy` | Usage | string or list | absent |
| `subsets` | Usage | list | absent |
| `references` | Usage | list | absent — SysML reference subsetting (`references X` / `::> X`); resolved like `subsets:` (`E112`); `W047` on a non-usage |
| `crosses` | Usage | list | absent — SysML cross subsetting (`crosses X` / `=> X`); resolved like `subsets:` (`E112`); `W047` on a non-usage |
| `redefines` | Usage | list | absent |
| `conjugates` | PortDef | string | absent |
| `variantOf` | Part/Usage | string | absent |

## Structure

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `multiplicity` | Usage | string | Quoted: `"1"`, `"0..*"`, `"0..1"`, `"1..*"` |
| `direction` | Port, Parameter | string | `in` · `out` · `inout` |
| `features` | Def/Usage | list | Inline attribute/port/sub-element declarations |
| `connections` | PartDef/Part | list | `{from: a.p, to: b.q}` port bindings; an entry read from an anonymous SysML v2 `interface` usage may hold that usage's flows as `flowConnections:` (GH #569) |
| `flowConnections` | PartDef/Part | list | Flow connection bindings |
| `successionConnections` | ActionDef/Action, case types | list | Temporal ordering bindings; an endpoint is a step, control node, `start`, `done` or a child (`E116`) |
| `bindingConnections` | Def/Usage | list | Equality bindings |
| `performs` | PartDef/Part | list | Action usages performed by this part |
| `exhibitsStates` | PartDef/Part | list | State machines exhibited by this part |
| `ends` | ConnDef/IntfDef | list | Connection end declarations |
| `timeSlices` | OccurrenceDef | list | Time slices |
| `snapshots` | OccurrenceDef | list | Snapshots |

### Writing a `features:` entry (ADR-SYS-FMT-001)

One way to say each thing:

- **Kind and type.** `type:` names the usage kind (`Part`, `Port`, `Attribute`, `Item`, `Action`, …; default `Attribute`); `typedBy:` names the definition or value type (`ISQ::MassValue`, `Battery`). `type: <a type>` is W066 and is read as `typedBy:` — write `typedBy:`.
- **Inferred value type.** A valued entry with no type takes one from its value: `ScalarValues::Real` with a `unit:`, else `Integer`, `Real` or `Boolean` by the literal. A string value (expression or text) stays untyped. `show` marks it "(inferred)"; `export-sysml` writes it (REQ-TRS-FMT-001).
- **Redefinition by name.** An entry with the same `name` as a feature inherited through `supertype:`, `typedBy:` or `subsets:` redefines it and inherits its type: in a specialization, write `{name: capacity, value: 100, unit: Ah}`. Write `redefines:` only when the name changes. A restated type that is not the inherited type or a specialization of it is W069; narrowing multiplicity wrongly is W068. `show` marks the type "(inherited from …)"; `export-sysml` writes `:>> capacity` (REQ-TRS-FMT-004).
- **Values are checked against the effective type.** A value is checked against the feature's own `typedBy:`, else the type of the feature it redefines or subsets (GH #599, spec §8.5.4): range/pattern (E682; a `range:`/`pattern:` on the entry narrows its type in place, E683 if it widens), enumeration literal (E684), reference — on an `isReference: true` feature or one typed by a `PartDef`/`ItemDef`/`PortDef`/…, a qualified name or id optionally followed by `.feature` — that resolves (E685) to an element of the right type (W684, also for `subsets:`), and the number of values against the multiplicity, default `1` (E686). A list is checked member by member.
- **Units.** `unit:` takes a symbol (`kg`, `SI::kg`, `W/(m*K)`). A near miss of a known unit (`kgg`) is W057 with a did-you-mean hint; other domain units (`USD`, `percent`) stay permissive. Declare project units in `.syscribe.toml`: `[units]` `kWhr = "kilowatt-hour"` (REQ-TRS-FMT-002).
- **Variations and stereotypes.** `isVariation: true` on an entry makes its nested entries its variants; a redefinition chooses one by `value: <variant>`, `typedBy:` a variant's type or `subsets:` a variant — anything else is E688. A usage owned by a variation must be `isVariant: true` and a variation definition cannot specialise a variation (E687). `metadata:` on an entry is checked like an element's (E317, W045, E322–E327) and counted by `meta`.
- **Completeness.** `isComplete: true` on a usage (or a package `_index.md`) asks for a value for every inherited attribute with lower bound ≥ 1: W685 lists the missing ones, including those of its inline part/item/port entries by path (`rx.id`) (REQ-TRS-USAGE-009). It also lists each mandatory reference with too few distinct targets (`value:`, `references:`) and each mandatory part/item/port with too few usages: a child element or entry counts for feature `F` only when it has `subsets: [F]`, `redefines: F` or the name `F`, adding its own lower bound (or `F`'s, when it states no `multiplicity:`); one with only a type counts for nothing. Child usage elements of a complete usage are complete unless they say `isComplete: false` (REQ-TRS-USAGE-010..012). More usages than `F`'s upper bound is W686, complete or not (REQ-TRS-USAGE-013).
- **Keys.** An unknown key in an entry is W047 (it would be dropped silently); documentation is `doc:`, not `description:` (REQ-TRS-SCHEMA-003).

## Behavior and calculation

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `parameters` | ActionDef/CalcDef/etc. | list | Parameter declarations: `{name, typedBy, direction, multiplicity?, type?}`; `type:` is the usage kind (`Item`/`Part`, for `in item fuel : Fuel;`), not the type (§8.7.2) |
| `returnType` | CalculationDef/VerificationCaseDef | string | Return type QName |
| `body` | CalculationDef/ActionDef | string | Expression body (opaque) |
| `bodyLanguage` | CalculationDef/ActionDef | string | absent |
| `subActions` | ActionDef/Action, case types | list | Owned sub-actions. On `CaseDef`/`Case`, `AnalysisCaseDef`/`AnalysisCase`, `VerificationCaseDef`/`VerificationCase` and `UseCaseDef`/`UseCase` the three action-flow fields are checked as on an `ActionDef`, never as executable (no `E883`/`E884`/`E887`) |
| `controlNodes` | ActionDef/Action, case types | list | Fork/join/decision/merge nodes |

Sub-action entry keys (spec §8.7.3) beyond `name`/`kind`: `payload`/`via`/`to`/`parameters` (send), `trigger`/`after`/`as` (accept), `operation` (a `SendAction`/`PerformAction` calling `<owner>::<name>`), `timeout` (the call's time limit, a duration as `after:` is, `"50 ms"`; only with `operation:`, else `W938`; malformed `E887`; drawn `{timeout 50 ms}` in a derived sequence, not honoured by the executor yet), `condition`/`loopKind`/`body`/`isParallel` (a `LoopAction`; `loopKind` is `while` (the default), `until`, `for` or `loop` — `loop` repeats with no `condition:`, a condition on it is `E117`, and it is `E887` in an executable action because it never ends; `isParallel: true` is drawn `loop [parallel]`), `then`/`else` (an `IfAction`), `assign`, `typedBy`/`subsets`/`subActions`. Any other key is `W938`.

## State machines

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `entryAction` | StateDef/State | string or map | Behaviour on entry |
| `doAction` | StateDef/State | string or map | Ongoing behaviour |
| `exitAction` | StateDef/State | string or map | Behaviour on exit |
| `isParallel` | StateDef/State | bool | Parallel (orthogonal) region container |
| `variables` | StateDef/State | list | Executable machines: `{name, value, typedBy?, unit?}` data of the machine (`E883`) |
| `initialEffect` | StateDef/State | map | Executable machines: `{assign}` run by the initial transition (`E884`) |
| `subStates` | StateDef/State | list | Nested states, each `{name, typedBy?, isInitial?, isFinal?, isParallel?, entryAction?, doAction?, exitAction?, subStates?, transitions?, appliesWhen?}`. Any other key is **W047**. `appliesWhen` keeps the sub-state, with its nested entries, in the products where the condition holds. |
| `transitions` | StateDef/State | list | Each entry `{name?, source?, target, accept?, guard?, effect?, assign?, internal?, appliesWhen?}`: `accept` is the event/payload, `effect` the action run on the transition. The deprecated spellings `from`/`to`/`trigger` still parse but warn **W075** — prefer `source`/`target`/`accept`. Any other key is **W047**. `appliesWhen` keeps the transition in the products where the condition holds; a transition is never removed because its source or target sub-state is left out (that is **W076** in the product), so gate it together with the sub-state. |

## Executable behaviour, plants and architecture links

Opt-in; nothing changes for a model that does not use them. Narrative and examples: `syscribe spec behaviour`, `spec evidence`.

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `models` | Part/PartDef | list | Architecture elements (`PartDef`/`Part` with a `domain:`) this executable part is a behavioural model of (`E990` unresolved or not architecture) |
| `portMap` | Part/PartDef, or a `features:` usage | map | Executable port → architecture port; `null` exempts a port (`E991`) |
| `abstracts` | Part/PartDef | list | What the model leaves out: a port name (exempts `W990`) or a requirement id (the model cannot be evidence for it, `W992`) |
| `fidelity` | Part/PartDef | string | Prose on how faithful the model is |
| `role` | part usage (`features:` entry) | string | `environment` (verification set-up, exempt from architecture correspondence) or `external` (an actor outside the product in a context diagram); `E992` otherwise, never on a port |
| `flowKind` | PortDef, port feature, `connections:` entry | string | What flows (power, signal, command, …); styles diagram edges (spec §8.16.9) |
| `plant` | Part/PartDef | string or map | The part is a plant: `plant: <PlantDef>` or `{def: <PlantDef>, parameters: {…}}` or `{library: <name>, parameters: {…}}`; exclusive with `fmu:` (`E930`) |
| `fmu` | Part/PartDef | map | An FMU as the plant: `{file, fmiVersion, kind, sha256, parameters}`; checked only in a build with the `fmi` feature (`I011` otherwise) |
| `plants` | TestCase | list | The parts that are plants in this scenario run |
| `plantStep` | TestCase | string | Communication step with a unit, e.g. `"10 ms"` |
| `plantConnections` | TestCase | list | Wiring `Plant.variable` ↔ machine variable |

`type: PlantDef` fields: `parameters` (`{name, value}`), `inputs` (`{name, unit, value}`), `outputs` (`{name, unit}`), `states` (`{name, value}`; the initial value fixes the dimension), `equations` (`der(state) = expr`, `output := expr`), `method` (`rk4` default, or `euler`), `maxStep`.

Derived-diagram view fields (`type: Diagram`, spec §8.16.10): `include` (a map of `kinds`, `domains`, `tags`, `features`, `depth`, `members`), `style` (a `[diagram.style.<name>]` table of `.syscribe.toml`), `layout` (pins, plus `flow` and `layers` hints), `depth` (composition levels followed).

## Constraints and expressions

| Field | Applies to | Type | Default |
|---|---|---|---|
| `expression` | ConstraintDef | string | absent |
| `requires` | All | list | absent (entries `{name?, typedBy?, expression?}`; no `name` = anonymous) |
| `assume` | All | list | absent |

## Requirements and cases

| Field | Applies to | Type |
|---|---|---|
| `subject` | Req/Case | string |
| `actors` | Req/UseCase | list |
| `stakeholders` | Req/Viewpoint | list |
| `concerns` | Req/Viewpoint | list |
| `framedConcerns` | RequirementDef | list |
| `derivedFrom` | RequirementDef/Requirement | list |
| `satisfies` | Part/PartDef/etc. | list |
| `implementedBy` | Part/PartDef/Interface/InterfaceDef | string or list |
| `verifies` | TestCase / VerificationCase | list |
| `verifiesElement` | TestCase | list | `PartDef`/`InterfaceDef`/`ActionDef`/`StateDef` verified directly (qname or id); E102 unresolved, E129 wrong kind |
| `verdictExpression` | VerificationCase | string |
| `verdictType` | VerificationCaseDef | string |
| `objectives` | CaseDef | list |
| `result` | CaseDef | string |
| `includes` | UseCaseDef | list |
| `extends` | UseCaseDef | list |
| `extensionPoints` | UseCaseDef | list |

## Native Requirement extra fields

| Field | Type | Notes |
|---|---|---|
| `reqDomain` | string | `system` · `hardware` · `software` |
| `silLevel` | integer | 1–4 (IEC 61508); mutually exclusive with `asilLevel` (W006) |
| `asilLevel` | string | `QM`, `A`–`D` (ISO 26262; `E010` lists them; notation `B(D)` accepted); mutually exclusive with `silLevel` (W006) |
| `plLevel` | string | `a`–`e` (ISO 13849-1) |
| `verificationMethod` | string | `test` · `inspection` · `analysis` · `demonstration` |
| `budgetChecks` | list | `{element, resource: ram\|flash\|nvm\|cpu, maxUtilisation?}` — budgets of `syscribe budgets` that check it; under `verificationMethod: analysis`, all passing verifies it without a TestCase (E694, W694; GH #565) |
| `wcet` | string | Worst-case execution time budget |
| `breakdownAdr` | string | ADR ID/QName for decomposition rationale (required when `derivedFrom` set) |
| `derivedFromSafetyGoal` | string | SafetyGoal ID/QName |
| `derivedFromCybersecurityGoal` | string | CybersecurityGoal ID/QName |
| `reqClass` | string | `stakeholder` · `system` · `derived` — position in the stakeholder/system decomposition (informational, not validated) |
| `requirementKind` | string | `stakeholder` · `system` · `software` · `hardware` · `process` · `regulatory` · `deliverable` (`E022` if other); the last three are not architecture-allocatable (no `W300`/`W302`) |
| `dalLevel` | string | `A`–`E` (DO-178C, `E019`); with `asilLevel` warns `W703` |
| `decompositionKind` | string | ASIL/SIL decomposition argument: `independent` · `redundant` · `diverse` (informational) |
| `decomposedFrom` | string | Original ASIL (A–D) before decomposition; the notation `asilLevel: B(D)` sets it implicitly. `asilLevel` also accepts `QM` (E878, E879) |
| `tags` | list | Free-form tags |
| `amendments` | list | Recorded changes after acceptance/approval (GH #454, §8.17.5): `{date: YYYY-MM-DD, by, reason, ref?, kind: clarification\|scope-change}`; `ref` names an answered question `PI-X#Qn`, an element id (e.g. a `ReviewRecord`) or a commit. Add with `syscribe set <id> amendment.add kind=… reason=… [ref=…] --by <you>`. `E330` malformed or unresolved `ref`; `W325` scope-change without an owner reference; `W324` (opt-in `[traceability] require_amendments`) normative change since acceptance with no amendment. ADR/Requirement only (`W047` elsewhere); excluded from the suspect projection |
| `earsPattern` | string | `ubiquitous` · `event` · `state` · `unwanted` · `optional` · `complex` — the EARS class every obligation sentence must have (GH #586, §8.11.7); `W118` when a sentence differs, `E132` when malformed. Requirement only (`W047` elsewhere) |
| `lintWaivers` | list | Requirement-lint findings judged acceptable (GH #586, §8.11.7): `{code: W110–W118, reason, match?, item?, by?}` — `match` limits it to one word or phrase (case-insensitive), `item` to one item (anchor or number). Add with `syscribe set <id> lintWaiver.add code=… reason=… [match=…] --by <you>`. `W119` malformed or stale; refused to an agent with `[reqLint] human_waivers = true`. Requirement only (`W047` elsewhere); excluded from the suspect projection |

## Native TestCase extra fields

| Field | Type | Notes |
|---|---|---|
| `testLevel` | string | **required** — `L1` (unit, hosted) · `L2` (property-based/fuzz, hosted) · `L3` (formal proof) · `L4` (integration, emulator) · `L5` (hardware-in-the-loop). Tool semantics: `L1`/`L2` are leaf-level; `L3`–`L5` count as integration-level for a parent requirement's `W305`; `L5` is what `asilLevel: D` (`W702`) and a `wcet:` budget (`W029`) need |
| `securityTestMethod` | string | optional (ISO/SAE 21434 §13.3) — `fuzz` · `penetration_test` · `security_regression` · `vulnerability_scan` · `threat_modeling` (W809 if other). Orthogonal to `testLevel`; lets `verification-depth`/`matrix` distinguish security-method tests from functional ones |
| `sourceFile` | string | Path relative to model root (W004 if not found) |
| `testFunctions` | list | Each entry a function-name string or `{function: name, scenario: "title"}` |
| `coversVariability` | list | Late-bound features (FEAT id / qname) and parameters (`<feature>.<param>`) whose declared range or values this test exercises; clears the late-bound safety rule `W753` for a requirement it verifies; an entry naming nothing is `W754` (§9.8) |
| `coverageTarget` | string | `statement` · `branch` · `MCDC` (`E021`) |
| `transferable` | bool | optional, default `true` — `false` opts the TestCase out of evidence transfer across variants (`ADR-SYS-EVXFER-001`, `[results] transfer`): its results never count for another Configuration, and `W618` does not compare them. For a test whose outcome depends on something the model does not capture (calibration data loaded at run time). A non-boolean is `W619` (read as false); on any other type it is `W047` |
| `tags` | list | Free-form tags |

## Native TestPlan fields

| Field | Type | Notes |
|---|---|---|
| `scope` | string | `unit`·`smoke`·`integration`·`hil`·`certification`·`security`·`regression` (`W610` if other) |
| `testCases` | string or list | Explicit member TestCases (id/qname) |
| `selection` | map | Additive query `{testLevels, domains, tags}` unioned with `testCases` |
| `conditions` | map | TestPlan required coverage: axis → list of points `{name, value?}` (`E607`) |
| `minUnits` | integer | TestPlan: distinct units that must pass at each required point (≥ 1, `E607`) |
| `mode` | `each` \| `product` | TestPlan: how `conditions:` axes combine (default `each`) |
| `points` | list of map | TestPlan: explicit required coordinate sets `{axis: point}`; replaces `mode` (`E608` on an undeclared name) |
| `configurations` | list | `CONF-*` variants this plan targets; absent = configuration-agnostic. Results recorded per Configuration (`ingest-results --config`) are judged per listed Configuration; another Configuration's results are ignored |
| `demonstrates` | list | Goals/requirements this plan is evidence for |

## ADR fields (§8.17)

| Field | Type | Notes |
|---|---|---|
| `date` | string | ISO-8601 date the decision was made |
| `deciders` | string or list | Decision-makers: stakeholder `PartDef` qnames or free-text names. Display metadata, not resolved; shown by `show`. ADR-only (`W047` on any other type) |
| `supersedes` | string or list | The `ADR`(s) this one replaces (`E320` unresolved/non-ADR, `E321` cycle, `W313` target not `superseded`, `W314` a `breakdownAdr:` still cites a superseded ADR). `supersededBy` is computed and shown by `show`/`links` |
| `amendments` | list | Recorded changes after acceptance/approval (GH #454, §8.17.5): `{date: YYYY-MM-DD, by, reason, ref?, kind: clarification\|scope-change}`; `ref` names an answered question `PI-X#Qn`, an element id (e.g. a `ReviewRecord`) or a commit. Add with `syscribe set <id> amendment.add kind=… reason=… [ref=…] --by <you>`. `E330` malformed or unresolved `ref`; `W325` scope-change without an owner reference; `W324` (opt-in `[traceability] require_amendments`) normative change since acceptance with no amendment. ADR/Requirement only (`W047` elsewhere); excluded from the suspect projection |

## Glossary fields (`Term`, `Glossary`; §8.11.8)

| Field | Type | Notes |
|---|---|---|
| `id` | string | `TERM-*` (`^TERM(-[A-Z0-9]{2,12})+$`, need not end in a number); required on a per-file `Term`, derived from `name` on a `Glossary` entry |
| `name` | string | The term as written in requirements (free prose); referenced by its plain words — case-insensitive, whole words, a trailing s/es accepted |
| `synonyms` | list | `Term`: other spellings that mean the same; each quietens the lint like the name |
| `acronym` | string | `Term`: the short form, one word; counts as defined for `W116` |
| `avoid` | list | `Term`: words not to use for this concept; each use is `W117`, naming the term |
| `status` | string | `Term`: `draft` · `approved` (default) · `deprecated` |
| `replacedBy` | string | `Term`: the preferred `Term` when this one is deprecated (`W117` names it) |
| `terms` | list | `Glossary` sheet: flat list of `{name, definition, id?, synonyms?, acronym?, avoid?, status?, replacedBy?}`, each exploded into a `Term` with qualified name `<sheet>::<id>`; `definition` becomes the body (`E130`, `E131`; `W048` on another type) |

## PlanningItem fields (§23)

| Field | Type | Notes |
|---|---|---|
| `parent` | string | At most one other `PlanningItem` (strict tree; cycle `E712`) |
| `achieves` | string or list | What this work realises — a `Requirement`, or a `SafetyGoal`/`CybersecurityGoal`/`ADR`/`Argument`/`TestPlan`/`Baseline` — **required** on a top-level item (`E713`–`E715`; `W315` when `done` but the target is still draft/review/proposed) |
| `itemType` | string | `bug` · `task` · `feature` (`E709`) |
| `priority` | string | `urgent` · `high` · `medium` · `low` (`E729`; absent ranks as `medium`). `next` orders by the effective priority — the highest own priority of the item and of the open work waiting on it (`blockedBy:`, a composite on its steps, an unmet ADR blocker on the item that `achieves:` it); computed, never written (GH #622, §23.12). On a software `PartDef`/`Part` the key is the integer scheduling priority instead |
| `blockedBy` | string or list | Any elements it waits on, or a question `PI-X#Qn` it waits to see answered (`E720` dangling, `E721` cycle, `W308` if an element entry is set while not `blocked`; a cited question never raises it) |
| `assignedTo` | string | Unix-style username (`E723`); checked against `[users]` when that roster is non-empty (`E722`) |
| `evidence` | list | `{ref: <element>}`, `{path: <file>}` or `{commit: <sha>, repo?: <dir>}` (7–40 hex, resolved against git — `E728`; GH #455; `repo:` names the git repository holding it, a directory relative to the repository root such as a submodule or a sibling checkout under `repo_root`, GH #588; one that is not checked out is `W334`, not `E728`), each with optional waiving `rationale:` and an optional `criterion:` (an `A<n>` id or a list) naming the acceptance criteria it proves (`E736` when it names one the item does not define); a leaf `done` item needs one valid entry (`E719`). `[planning]` in `.syscribe.toml` can also require a commit on a done leaf (`W321`) and check it touches the item's paths (`W320`) |
| `claimedBy` / `claimedAt` | string | Advisory ownership — set by `syscribe claim <PI> --by <agent>`, cleared by `syscribe release <PI>`; never hand-edit |
| `acceptance` | list of mappings | What the item must deliver: `{id: A<n>, text}` (`E734` malformed, `E735` duplicate id; PlanningItem only, `W335` elsewhere). A criterion is met by an `evidence:` entry naming it with `criterion:` that resolves (a `ref:` to a PlanningItem only once that item is `done`) or is waived; a `done` item must meet each (`E737`, leaf or composite). Add with `set <PI> acceptance.add text=…`; under `[agents]` an agent may add a criterion but not remove or reword one (GH #624, §23.13) |
| `questions` | list of mappings | Inline decisions awaiting an answer: `{id: Q<n>, text, recommended?, status: open\|answered\|deferred, answer?, answeredBy?, answeredAt?, answerBy?: human\|any}` — `answerBy: human` reserves the answer to a person (default `any`, or `human` under `[agents] human_only_answers`; an agent's answer is refused, and `W323` flags one written anyway); record with `set <PI> question.add`, list with `syscribe questions`. PlanningItem only (`W318` elsewhere) |

`status`: `todo` · `in_progress` · `blocked` · `done` (`E708`). `W310`: `done` but the achieved
requirement lacks the W002/W305 verification bar. `W311`: two active items overlap.

## Record fields (Baseline, ReviewRecord, TradeStudy)

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `date` / `approver` / `gitTag` / `gitCommit` | Baseline | string | `gitCommit` captured by `baseline create`; `gitTag` is distinct from the `BL-*` id |
| `frozenScope` | Baseline | map | `{package, config, closureFrom, types, status, tags}`; omit for the whole model |
| `seal` | Baseline | map | `{aggregateHash, elementCount, manifest}` — generated, never hand-edit (`E520`/`E521`) |
| `supersedes` | Baseline | string or list | Earlier `BL-*` (`E522` if unresolved) |
| `reviewType` | ReviewRecord | string | **required** — `design_review`·`requirements_review`·`hazard_review`·`test_readiness_review`·`inspection`·`walk_through` |
| `reviews` | ReviewRecord | list | **required** — elements covered by the review |
| `reviewDate` / `reviewedBy` / `recordedAt` | ReviewRecord | string / list / string | `recordedAt` points to the external review (e.g. a PR URL) |
| `items` | ReviewRecord | list | Action items `{id, description, disposition, closedBy}` |
| `criteria` | TradeStudy | list | **required** — `{name, weight, direction: maximize\|minimize, unit}` |
| `alternatives` | TradeStudy | list | **required** — `{name, element?}` |
| `scores` | TradeStudy | list | **required** — score matrix (alternative × criterion) |
| `objective` / `decision` | TradeStudy | string | Requirement informed / ADR recording the choice |

## IEC 62443 zones and conduits (§13)

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `targetSL` / `achievedSL` | Zone, Conduit, structural elements | int | Security Level `1`–`4` (`targetSL` **required** on Zone) |
| `members` | Zone | list | Parts/PartDefs in the zone |
| `rationale` | Zone | string | Why this SL |
| `fromZone` / `toZone` | Conduit | string | **required** — the two zones connected |
| `protocols` | Conduit | list | Protocols carried |
| `inZone` | PartDef/Part | string | Zone this element belongs to |

## Allocation

| Field | Applies to | Type |
|---|---|---|
| `allocations` | AllocationDef/Package/PartDef | list |
| `allocatedFrom` | `Allocation` element (with `allocatedTo`); on any other element only as a legacy input — it is the derived reverse of `allocatedTo` (§12.9) | string or list |
| `allocatedTo` | Any element — the source being allocated (§12.9 form 1), or an `Allocation` element | string or list |

## Domain and domain-independence

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `domain` | PartDef/Part/etc. | string | `system` · `hardware` · `software` |
| `reqDomain` | native Requirement | string | `system` · `hardware` · `software` |

## Views and rendering

| Field | Applies to | Type |
|---|---|---|
| `expose` | ViewDef | list |
| `rendering` | ViewDef | string |
| `columns` | View, ViewDef | list | The table a document prints of the exposed elements: each a field name or `{field, heading, empty, align, width}` / `{tagPrefix, heading}` (`syscribe help view`) |
| `rows` | View, ViewDef | string | One row per entry of this list inside each element (`questions`, `parameters`, `parameterConstraints`, `features`, …) instead of one per element |
| `where` | View, ViewDef | string | Keep the rows that match: `<field> == <value>`, `<field> != <value>`, `<field>`, joined by `and`/`or`/`not` |
| `sort` | View, ViewDef | string or list | Row order by field; `-field` descending |
| `nest` | View, ViewDef | string | The field naming a row's parent element (`parent`): children follow it, indented |
| `marks` | View, ViewDef | list | `{when, symbol, note}`: flag the rows that match `when` and print the note under the table |
| `caption` / `label` | View, ViewDef | string | Table caption, and the label a document refers to it by (default `tab:<view-name>`) |
| `satisfiedBy` | ViewpointDef | list |
| `methods` | ViewpointDef | list |

## Documents (`type: Document`)

| Field | Type | |
|---|---|---|
| `template` | string | **Required.** The template the document is rendered from; a source path (`repo:doc/main.tex.tmpl`, `model:…`, bare = model root) |
| `rendered` | string | Where the rendered text is written. Default: beside the template, its name without `.tmpl`/`.j2`/`.jinja` |
| `artefacts` | string or list | What a further tool makes of the rendered text (a PDF); `doc build --check` reports one that is missing or older |
| `version` / `audience` | string | Shown to the template as `document.version` / `document.audience` |
| `config` | string | The `Configuration` the document is for, when it is for one variant |

## Diagrams (`type: Diagram`)

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `diagramKind` | Diagram | string | `BDD` · `IBD` · `StateMachine` · `Sequence` · `Requirement` · `FeatureModel` · `FaultTree` · `AttackTree` · `SafetyCase` · `Traceability` · `ZoneConduit` · `ThreatGraph` · `Deployment` · `Component` · `Class` · `Mermaid` · `PlantUML` |
| `subject` | Diagram | string | QName of the element the diagram depicts (W401 if unresolved) |
| `pumlMode` | Diagram | string | Only value: `companion` (E403 otherwise). Generates a `.puml` via `syscribe plantuml`, rendered to SVG by `syscribe plantuml render`. Requires `diagramKind` (E404) and an `<img>` tag in the body (W413); `.puml` must exist (W414). |
| `pumlFile` | Diagram | string | Path to the `.puml` companion source |
| `svgMode` | Diagram | string | `companion` (composed-SVG workflow) · `inline` (embedded SVG in body) |
| `svgFile` | Diagram | string | Path to a pre-rendered SVG companion |
| `shapes` | Diagram | map | Shape-id → `{ref, kind, parent}` (shape `ref:` warns W402 if unresolved) |
| `edges` | Diagram | map | Edge-id → `{source, target, kind}` (source/target warn W403 if not a shape-id) |

## Packaging and imports

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `imports` | Package | list | Import declarations |
| `aliases` | All | list | Alias declarations |
| `filterCondition` | Package, View, ViewDef | string | KerML opaque package filter |
| `dependsOn` | All | list | Dependency edges |
| `sysmlSubmodel` | Package `_index.md` | bool | Ingest the package's `.sysml` files as a native SysMLv2 submodel |
| `foreignFormat` | Package `_index.md` | string | Hand the package subtree to the stdio plugin `[plugins.<alias>]` in `.syscribe.toml` |
| `annotationFormat` / `marker` / `include` / `exclude` | Package `_index.md` | string / regex / globs / globs | Ingest elements from marker comment blocks in source files; mutually exclusive with `foreignFormat`/`sysmlSubmodel` (`W562`) |
| `importedFrom` | Package `_index.md` | string | Imported package (`ADR-SYS-OVERLAY-001`, `syscribe spec import`): every element file of the subtree is a read-only **base file** written by an importer; local fields go in an overlay. The label (`reqif`, `dng`, `polarion`) is provenance only; empty or non-string is `W572` and the subtree is not imported. Not SysMLv2 |
| `repoImports` | Package `_index.md` | list | Multi-repo composition (§14, opt-in): each `{repo, qname, as}` mounts a peer-repo subtree. `repo` is an alias from `[repos]` in `.syscribe.toml` (E513), `qname` the element/package in that repo (E514), `as` the local mount name. Inert unless `[repos]` is configured. |

## Imported requirements and overlays (ADR-SYS-OVERLAY-001)

A base file in an `importedFrom:` package holds only the source-owned fields `type`, `id`, `name`,
`extRef`, the body, and the two optional fields below (a package base also `importedFrom`); any other
field there is `E574`. Every local field lives in the element's overlay (`syscribe help Overlay`,
`syscribe template Overlay`), which is merged into the base at load time.

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `sourceStatus` | Base file in an `importedFrom:` package | string | The source tool's status, kept for provenance. No rule reads it; excluded from the suspect projection and from `baseHash` |
| `origin` | Base file in an `importedFrom:` package | map `{document?, importedAt?}` of strings | Informational import provenance (`import-reqif` writes the ReqIF file name and an RFC 3339 UTC time). Only its shape is checked (`W572`); excluded from the suspect projection and from `baseHash` |
| `overlays` | `type: Overlay` file | string | **Required.** The base it adds to: an imported requirement's stable id, or an imported package's qualified name (exact match; `E570` when nothing matches, `E571` when the target is not an imported Requirement/Package, `E573` when two overlays name it) |
| `baseHash` | `type: Overlay` file | string `blake3:<hex>` | Written by Syscribe when the overlay is created and by `overlay accept` — never by hand. Covers the base's `type`, `id`, `name`, `extRef` and body; a later change to them is `W570` (stale). Absent = unbaselined, silent |
| *(any local field)* | `type: Overlay` file | — | `status` (draft when absent), `reqClass`, `reqDomain`, `appliesWhen`, `derivedFrom`, `breakdownAdr`, `refines`, `links`, `tags`, safety fields, `custom_fields`, `traceBaselines`, `linkProvenance`, `amendments`, … A source-owned field (or `importedFrom`) here is `E572` and ignored. The overlay body is local notes |

## Miscellaneous

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `metadata` | All | list | `{type: MetaDef::Name, <field>: value, ...}`: the metadata definition, then a value for each of its fields |
| `about` | All | string or list | Qualified names or stable ids the body annotates: the file is a §3.10 `about:` comment — its body is attached as a note to every listed element and the file is not an element (`E027` unresolved entry; `W052` any field besides `type`/`name`/`about`/`locale`, a malformed entry, or `about:` on an `_index.md`) |
| `locale` | All | string | BCP 47 tag of the Markdown body. With `qualifiedName:` the file is a §3.10 locale variant: its body is attached to that element as `locale` documentation and the file is not an element (`E026` unresolved target; `W051` duplicate locale, differing `type:`, or any field besides `type`/`name`/`locale`/`qualifiedName`) |
| `rep` | All | string | SysML textual notation representation hint |
| `values` | EnumerationDef | list | **required** |
| `annotates` | MetadataDef | list | Restricts what types this metadata may annotate |
| `itemType` | FlowDef | string | QName of the item type flowing |
| `responsibility` | All work products | string | Accountable party/organisation (ISO 26262-8 §5 DIA/CIA split); drives W038. Opt-in. |
| `testExempt` | Any architecture element | string | Non-empty rationale suppressing W104 (no direct test). |
| `ffiRationale` | PartDef/Part/etc. | string | Freedom-from-interference argument for mixed-criticality on a shared resource; suppresses W034. Opt-in. |
| `traceBaselines` | Any link source | map | `<target id>: blake3:<hex>` — suspect-link baselines written by `suspect accept`; a changed target warns `W090`. A key may also be an item anchor `REQ-X#slug` cited in the body: its hash covers that one item (GH #453). For an element with no `.md` of its own (plugin, annotated-source, SysML v2 submodel), see `elementBaselines` (and `elementLinkProvenance` for `linkProvenance`). Never hand-edit. |
| `elementBaselines` | Package `_index.md` declaring `foreignFormat:`, `annotationFormat:` or `sysmlSubmodel: true`; `FeatureModel` sheet with `featureTree:` | map | `<element qname>: {<target as authored>: blake3:<hex>}` — the suspect-link baselines of the elements the package's plugin, annotation scan or SysML v2 files produce, or of the sheet's `featureTree:` entries, which have no file of their own (GH #573); written by `suspect accept`, read by `W090`/`suspect list`. Elsewhere `W047`; an entry for a qualified name the anchor does not produce is `W097`. Never hand-edit. |
| `linkProvenance` | Any link source | map | `<target as authored>: {method, by?, date?, note?, check?, reviewedBy?, reviewedAt?}` — how the link was asserted (`method`: `manual` \| `agent` \| `imported` \| `inferred` \| `unknown`), an external validator's verdict (`check: {by, verdict: confirmed\|rejected\|uncertain, date?, confidence?, rationale?}`) and the person who reviewed it. Write with `link-review record`/`accept`/`ingest`. `E332` malformed, `W330` no such link, `W331` a review that does not count, `W332` rejected and not reviewed. §3.20. |
| `elementLinkProvenance` | Package `_index.md` declaring `foreignFormat:`, `annotationFormat:` or `sysmlSubmodel: true`; `FeatureModel` sheet with `featureTree:` | map | `<element qname>: {<target as authored>: {method, …}}` — the `linkProvenance:` of the elements the anchor produces, which have no file of their own (GH #575); written by `link-review record`/`accept`/`ingest`, read wherever `linkProvenance:` is. A review in such an element's own source does not count (`W331`). Elsewhere `W047`; an entry for a qualified name the anchor does not produce is `W097`. An agent may not write a review here. §3.20. |

## Custom fields

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `derive` | All | map | Computed fields: `fieldName -> formula string` (§3.18). Evaluated in dependency order; shown under Derived Fields by `show`. Cycle → `E504`; bad formula / non-mapping block / non-string formula → `E505`; unknown `elements["Q"]` → `E506`. Never `W047`. |
| `custom_fields` | All | map | Freeform user metadata: `string -> scalar \| list-of-scalars`. Keys are not validated. Values must be scalars or lists of scalars (nested map → `W041`). Serialised in sorted order. Read-only in UI/`show`. Queryable via `--where custom.<key>[=,=~,~=]<val>`. |

```yaml
custom_fields:
  supplier: Bosch
  partNumbers: [A-1001, A-1002]
```

## Project element types (ADR-SYS-USERTYPE-001)

A `type:` may also name a type the project declares in `[types.<Name>]` of `.syscribe.toml`
(`syscribe -m <root> types`, MCP `element_types`; never invent one — an unknown type is `E005`,
which lists the declared types). Such an element takes the common fields (`type`, `id`, `name`,
`status`, `tags`, `extRef`, `displayOrder`, `custom_fields`, `links`, `metadata`, `appliesWhen`,
`traceBaselines`, `linkProvenance`), its declared fields under `custom_fields:`, the `links:` its
declaration admits and the built-in relationship fields in its `traceLinks`.

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `id` | Any declared type with `idPrefix` | string | Required; `<idPrefix>(-<SEG>)*-<digits>` (`E006`), from `next-id <idPrefix>-<AREA>`; file `<id>.md`. Without `idPrefix` the type is name-identified |
| `status` | Any declared type | enum | One of its `statuses` (default `draft`, `active`, `retired`; `E007`) |
| `custom_fields.<field>` | Any declared type | per declaration | `string`, `integer`, `number` (with `unit`; `"0.5 h"` converts to a declared `min`), `boolean`, `date` (`YYYY-MM-DD`), `datetime` (RFC 3339), `enum` (`values`), `user`; `list`, `required` (`E004` without a `default`), `range`, `pattern`. Ill-typed `E770`; undeclared key `W771`; a former name `W772`. Set with `set <id> custom.<field>=<value>` (checked before writing) |
| `links.<type>` | Any declared type | ref or list | Only the link types in the declaration's `links` (`E771`) |
| `satisfies`, `refines`, `allocatedTo`, `dependsOn` | Any declared type | as built in | Only those in its `traceLinks` (`E771`); any other top-level field is `W771` |

<!-- syscribe-example: skip reason="needs the [types] and [linkTypes] of examples/life/model and its People/Goals elements; that model is validated by TC-TRS-USERTYPE-010" -->
```yaml
---
type: Habit
id: HAB-001
name: Morning run
status: active
custom_fields:
  cadence: daily
  target: 30          # number in min
links:
  keptBy: People::Ana
satisfies: [REQ-LIFE-001]
---
```

## User-defined links (ADR-SYS-LINKTYPE-001)

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `links` | All | map | Instances of project-declared link types: `<linkType>: <ref> \| [<ref>, ...]`. Each key must be a link type declared in `[linkTypes.<name>]` of `.syscribe.toml` (`E630`, which lists the declared types); refs resolve by id or qname like `satisfies:` (`E632`). The element holding the entry is the source (§12.1). Discover the vocabulary with `link-types` / MCP `link_types` — never invent a type. |

```yaml
links:
  mitigates: [REQ-HAZ-001]
  conflictsWith: REQ-SYS-014
```

## Product Line Engineering (PLE) fields

| Field | Applies to | Type |
|---|---|---|
| `appliesWhen` | Any element (incl. TestCase), or a Package | string/list | Boolean expression over FeatureDef QNames: `and`/`or`/`not`/parentheses; a bare QName or a list (AND) also work. Element/TestCase is included only in variants where it holds. A TestCase with no `appliesWhen` runs in every Configuration. On a Package it gates the whole subtree transitively; one declaration per path (`E228`), empty gated package `W026`. Also on an inline `features:`/`connections:`/`flowConnections:`/`bindingConnections:`/`successionConnections:` entry, conjoined with the element's condition and every enclosing entry's (`E209` checks it; `E228` does not apply); same-name `features:` entries so gated are alternatives (`E252`, `W252`, `W253`) (§9.10, GH #601). |
| `featureModel` | FeatureDef/Configuration | string | QName of the catalogue root (normally the `Package` of the features, the one that may carry `exports:`); required on a `Configuration` (`E201`), read by `new` and the browser; it does not scope validity — every Configuration is judged against the whole feature tree (`ADR-SYS-HPLE-002`) |
| `features` | Configuration | map | Feature selections: `<FeatureDef QName>: true/false` (§9.8) |
| `subConfigurations` | Configuration | string/list | **Optional** (§14.7, `ADR-SYS-HPLE-001`). One or more other `Configuration`s this one consolidates — reachable locally or via `[repos]` (peer-native qname, stable id, or `repoImports:` mount path), at any depth. Each entry must resolve to a real, internally-valid `Configuration` (`E516` dangling, `E517` wrong-type, `E518` not internally valid). A leaf tier with no lower tiers to consolidate simply omits it. |
| `parameters` | FeatureDef | list | Typed parameters (§9.7): each `{name, type, range, enumValues, default, isFixed, isRequired, value, buildVar, drives}`. Optional `buildVar:` maps the parameter's bound (or default) value to a named build variable emitted by `build-config`. |
| `buildExports` | FeatureDef | list | **Optional.** Build variable declarations for `build-config`: each `{var, whenSelected, whenDeselected}`. `whenSelected` (default `1`) is emitted when the feature is selected; `whenDeselected` is emitted when not selected, or the variable is omitted when absent. Multiple entries allowed per feature. See E050/W050. |
| `bindingStage` | Configuration | string | the binding-time stage this Configuration binds at — a stage of `binding-times`; absent = unstaged. Unknown is `E751`; binding outside an item's window is `E752`; earlier than the `derivedFrom` base is `E753` (§9.8) |
| `parameterNarrowing` | Configuration | map | `<FeatureDef QName>.<param>` → a narrower `range` string (`"lo..hi"`) or `enumValues` list than the parameter (or an ancestor Configuration) allows; widening is `E755`, a binding outside it `E756` (§9.8) |
| `overrides` | Configuration | list | With `derivedFrom:` (§9.8, GH #626): the inherited decisions this Configuration changes on purpose — feature references or `<feature>.<param>` keys. An own entry that differs from the nearest ancestor naming the key and is not listed is `W234` (gate `--deny W234`); an entry that overrides nothing `W235`; a malformed list or unknown key `E245`. Not inherited. A staged ancestor's decision cannot be overridden (`E754`) |
| `parameterBindings` | Configuration | map | Bind feature parameters: `<FeatureDef QName>.<param>: <value>` (dotted member; validated: E203–E206, E222, W017). A dotted key also resolves transitively through `subConfigurations:` at any depth, using the parameter's ordinary qname (peer-native or through a `repoImports:` mount path) — no new syntax; the cross-tier legality checks are `E519`/`E523`, and the opt-in completeness warning for what's still left open anywhere in the subtree is `W513` (§14.7). |
| `buildOverrides` | Configuration | map | **Optional.** Build variable overrides applied last by `build-config`, after `buildExports` and `parameterBindings`. Use for config-specific variables (version strings, SKU names) not tied to a feature. Wins on name collision. |
| `parameterConstraints` | Package `_index.md` | list | Cross-feature constraints `{id, expression, severity, appliesWhen}` — `expression` is a comparison over dotted refs, `appliesWhen` a boolean predicate; checked by `feature-check` (E213/W014, E221/W025) |
| `groupKind` | FeatureDef | string | child grouping: `optional` · `alternative` · `or` · `mandatory` (legacy member shorthand) |
| `mandatory` | FeatureDef | bool | membership vs parent (orthogonal to `groupKind`): `true` = selected whenever parent is / always at top level |
| `bindingTime` | FeatureDef | string | earliest stage at which the feature's selection may be bound — a stage of `binding-times` (built-in `compile` · `load` · `runtime`; unknown is `E230`); with `latestBindingTime` the *binding window* (§9.7). Parameters carry the same two keys inside their `parameters:` entry |
| `latestBindingTime` | FeatureDef | string | latest stage at which the selection may still be bound; earlier than `bindingTime` is `E750`; alone it means "no later than this" |
| `cardinality` | FeatureDef | string | For `or` groups: `"1..*"` etc. |
| `status` | FeatureDef (also a `featureTree:` entry) | string | **Optional** lifecycle (`ADR-SYS-FEATLIFE-001`): `proposed` · `active` (default when absent) · `deprecated` · `retired`; another value `E007`; not inherited by children. Configuration checks over the effective selection: `W236` deprecated in a review/approved/released one, `W237` proposed in an approved/released one, `E246` retired in any non-retired one; every analysis deselects a retired feature, what that makes dead is `W241` |
| `replacedBy` | FeatureDef (also a `featureTree:` entry) | string/list | **Optional**, only on a `deprecated` or `retired` feature: its successor `FeatureDef`(s) by qname, `FEAT-*` id or (on a sheet entry) dotted tree path; another status, an unresolved/non-feature/retired target or itself is `E258`; `W236`/`E246` name the end of the chain |
| `isFixed` | FeatureDef parameter | bool | Prohibits binding override |
| `isRequired` | FeatureDef parameter | bool | `W017` if unbound in a Configuration |
| `drives` | FeatureDef parameter | string/list | The parameters that take this parameter's value: dotted `<FeatureDef>.<param>` refs (qname or `FEAT-*` id) of the same model. A driven parameter takes the driver's value after its own binding and fixed `value:`, before its `default:`; its `range:` narrows it (`E202`); `E229` checks the windows; provenance `drives <driver>`. `E256` malformed/unresolved (a lower tier's parameter is bound with `parameterBindings:`), `E257` two drivers, a fixed/derived/self-driven parameter, a cycle (§9.7, `ADR-SYS-HPLE-002`) |
| `bindTo` | FeatureDef parameter | string | **Deprecated** (`W256`, still honoured): the dotted parameter this one takes its value from. Write `drives:` on that parameter instead |
| `exports` | Package/LibraryPackage `_index.md` | list | **Optional** lower-tier interface (§14.7, `ADR-SYS-HPLE-002`): the `FeatureDef`s (qname or `FEAT-*` id) and dotted `<FeatureDef>.<param>`s of the package's subtree an upper tier may name; the nearest enclosing declaring package governs. Naming anything else from an upper tier is `E524`; a bad entry is `E525`; on another type `W048`. Absent: everything is visible |
| `featureTree` | FeatureModel | list | Flat list of feature entries; `name:` is a dotted path relative to the sheet, `id:` optional (derived) (§9.6a; `E231`/`E232`) |
| `crossTreeConstraints` | FeatureModel | list | `{feature, requires, excludes}` edges kept in one section (`E233`) |

## Safety analysis fields (ISO 26262 / IEC 61508 / ISO 13849)

Full narrative + rules: `syscribe spec safety`. Integrity levels (`asilLevel` A–D, `silLevel` 1–4, `plLevel` a–e) also apply to `SafetyGoal` and propagate down the trace (`E841`–`E843`, `W808`).

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `severity` | HazardousEvent | string | ISO 26262 `S0`–`S3` |
| `exposure` | HazardousEvent | string | ISO 26262 `E0`–`E4` |
| `controllability` | HazardousEvent | string | ISO 26262 `C0`–`C3` |
| `operationalSituation` | HazardousEvent | string | Operating scenario (free text) |
| `consequence` | HazardousEvent | string | IEC 61508 risk graph `Ca`–`Cd` (alt. to S/E/C) |
| `freqExposure` | HazardousEvent | string | IEC 61508 risk graph `Fa`/`Fb` |
| `avoidance` | HazardousEvent | string | IEC 61508 risk graph `Pa`/`Pb` |
| `demandRate` | HazardousEvent | string | IEC 61508 risk graph `W1`–`W3` |
| `safeState` | SafetyGoal | string | Description of the safe state |
| `ftti` | SafetyGoal | string | Fault-tolerant time interval, number + unit (`ns` `us` `ms` `s` `min` `h`), e.g. `"20ms"` (`E880` otherwise) |
| `hazardousEvents` | SafetyGoal | list | `HazardousEvent` id/QName refs |
| `topEvent` | FaultTree | string | `SafetyGoal` ref (the top event) |
| `missionTime` | FaultTree | string | e.g. `"1e9 h"` |
| `gateType` | FaultTreeGate | string | `AND`·`OR`·`XOR`·`NOT`·`inhibit` |
| `inputs` | FaultTreeGate | list | Input gate/event refs |
| `eventKind` | FaultTreeEvent | string | `basic`·`undeveloped`·`house` |
| `failureRate` | FaultTreeEvent | float | Failure rate /h (≥ 0, E982) |
| `ccfGroup` | FaultTreeEvent | string | Common-cause group name (beta-factor CCF) |
| `ccfBeta` | FaultTreeEvent | float | Beta factor `0.0`–`1.0` (E984) |
| `probability` | FaultTree/Gate/Event | float | Cut-set or top-event probability |
| `entries` | FMEASheet | list | Inline `FMEAEntry` rows |
| `failureMode` | FMEAEntry | string | What fails |
| `effect` | FMEAEntry | string | Consequence |
| `cause` | FMEAEntry | string | Root cause |
| `fmeaSeverity` | FMEAEntry | int | 1–10 |
| `occurrence` | FMEAEntry | int | 1–10 |
| `detection` | FMEAEntry | int | 1–10 |
| `rpn` | FMEAEntry | int | Risk priority number (S×O×D) |
| `recommendedAction` | FMEAEntry | string | Mitigation |
| `fmeaRef` / `ftaRef` | FaultTreeEvent / FMEAEntry | string | FTA ⇄ FMEA reconciliation link |
| `diagnosticCoverage` / `latentDiagnosticCoverage` | architecture elements | float | DC / DCl, `0.0`–`1.0` |
| `measureType` | ConfirmationMeasure | string | `confirmation_review`·`functional_safety_audit`·`functional_safety_assessment`·`cybersecurity_assessment` |
| `independenceLevel` | ConfirmationMeasure | string | `I1`·`I2`·`I3` |
| `confirms` | ConfirmationMeasure | list | Work products confirmed: `SafetyGoal`, `CybersecurityGoal`, `HazardousEvent`, `Requirement`, `FaultTree`, `FMEASheet`, `TARASheet`, `ADR`, `Argument`, `TestPlan`, `Allocation` (`E851` unresolved, `E860` other type; confirm a sheet, not its exploded rows) |
| `argumentType` | Argument | string | `claim`·`strategy`·`solution` |
| `supports` | Argument | string or list | SafetyGoal or parent Argument argued for |
| `evidence` | Argument | list | Requirement/TestCase/Argument/AssumptionOfUse refs (strings) |
| `appliesTo` | AssumptionOfUse | list | SafetyGoal/Argument/Requirement the SRAC constrains |
| `covers` / `reactionTime` | SafetyMechanism | list / duration | Failure modes covered; reaction time checked against the goal FTTI (W894) |
| `quantities` | any | list | Timing values `{kind: ftti\|latency\|wcet\|reaction, value, unit: s\|ms\|us\|ns}`; budgets checked (W893) |
| `runsOn` | TestCase / TestPlan | list | TestEnvironment(s) the test executes on |
| `requiresCapabilities` | TestCase / TestPlan | list | Capabilities needed from the environment |
| `capabilities` / `environmentKind` / `calibrationStatus` / `calibrationDue` | TestEnvironment | list / enum / enum / date | What the rig offers and its calibration |
| `analyses` | DependentFailureAnalysis | list (≥2) | Elements argued independent |
| `sharedResources` | DependentFailureAnalysis | list | `{resource, kind, initiators, couplingFactor, mitigation}` |

## Security analysis fields (ISO/SAE 21434)

Full narrative + rules: `syscribe spec safety`.

| Field | Applies to | Type | Notes |
|---|---|---|---|
| `damageTable` / `threatTable` / `goalTable` / `controlTable` | TARASheet | list | Row tables exploded into `DamageScenario`/`ThreatScenario`/`CybersecurityGoal`/`SecurityControl` |
| `damageSeverity` | DamageScenario | string | `severe`·`major`·`moderate`·`negligible` |
| `impactCategories` | DamageScenario | list | `safety`·`financial`·`operational`·`privacy` |
| `attackFeasibility` | ThreatScenario | string | `high`·`medium`·`low`·`very_low` |
| `attackVector` | ThreatScenario | string | `network`·`adjacent`·`local`·`physical` |
| `damageScenarios` | ThreatScenario | list | `DamageScenario` id/QName refs |
| `calLevel` | CybersecurityGoal | string | `CAL1`–`CAL4` |
| `securityProperty` | CybersecurityGoal | string | `confidentiality`·`integrity`·`availability`·`authenticity` |
| `threatScenarios` | CybersecurityGoal | list | `ThreatScenario` id/QName refs |
| `controlType` | SecurityControl | string | `prevention`·`detection`·`response`·`recovery` |
| `implementsGoals` | SecurityControl | list | `CybersecurityGoal` id/QName refs |
| `cvssScore` | VulnerabilityReport | float | 0.0–10.0 (`E824` if out of range) |
| `cveId` | VulnerabilityReport | string | `CVE-YYYY-NNNNN` |
| `affectedElements` | VulnerabilityReport | list | QNames of affected model elements |
| `mitigatedBy` | VulnerabilityReport | list | `SecurityControl` id/QName refs |
| `assets` / `hazardRef` | DamageScenario (/ThreatScenario) | list | `Asset` refs; `HazardousEvent`/`SafetyGoal` co-engineering link (`E844`) |
| `riskTreatment` / `residualRisk` | ThreatScenario | string | `avoid`·`reduce`·`share`·`retain` (`E845`) / free text |
| `cybersecurityProperties` / `assetOwner` / `relatedSafetyGoal` | Asset | list / string / string | Protected properties; owning element; SafetyGoal co-link |
| `threatRef` | AttackTree | string | **required** — the ThreatScenario the tree substantiates |
| `gateType` / `inputs` | AttackTreeGate | string / list | `AND`·`OR`; child gate/step refs |
| `attackFeasibility` | AttackStep | string | `high`·`medium`·`low`·`very_low` |
| `safetyImpact` / `financialImpact` / `operationalImpact` / `privacyImpact` | DamageScenario | string | Optional per-category ratings, `severe`·`major`·`moderate`·`negligible` (`E640`); overall impact = max of these and `damageSeverity` |
| `elapsedTime` / `expertise` / `knowledge` / `windowOfOpportunity` / `equipment` | ThreatScenario, AttackStep | string or int | Optional attack-potential factors (GH #222): a label from the factor's table (see `[cyber.attack_potential]`) or a non-negative integer of points. All five together derive `attackFeasibility` when it is not declared; a declared value wins (`W642` on mismatch); a partial set is ignored (`W641`); an unknown label is `E641` |
| `securityTestMethod` | TestCase | string | See Native TestCase fields |

## Additional fields (indexed from the full specification)

Fields defined in the full specification (`spec/markdown-sysml-format.md`) that are not listed in the sections above. "spec §N" names the section of the full specification that defines the field; Appendix A of that document indexes every field.

| Field | Applies to | Notes |
|---|---|---|
| `approvedBy` | spec §12.14 | who accepted it, a username (checked against `[users]` when declared); required when `accepted` |
| `assetTable` | TARASheet | list of row mappings, each exploded into an `Asset` element (`id`, `name`, `status`, `assetOwner`, …) |
| `baselineRef` | spec Appendix A | Opaque external baseline reference (e.g., a Git tag, CM baseline ID). |
| `campaignHash` | spec §12.14 | the composite hash `inject` printed when the decision was taken (at least 12 hex digits) |
| `completions` | PlanningItem, a `[types]` type with `recurs = true` | the occurrence log of a recurring element (spec §12.15): a list of `{date, outcome?: done\|skipped\|failed, by?, evidence?: [{ref\|path\|commit, rationale?}], note?}`; only `done` counts as the done date. Add one with `set <id> completion.add`; malformed is `E781`. Excluded from the suspect projection and the baseline content hash |
| `clients` | spec §2.4 | Qualified names of the dependent (client) elements |
| `constraints` | spec §8.3.3 | Constraint usages asserted across this interface's ends (e.g., conservation laws) |
| `cvssSeverity` | VulnerabilityReport | declared severity bucket: `none` · `low` · `medium` · `high` · `critical`; a value outside the set, or one that disagrees with the bucket of `cvssScore`, is `W978` |
| `cvssVector` | VulnerabilityReport | CVSS vector string, e.g. `CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H`; a malformed one is `W978` |
| `depth` | spec §8.16.10 | As the diagram's `depth:`, which wins when both are set |
| `displayOrder` | spec §3.16, §8.11.6 | Primary sort key among peers. Ascending: lower sorts first. Unset sorts **after** every element that declares a value. Ties (equal or both-unset) fall back to stable-identifier order. / Reading/presentation order among peer requirements in the report and coverage matrix; ascending, unset last, id tie-break. Generic field — see §3.16. |
| `equations` | PlantDef | `der(state) = expression` for each state and `output := expression` for each output |
| `evaluate` | spec §22.2 | Qualified name of a `ConstraintDef` whose `expression:` bounds the result. When present, the tool evaluates the `body:` expression and compares against the constraint. |
| `buildVar` | spec §22.2 | `CalculationDef`: the build variable `build-config` exports the calculation's result as (GH #492); `E251` when it cannot be evaluated. |
| `integral` | spec §22.2 | `CalculationDef` with `buildVar`: the result must be a whole number (`E251` otherwise). |
| `excludes` | FeatureDef | qualified names of `FeatureDef` elements that must NOT be selected when this feature is (mutual exclusion) |
| `expires` | ResidualRisk | date by which the decision must be reviewed again; a proposed or accepted risk past it is `W943` under `validate --as-of <date>` (plain `validate` reads no clock); `due` lists it as an expiry date |
| `recurs` | TestCase, PlanningItem, ReviewRecord, a `[types]` type with `recurs = true` | how often the element falls due again (spec §12.15): a single-unit ISO 8601 period (`P1Y`, `P6M`, `P2W`, `P30D`), a word (`daily`, `weekly`, `monthly`, `quarterly`, `yearly`, `annually`, `every <n> days\|weeks\|months\|years`) or a map `{every, on?, since?, grace?, lead?, until?}`; malformed is `E780`, elsewhere `W047`. `syscribe due` lists the agenda; `validate --as-of D` raises `W780`/`I780` |
| `repeats` | ReviewRecord | the first ReviewRecord (the one carrying `recurs:`) of a periodic review this record is a later occurrence of (spec §12.15); `E782` when it does not resolve to one |
| `faultSet` | spec §12.14 | the FMEA rows (`FMEAEntry`) and fault-tree events (`FaultTreeEvent`) whose joint failure the decision is about, by id or qualified name. It names a set exactly as `inject` reports it: `[A, B]` explains the set `A + B`, not `A` alone |
| `fixedIn` | VulnerabilityReport | version that fixes the vulnerability; a `mitigated`/`resolved`/`fixed`/`closed` report needs this or `mitigatedBy` (`W976`) |
| `goal` | ResidualRisk | the `SafetyGoal`(s) the defeated invariant protects (spec §12.14) |
| `groupBy` | derived IBD or Component Diagram | `domain` frames the parts by their `domain:` (GH #336); `stereotype` frames them by a `frame = true` stereotype (GH #378, IBD); `package` frames a Component diagram's parts by package, its default for a package subject (GH #367) |
| `injection` | FMEAEntry row, FaultTreeEvent | injectable fault model for `inject`: a list of mappings with a `kind` (`stuck`, `offset`, `silent`, `drop`, `delay`, …); malformed is `E936` |
| `layout` | spec §8.16.2 | Shape id → `{x, y, w, h}` pixel coordinates (an edge id → `{points: [[x, y], …]}` pins its routing). Entries are **pins** (`REQ-TRS-VIS-007`): a pinned shape keeps its position while the browser lays the unpinned rest out around it; `w`/`h` are optional. A key naming no shape or edge is `W416`; an entry without numeric `x`/`y` is `E405`. Two keys are *hints*, not shape ids: `flow` (`left-to-right` / `top-to-bottom`) and `layers` (bands in order); see §8.16.10. |
| `maxStep` | PlantDef | longest integration sub-step; each communication step is split evenly below it |
| `method` | PlantDef | integration method: `rk4` (default) or `euler`, fixed step |
| `operations` | PortDef, InterfaceDef, ItemDef | callable operations (synchronous) and receptions (asynchronous) declared on a definition (spec §8.3.4) |
| `outputs` | PlantDef | list of `{name, unit}`; read by composite bindings (at least one) |
| `parentFeature` | spec Appendix A | Qualified name of the parent `FeatureDef`. Normally inferred from the directory hierarchy; set explicitly only when the file cannot be placed at the canonical path. |
| `portionKind` | spec §3.2 | Required when `isPortion: true`; `timeslice` (contiguous temporal extent) or `snapshot` (zero-duration instantaneous point) |
| `rateSource` | FaultTreeEvent, FMEAEntry | where the `failureRate` comes from (GH #343) |
| `rateStatus` | FaultTreeEvent, FMEAEntry | provenance of the rate: `verified` · `secondary` · `unverified` (`E986`) |
| `ref` | Diagram shape or edge entry | qualified name of the model element the shape or edge represents (spec §8.16.3–8.16.4) |
| `refines` | UseCaseDef, UseCase, ActionDef, StateDef (and their usages) | `Requirement`(s) this element refines; an operand that is not a requirement is `E316` (spec §12.10.4) |
| `states` | PlantDef | list of `{name, value}`; the initial value fixes the dimension |
| `steps` | ActionDef, UseCase | ordered step names; not walked by the `W080` sequence-completeness rule |
| `style` | spec §8.16.2 | A named style, `[diagram.style.<name>]` of `.syscribe.toml` (§8.16.10); one that names no style, or `style:` on an element that is not a `Diagram`, is `W421`. |
| `suppliers` | spec §2.4 | Qualified names of the elements depended upon (suppliers) |
| `target` | spec §3.7.1, §8.7.6 | Qualified name, optionally suffixed `::*` or `::**` / Feature chain identifying the occurrence whose feature is being assigned (e.g., `self`, `engine`) |
| `text` | `metadata:` entry | free text of an applied metadata entry, e.g. a `ModelingMetadata::Rationale` |
| `unit` | spec §3.6.1, §8.3.4 | Shorthand: qualified name of the unit for quantity attributes / Unit (for scalar quantities) |
| `value` | spec §3.6.1, §8.5.2 | Literal default value or expression body (opaque string) / Bound expression (when specializing a non-enum AttributeDef). A single scalar `value:` (on a `features:` entry or an `Attribute`) is citable from prose as `{{Elem.attr}}` (§5.8, GH #452). May be bound to a feature parameter, `"{{Features::F.p}}"`: substituted per Configuration, the entry's `unit:` must be the parameter's when the parameter declares one (`E254`) (§9.10, GH #601) |
| `valueKind` | spec §3.6.1, §8.5.2 | Binding semantics: `bound` (`=`), `initial` (`:=`), `default-bound` (`default =`), `default-initial` (`default :=`) / Binding semantics (default: `bound`); see §3.6.1 |
| `viewpoint` | View | qualified name of the `ViewpointDef` the view conforms to (`W500` if it does not resolve) |

## Enumerated values

What each value of the most-used enumerated fields means: one line each, shown by the language
server beside a completion candidate (`syscribe lsp`). The full rules are in the sections above
and in `syscribe spec validation`.

| Field | Applies to | Value | Meaning |
|---|---|---|---|
| `status` | Requirement | `draft` | Being written; the coverage checks (`W002`, `W300`) do not apply yet |
| `status` | Requirement | `review` | Written and under review; not yet agreed |
| `status` | Requirement | `approved` | Agreed; a leaf now needs a satisfying design element (`W300`) and an active test (`W002`) |
| `status` | Requirement | `implemented` | The design that satisfies it is built; verification still outstanding |
| `status` | Requirement | `verified` | Shown to be met by its active, passing verification (`W003`, `E319`) |
| `status` | TestCase, TestPlan | `draft` | Being written; does not count as verification |
| `status` | TestCase, TestPlan | `review` | Written and under review; does not count yet |
| `status` | TestCase, TestPlan | `approved` | Agreed but not yet running; does not count as verification |
| `status` | TestCase, TestPlan | `active` | Running; counts toward the coverage of what it verifies |
| `status` | TestCase, TestPlan | `retired` | No longer run; never counts as verification |
| `status` | ADR | `proposed` | Under discussion; cannot yet justify an approved breakdown (`W303`) |
| `status` | ADR | `accepted` | In force; may be cited as a `breakdownAdr` |
| `status` | ADR | `deprecated` | No longer recommended, with no successor |
| `status` | ADR | `superseded` | Replaced by a later ADR that names it in `supersedes` |
| `status` | PlanningItem | `todo` | Not started |
| `status` | PlanningItem | `in_progress` | Being worked on (overlaps with other active items warn `W311`) |
| `status` | PlanningItem | `blocked` | Waiting on what `blockedBy` names |
| `status` | PlanningItem | `done` | Finished; a leaf needs evidence (`E719`) |
| `status` | FeatureDef | `proposed` | Under review; an approved or released Configuration selecting it is `W237` |
| `status` | FeatureDef | `active` | In use (the default when `status:` is absent) |
| `status` | FeatureDef | `deprecated` | Being phased out; names its successor in `replacedBy:`; a review/approved/released Configuration selecting it is `W236` |
| `status` | FeatureDef | `retired` | In no product: every analysis deselects it, a Configuration selecting it is `E246` |
| `testLevel` | TestCase | `L1` | Unit test, run hosted |
| `testLevel` | TestCase | `L2` | Property-based or fuzz test, run hosted |
| `testLevel` | TestCase | `L3` | Formal proof; counts as integration-level for a parent (`W305`) |
| `testLevel` | TestCase | `L4` | Integration test on an emulator |
| `testLevel` | TestCase | `L5` | Hardware-in-the-loop test |
| `reqDomain` | Requirement | `system` | Not yet allocated to hardware or software |
| `reqDomain` | Requirement | `hardware` | Met by hardware; satisfied only by `domain: hardware` or `system` elements (`E313`) |
| `reqDomain` | Requirement | `software` | Met by software; satisfied only by `domain: software` or `system` elements (`E313`) |
| `verificationMethod` | Requirement | `test` | Shown by executing a test case |
| `verificationMethod` | Requirement | `inspection` | Shown by examining the item or its documents |
| `verificationMethod` | Requirement | `analysis` | Shown by calculation or modelling, e.g. passing `budgetChecks` |
| `verificationMethod` | Requirement | `demonstration` | Shown by operating the item, without measurement |
| `silLevel` | Requirement, SafetyGoal | `1` | IEC 61508 SIL 1, the lowest integrity level |
| `silLevel` | Requirement, SafetyGoal | `2` | IEC 61508 SIL 2 |
| `silLevel` | Requirement, SafetyGoal | `3` | IEC 61508 SIL 3 |
| `silLevel` | Requirement, SafetyGoal | `4` | IEC 61508 SIL 4, the highest integrity level |
| `asilLevel` | Requirement, SafetyGoal | `QM` | ISO 26262 quality management only; no ASIL |
| `asilLevel` | Requirement, SafetyGoal | `A` | ISO 26262 ASIL A, the lowest integrity level |
| `asilLevel` | Requirement, SafetyGoal | `B` | ISO 26262 ASIL B; with B or higher set a `verificationMethod` (`W701`) |
| `asilLevel` | Requirement, SafetyGoal | `C` | ISO 26262 ASIL C |
| `asilLevel` | Requirement, SafetyGoal | `D` | ISO 26262 ASIL D, the highest; needs an active L5 test (`W702`) |

## `.syscribe.toml` — project configuration reference

Everything below lives in **one file**, `<model_root>/.syscribe.toml`, never in model frontmatter.
Every table is **opt-in**: absent means built-in defaults, and a model with no `.syscribe.toml` at
all behaves identically to one with an empty file. Malformed individual entries are reported (a
warning, naming the file) and excluded rather than failing the whole table — the same posture
`W046` (`[ids.prefixes]`) and `W309` (`[users]`) both follow.

**Reading the `Required` column:** every table itself is optional — "Required" only means *once
you declare that table (or that entry within a table-of-tables), this field must be present too*.
Nothing in this file is ever required just to have a valid `.syscribe.toml`; an empty file (or no
file at all) is always legal.

| Table / Key | Field | Required | Type | Default | Notes |
|---|---|---|---|---|---|
| *(top-level)* | `repo_root` (alias `repoRoot`) | No | string | auto-detected (walks up for `.git`) | Git repo root; `repo:`-prefixed `sourceFile:`/`implementedBy:`/evidence `path:` values resolve against it. |
| `[ids]` | `max_digits` (alias `maxDigits`) | No | int | `8` | Max digits in a stable-ID numeric suffix (min `3`), §11, REQ-TRS-ID-005. |
| `[ids]` | `check_file_names` (alias `checkFileNames`) | No | bool | `false` | Enable `W065`: an id-identified element whose file stem differs from its `id`, GH #185. |
| `[ids.prefixes]` | `<TypeName> = [<prefix>, ...]` | No | map → list of strings | `{}` | Extra stable-ID prefixes per element type, additive to the built-in (`REQ`/`TC`/`ADR`/…). Each prefix must match `^[A-Z][A-Z0-9]{1,11}$`; a malformed prefix or unknown type key is `W046` and ignored. REQ-TRS-ID-007. |
| `[syscribe]` | `minVersion` (alias `min_version`) | No | string | unset | The oldest syscribe that may read the model: a version (`"0.61.0"`) or `">=0.61.0"`. An older tool refuses the model, naming both versions; a malformed value is an error naming the file. |
| `[syscribe]` | `requires` | No | list of strings | unset | Model-format capabilities the model needs (`syscribe capabilities` lists them with the version that introduced each; `docs/reference/capabilities.md`). A tool that lacks one refuses the model with a did-you-mean; a capability the model uses but does not list is `W329`. GH #629. |
| `[ids]` | `reservation_ttl` (alias `reservationTtl`) | No | duration string | `"24h"` | How long a `next-id --reserve` reservation holds (`"30m"`, `"7d"`, `"90s"`). An expired reservation is `I012`. |
| `[repos.<alias>]` | `path` | **Yes**, once the alias is declared | string | — | Peer repo root, relative to `.syscribe.toml`. §14. |
| `[repos.<alias>]` | `root` | No | string | `"model/"` | Path within the peer repo where its Syscribe model root lives. |
| `[repos.<alias>]` | `ref` | No | string | unset — pins nothing (`W510`) | Git tag/branch/SHA to pin via `repos sync`. Drives `repoImports:`, `subConfigurations:` (§14.7), and cross-repo `verifies:`/`derivedFrom:`/etc. resolution. |
| `[links]` | `base_url` (alias `baseUrl`) | No — but see note | string | unset | Hosted-source URL template, simple form: `<base_url>/<path>`. REQ-TRS-LINK-001. |
| `[links]` | `url_template` (alias `urlTemplate`) | No — but see note | string | unset | Escape-hatch template: `{path}`/`{qname}`/`{id}`/`{ref}` placeholders. **One of `base_url`/`url_template` must be set for `[links]` to do anything** — declaring the table with neither leaves the feature inert. |
| `[links]` | `ref` | No | string | `""` | Substituted for `{ref}` in `url_template`. |
| `[scripts]` | `path` | No | string | `.syscribe/scripts/` | Rhai extension-scripts directory, relative to the model root. REQ-TRS-SCRIPT-001. |
| `[plantuml]` | `theme` | No | string | unset | `!theme <name>` emitted into generated `.puml` files. |
| `[plantuml]` | `style_file` | No | string | unset | `!include <path>`; takes precedence over `theme`. REQ-TRS-PUML-040. |
| `[plantuml]` | `base_url` | No | string | `http://localhost:3000` | Base URL for clickable element links; `""` suppresses links. |
| `[plantuml]` | `jar` | No | string | unset | Path to a PlantUML `.jar` for `plantuml render`. REQ-TRS-PUML-051. |
| `[baselines]` | `element_dir` (alias `elementDir`) | No | string | `model/Baselines` | Output dir for the sealed `type: Baseline` element. REQ-TRS-BL-010. |
| `[baselines]` | `manifest_dir` (alias `manifestDir`) | No | string | `<git-root>/baselines` | Output dir for the JSON manifest. |
| `[overlays]` | `dir` | No | string | `"Overlays"` | Where tools create overlays (`ADR-SYS-OVERLAY-001`), relative to the model root (absolute used as is); an overlay is written at the base's relative path under it. Overlays are found by their `overlays:` field, so one moved elsewhere (outside an `importedFrom:` subtree, else `W571`) still attaches. |
| `[users]` | `<username> = "<display name>"` | No | map | `{}` | Roster for `PlanningItem.assignedTo:` (§23.7). A key not matching the Unix-style username shape `^[a-z_][a-z0-9_-]{0,31}$` is `W309` and excluded from the roster. REQ-TRS-PLANITEM-008. |
| `[results]` | `keep_run_records` | No | integer ≥ 0 | `20` | How many of the most recently ingested runs keep their records in `.syscribe/runs/` (GH #471); older runs keep their verdicts only, and ingest says which records it dropped. `0` keeps none. A malformed value is a warning and the default applies. |
| `[results]` | `transfer` | No | `"off"` · `"report"` · `"credit"` | `"off"` | Evidence transfer across variants (`ADR-SYS-EVXFER-001`): a record ingested for one Configuration (`ingest-results --config`) counts for another whose verification slice of the TestCase hashes identically. `report` shows transferred verdicts (`TC-X [pass, transferred from CONF-A]`, `matrix` `passing*`) without coverage credit; `credit` counts a transferred pass that carries `provenance.build.commit` (and `environment` under a `runsOn:` plan). A transferred failure counts in both. `results transfer --config <C>` explains each candidate. A malformed value is `W619` and `off` applies. |
| `[results]` | `transfer_max_asil` / `transfer_max_sil` / `transfer_max_dal` | No | `QM`…`D` / `0`…`4` / `E`…`A` | `"C"` / `3` / `"B"` | The highest integrity level a requirement or satisfier in the slice may carry for a transfer; above it the transfer is refused (so ASIL D, SIL 4 and DAL A are refused by default). Down to `"QM"` / `0` / `"E"`. A malformed value is `W619` and the default applies. |
| `[results]` | `runs_dir` | No | path | `.syscribe/runs` | Where the run files live (GH #471): relative to the model root, or absolute; may be outside `.syscribe/` and the repository. The index `results-history.json` stays in `.syscribe/`. Not the model root or `.syscribe` itself (a warning, the default applies). The agent policy treats it as part of the evidence sidecar; protect it with its own `protected_paths` entry. |
| `[traceability]` | `require_breakdown_adr` (alias `requireBreakdownAdr`) | No | bool | `true` | `false` switches `E310` off (a cited ADR is still checked). |
| `[traceability]` | `require_amendments` (alias `requireAmendments`) | No | bool | `false` | `W324`: an accepted `ADR` or an approved/implemented/verified `Requirement` whose normative content changed since the commit that set that status, with no `amendments:` entry dated on or after the change (GH #454); an uncommitted edit needs an entry added with it, or one dated on or after the `--as-of` date under `validate --as-of`. Reads at most `[agents] audit_limit` (default 200) commits per file; needs git. A malformed `[traceability]` entry is `W632` and ignored. |
| `[traceability]` | `require_reviewed_links` (alias `requireReviewedLinks`) | No | bool | `false` | A link whose `linkProvenance:` is `agent` or `inferred`, or that an external check rejected, gives no coverage credit (`W002`, `W003`, `W300`, `W305`, `W306`, roll-up, `W310`) until a person reviews it (§3.20). |
| `[traceability]` | `unattributed_links` (alias `unattributedLinks`) | No | `"counted"` \| `"uncounted"` | `"counted"` | Under `require_reviewed_links`: whether a link with no recorded provenance counts. |
| `[variability]` | `residual_constraints` (alias `residualConstraints`) | No | bool | `false` | `W756`: a staged, non-`draft` `Configuration` whose open choices can break a feature rule or a `parameterConstraints:` entry — what `residual` lists under "Constraints the open choices can break" (§9.8, GH #632). A malformed `[variability]` entry (unknown key, non-boolean, not a table) is `W757` and ignored. |
| `[variability]` | `interaction_coverage` (alias `interactionCoverage`) | No | integer 1–3 | unset | `W255`: the complete, non-`draft`, non-`retired` Configurations leave valid t-tuples of feature decisions uncovered — once per model; `syscribe sample --t <t>` proposes Configurations that cover them (§9.11.1, GH #620). Another value is `W757` and the gate stays off. |
| `[planning]` | `require_testcase_evidence` (alias `requireTestcaseEvidence`) | No | bool | `false` | `W319`: an `active` TestCase that no `PlanningItem`'s `evidence: - ref:` names (§23.11, GH #456). |
| `[planning]` | `check_commit_paths` (alias `checkCommitPaths`) | No | bool | `false` | `W320`: a `PlanningItem` `evidence: - commit:` touches none of the paths the item names (§23.11, GH #455). |
| `[planning]` | `require_commit_evidence` (alias `requireCommitEvidence`) | No | bool | `false` | `W321`: a `done` leaf `PlanningItem` names no commit as evidence (§23.11, GH #455). A malformed `[planning]` entry (unknown key, non-boolean, not a table) is `W322` and ignored. |
| `[traceCode]` | `roots` | Yes (when the table is present) | list of strings | — | Repository-relative source roots for `trace-code` (§12.8.1, GH #451), resolved against the repository root `repo:` paths use (else the model root's parent). A root that is not a directory is `W328`. |
| `[traceCode]` | `units` | No | kind string, or list of kinds / `{kind, under?, extensions?}` tables | `"build-dir"` | How a code unit is recognised: `cargo-crate` (dir with `Cargo.toml` `[package]`), `build-dir` (dir with one of `build_files`), `file` (one file, filtered by `extensions`); `under` limits a rule to a repository-relative subtree. Units do not nest. |
| `[traceCode]` | `build_files` (alias `buildFiles`) | No | list of strings | `Cargo.toml`, `package.json`, `CMakeLists.txt`, `Makefile`, `go.mod`, `pyproject.toml`, `setup.py` | What makes a `build-dir` unit. |
| `[traceCode]` | `exclude` | No | list of globs | `[]` | Repository-relative globs not walked (`target/`, `node_modules/`, `.git/` always excluded). |
| `[traceCode]` | `baseline` | No | string | `trace-code-baseline.toml` | Baseline file, relative to the model root: `[[untraced]]` tables of `path` + `reason`; it only shrinks (`trace-code --write-baseline` refreshes it). |
| `[traceCode]` | `validate` | No | bool | `false` | `W326` (an untraced unit not in the baseline) and `W327` (a stale baseline entry) in `validate`. A malformed `[traceCode]` entry (unknown key, unknown unit kind, wrong type) is `W328` and ignored. |
| `[reqLint]` | `validate` | No | bool | `false` | `validate` raises the enabled lint rules (W110–W118) for native Requirements past `draft`, as warnings (GH #586). `req-lint` runs them whatever this says. `W119` (malformed table, malformed or stale waiver) and `E132` are raised regardless |
| `[reqLint]` | `enable` | No | list of codes | `[]` | Turn on the opt-in rules `W114` (two `shall` in a sentence) and `W116` (undefined acronym) |
| `[reqLint]` | `disable` | No | table code → reason | `{}` | Turn a rule off, with a reason (`disable = { W115 = "bounds are value references" }`); a bare list or an empty reason is `W119` |
| `[reqLint]` | `extra_vague_words` / `extra_escape_phrases` (camelCase accepted) | No | list of strings | `[]` | Project words added to `W110` / `W111` |
| `[reqLint]` | `imported` | No | bool | `false` | `validate` also lints requirements of `importedFrom:` packages (their text belongs to the source tool) |
| `[reqLint]` | `human_waivers` (alias `humanWaivers`) | No | bool | `false` | An agent's write of a `lintWaivers:` entry (CLI `--by` without `--as-human`, MCP write) is refused; removing one is allowed |
| `[references]` | `open_markers` (alias `openMarkers`) | No | list of strings | `["to confirm", "to be confirmed", "TBC", "pending confirmation", "awaiting"]` | Phrases that mark a citation of an `answered` PlanningItem question (`PI-X#Q3`) as stale — `W094` when one occurs, case-insensitively as whole words, in the citing sentence. Replaces the defaults; `[]` disables `W094`. A malformed entry (unknown key, not a list of non-empty strings) is `W094` on `.syscribe.toml` and ignored. GH #453, spec §5.7. |
| `[references]` | `copied_values` (alias `copiedValues`) | No | bool | `false` | `W095`: a numeric literal in an element body (prose or scenario) equal to the current value of an attribute of an element it links to, not written as a value reference `{{Elem.attr}}` (spec §5.8, GH #452). Whole tokens only; values below 10 and years (1900–2100) are ignored. Not a Boolean: `W094` against `.syscribe.toml`, and W095 stays off. `W096` (stale copies of previous values) does not need it. |
| `[references]` | `knockout` | No | bool | `false` | `W333` (GH #585): a cited design value or a bound feature parameter that no in-process check notices when it changes (see `syscribe help knockout`). |
| `[references]` | `knockout_ring` (alias `knockoutRing`) | No | `"near"` \| `"all"` | `"all"` | `"near"`: a `loose` value (only a far or knockout probe noticed) does not count as verified, for the `knockout` score and `W333`. Another value is `W094` and the default applies. |
| `[linkTypes.<name>]` | `description` | No | string | unset | Prose shown by `link-types` and in `--agent-instructions`. `<name>` must be lowerCamel `^[a-z][A-Za-z0-9]*$` and not a built-in link/reverse-index/edge name. Keys may be camelCase or snake_case. A malformed entry is `W630` and ignored as a whole; an unknown key is `W630` (entry kept). REQ-TRS-LINKTYPE-001. |
| `[linkTypes.<name>]` | `inverse` | No | string | unset | Reverse-direction name (lowerCamel) — used by `follow`, `links`, `impact`; must not collide with a built-in name, another type, or another inverse. |
| `[linkTypes.<name>]` | `sourceTypes` / `targetTypes` (`source_types`/`target_types`) | No | list of strings | any type | Element types allowed to hold / be the target of an instance (`E633`/`E634`); each must be a known `type:` name. |
| `[linkTypes.<name>]` | `cardinality` | No | string | `"0..*"` | Targets per source: `N`, `N..M`, `N..*`. Over the upper bound `E635`; under a non-zero lower bound on a non-draft element of a `sourceTypes` type `W631` (a non-zero lower bound requires `sourceTypes`). |
| `[linkTypes.<name>]` | `acyclic` | No | bool | `false` | Reject cycles (self-links included) formed by this type (`E636`). |
| `[linkTypes.<name>]` | `suspect` | No | bool | `true` | Participate in suspect-link baselining (`traceBaselines:`/`W090`/`suspect`). |
| `[linkTypes.<name>]` | `extends` | No | string | unset | `satisfies`·`verifies`·`derivedFrom`·`refines` — instances also count as the base link for its rules and reverse index. |
| `[linkTypes.<name>]` | `relax` | No (needs `extends`) | list of strings | `[]` | Base codes not raised for this type's instances: satisfies→`E312`,`E313`; verifies→`E104`; derivedFrom→`E105`,`E310`,`W303`; refines→`E316`. |
| `[linkTypes.<name>]` | `coverage` | No (needs `extends`) | bool | `true` | `false` keeps the base checks but withholds instances from the reverse index (no coverage credit, target not a parent). |
| `[units]` | `<symbol> = "<description>"` | No | map | `{}` | Project unit symbols known to `W057` beside the built-in table (`kWhr = "kilowatt-hour"`). REQ-TRS-FMT-002. |
| `[types.<Name>]` | `description`, `idPrefix`, `statuses`, `openFields`, `recurs`, `doneField`, `links`, `traceLinks`, `sysmlKind`, `home`, `renamedFrom`, `renamed` | No | see notes | no type | A project-declared element type (`ADR-SYS-USERTYPE-001`, spec §12.10a). `idPrefix` makes it id-identified; `statuses` (default `draft`, `active`, `retired`; `[]` = no status); `openFields` (bool, default `false`) accepts undeclared `custom_fields:` keys; `recurs` (bool) admits `recurs:`/`completions:`; `doneField` names a `date` field holding the done date; `links` the declared link types and `traceLinks` the built-in fields (`satisfies`, `refines`, `allocatedTo`, `dependsOn`) an element may hold; `sysmlKind` (default `item`) the SysML v2 export kind; `home` the package `new` writes to; `renamedFrom`/`renamed` former names (`W772`). A malformed declaration is `W770` (ignored whole); an unknown key is `W770` (key ignored). `syscribe types` lists them; `docs/model-guide/user-types.md`. |
| `[types.<Name>.fields.<f>]` | `type`, `values`, `unit`, `range`, `pattern`, `list`, `required`, `default`, `description`, `expires`, `lead` | `type` | see notes | — | A typed field, stored under `custom_fields:`. `type`: `string`·`integer`·`number`·`boolean`·`date`·`datetime`·`enum` (with `values`)·`user`; `unit` converts a `"<n> <unit>"` value; `range` `"lo..hi"`, `"lo.."` or `"..hi"`; `expires = true` (on a `date`) puts it on the `due` agenda, `lead` (a period, e.g. `"P6M"`) its soon window. A bad value is `E770`. |
| `[due]` | `within` | No | ISO 8601 period string | `"P30D"` | The default "soon" window of the `due` agenda (`I780`/`I781`) when an element sets no `lead:`. Spec §12.15, `docs/model-guide/recurrence.md`. |
| `[due.active_statuses]` | `<Type> = [<status>, ...]` (alias `activeStatuses`) | No | map → list of strings | every status but a terminal one (a retired TestCase/TestEnvironment, a waived ReviewRecord, a rejected or mitigated ResidualRisk); a declared type: its first status, plus the second when the first is `draft` | Replaces, for `<Type>` (built-in or declared), the statuses in which an element is on the agenda (an expiry in another status raises nothing). An unknown key or a malformed entry is reported and ignored. |
| `[agents]` | `protected_paths` | No | list of globs | `[]` | Files tools may not write (CLI, MCP, web); an agent's commit touching one is refused by the `check-staged` hook and reported by the audit. `ADR-SYS-AGENTPOLICY-001`; `syscribe guard <path>`. |
| `[agents]` | `human_only_status` | No | map `<Type> = [<status>, ...]` | `{}` | Statuses only a person may set (e.g. `Requirement = ["approved"]`). |
| `[agents]` | `human_only_answers` | No | bool | `false` | PlanningItem questions without `answerBy:` are answered by a person (`W323`). |
| `[agents]` | `require_before_done` | No | list of `"validate"`·`"evidence"` | `[]` | Checks an agent's `set <PI> status=done` must pass. |
| `[agents]` | `require_by` | No | bool | `false` | Every model-writing command must name its actor (`--by`). |
| `[agents]` | `actors` | No | list of globs | `[]` | Git authors that count as agents in the history audit and for `W325` (`"agent-*"`, `"*[bot]"`). |
| `[agents]` | `audit_limit` | No | positive int | `200` | How many recent commits `validate` inspects (agent audit, `W324`, `W096`). |
| `[agents]` | `sidecar_writers` / `sidecar_audit` | No | list of command names / `"exempt"`·`"command"` | `[]` / `"exempt"` | Commands that may still write `.syscribe/**` when it is protected, and how the audit treats those commits. |
| `[agents]` | `claim_ttl` | No | duration string | `"24h"` | A PlanningItem claim expires this long after `claimedAt` (GH #485); `next` offers and `claim` takes over an expired one. Malformed → `W762`, the default applies. Any malformed `[agents]` entry is `W762`. |
| `[plugins.<alias>]` | `command` | **Yes**, once the alias is declared | string | — | Executable of a stdio plugin: a bare name on `PATH`, or a path relative to the model root. `ADR-SYS-PLUGIN-002`, `docs/model-guide/stdio-plugins.md`. |
| `[plugins.<alias>]` | `args` | No | list of strings | `[]` | Arguments passed to `command`. |
| `[plugins.<alias>]` | `timeout_ms` | No | int | `10000` | Wall-clock budget before the process is killed (`W550`). |
| `[plugins.<alias>]` | `kind` | No | `"foreign"`·`"results"`·`"generator"` | `"foreign"` | What the plugin does: ingest a `foreignFormat:` package, convert a test report (`ingest-results --format plugin:<alias>`), or write files (`generate <alias>`). A use that does not match is `E552`. |
| `[plugins.<alias>]` | `out` / `validate` | No (generators) | string / bool | `generated/<alias>` / `false` | A generator's output directory, and whether `validate` reports its drift (`W554`). |
| `[plugins.<alias>.options]` | any keys | No (generators) | table | unset | Passed unread to a generator as the request's `options`. Stored in the repository — never a place for secrets. |
| `[coverage]` | `default` | No | `"direct"`·`"rollup"`·`"both"` | `"both"` | How a parent requirement is judged verified (`coverage`, `W305`). An invalid table is `E898`. |
| `[[coverage.rule]]` | selectors `asil`, `cal`, `sil`, `reqClass`, `requirementKind`, `status`, `tag`, `stereotype`; `parent_rule` | `parent_rule` | string or list per selector | — | First matching rule wins; selectors are ANDed, values within one are any-of. A rule looser than `both` for an integrity-rated requirement is `E898`. `syscribe help coverage`. |
| `[documents]` | `paths` | No | list of strings | `[]` | Files or directories outside the model that `refs <Elem>.<attr>` scans for value references. |
| `[documents]` | `extensions` | No | list of strings | `tex typ adoc html txt` | Text file types `lint-docs` and `refs` read besides `.md`/`.svg`. |
| `[documents.delimiters]` | `<extension> = ["<open>", "<close>"]` | No | map | `{{ }}` | Value-reference delimiters per file type (punctuation only). |
| `[documents.templateSyntax.<ext>]` | `variable`, `block`, `comment` (each `["<open>", "<close>"]`) | No | table | Jinja's own; `<< >>`/`<% %>`/`<# #>` for LaTeX | Template delimiters `doc build` uses for a result of that type. `syscribe help doc`. |
| `[reliability]` | `plausibleProbability` (alias `plausible_probability`) | No | number in (0, 1] | `0.1` | Above this failure probability over the mission an FTA figure is not credible (`metrics`, `W988`). |
| `[reliability.targets.asil.<A-D>]` / `[reliability.targets.sil.<1-4>]` | `spfm`, `lfm`, `pmhf` (alias `pfh`), `pfd` | No | positive numbers (`spfm`/`lfm`/`pfd` ≤ 1) | ISO 26262 / IEC 61508 tables | Replace one level's quantitative targets. A malformed entry is `W989` and ignored whole. |
| `[audit]` | `fail_on` (alias `failOn`) | No | list of codes | `["W306", "W312"]` | Warning codes that fail the `audit` verdict at any integrity level. A present key replaces the default. |
| `[audit.fail_on_asil]` (alias `failOnAsil`) | `<code> = [<ASIL>, ...]` | No | map | `W033`/`W805` at C and D | Codes that fail the audit only at the listed ASILs; an empty table opts out. A malformed `[audit]` entry is `W934`. |
| `[cyber]` | `method` | No | string | `"simple"` | ISO/SAE 21434 risk/CAL method: `simple` (today's rank-sum, `score = impact + feasibility`, risk→CAL 1:1) or `annex` (built-in EXAMPLE tables modelled on the standard's informative annexes — not normative, verify against your copy). GH #222. |
| `[cyber.risk_matrix.<impact>]` | `<feasibility> = <level or int>` | No | map | base method's cell | Override a risk-matrix cell. `<impact>` ∈ `negligible·moderate·major·severe`; `<feasibility>` ∈ `very_low·low·medium·high`; value is `low·medium·high·critical` or an integer risk value resolved through `[cyber.risk_levels]`. Merges over the base method; bad entry `W640`. |
| `[cyber.risk_levels]` | `"<n>" = <level>` | No | map | `1,2→low 3→medium 4→high 5→critical` | Map an integer risk value to a level (drives W031). |
| `[cyber.cal_table.<impact>]` | `<vector> = "CALn"` | No | map | `annex`: example table; `simple`: none | Override impact × `attackVector` (`network·adjacent·local·physical`) → CAL cell. A threat with no vector, or a cell absent, falls back to `cal_by_risk`. |
| `[cyber.cal_by_risk]` | `<level> = "CALn"` | No | map | `low=CAL1 … critical=CAL4` | Risk-level → expected CAL (W032). |
| `[cyber.attack_potential.<factor>]` | `<label> = <points>` | No | map | example tables | Replace a factor table: `elapsed_time`·`expertise`·`knowledge`·`window_of_opportunity`·`equipment` (camelCase also accepted). |
| `[cyber.attack_potential.thresholds]` | `high_max` / `medium_max` / `low_max` | No | int | `13` / `19` / `24` | Points sum ≤ `high_max` → `high`; ≤ `medium_max` → `medium`; ≤ `low_max` → `low`; above → `very_low`. Must be strictly increasing (else `W640`). |
| `[profiles.<name>]` | `promote` | No | list of strings | `[]` | Warning codes this profile promotes to a gate failure. |
| `[profiles.<name>]` | `sil` / `status` / `tag` | No | string | unset (unscoped — promotes everywhere) | Optional scope filters; an entry with none of these applies to every element. |
| `[profiles.<name>]` | `magicgrid` | No | bool | `false` | Runs the gated MagicGrid validation pass under `--profile <name>`. |
| `[matchers]` | `<extension> = [<regex>, ...]` | No | map → list of strings | built-ins for Rust/Java/C/C++/Kotlin/shell | Per-extension function-definition patterns for `W009`; an override **replaces** the built-in list for that extension, not merges with it. |
| `[remote]` | `download` | No — but see note | string | unset | `sh -c` command template (`{url}`/`{dest}` placeholders) to fetch a remote `sourceFile:`. **Required for `[remote]` to do anything** — a table with no `download` loads as inert. Only runs under the explicit `validate --fetch-remote` flag — configuring it alone never executes anything. |
| `[remote]` | `cache_dir` (alias `cacheDir`) | No | string | `.syscribe/cache` | Where fetched remote sources are cached, relative to the model root. |

```toml
# .syscribe.toml — everything is optional; this shows the common tables at once
repo_root = "."

[syscribe]
minVersion = "0.61.0"
requires = ["userTypes", "recurrence"]

[ids]
max_digits = 6

[ids.prefixes]
Requirement = ["STK", "SYS"]

[repos]
avionics = { path = "../avionics-model", root = "model/", ref = "v2.1.0" }

[links]
base_url = "https://github.com/acme/model/blob/main"

[scripts]
path = ".syscribe/scripts"

[plantuml]
theme = "plain"
base_url = "https://model.internal:3000"

[baselines]
element_dir = "model/Baselines"
manifest_dir = "baselines"

[overlays]
dir = "Overlays"

[users]
alice = "Alice Nakamura"
bob = "Bob Patel"

[planning]
require_testcase_evidence = true

[traceCode]
roots = ["crates", "scripts"]
units = [
  { kind = "cargo-crate", under = "crates" },
  { kind = "file", under = "scripts", extensions = ["sh", "py"] },
]
validate = true

[references]
open_markers = ["to confirm", "TBC", "pending owner"]
copied_values = true

[profiles.ci]
promote = ["W015", "W300"]
status = "approved"

[matchers]
rs = ["fn\\s+(\\w+)\\s*\\("]

[remote]
download = "curl -sSfL {url} -o {dest}"
cache_dir = ".syscribe/cache"

[units]
kWhr = "kilowatt-hour"

[agents]
protected_paths = ["model/Safety/**"]
actors = ["agent-*"]
claim_ttl = "24h"

[types.Habit]
idPrefix = "HAB"
statuses = ["active", "paused", "retired"]
recurs = true

[types.Habit.fields.target]
type = "number"
unit = "min"
range = "1.."

[due]
within = "P30D"
```
