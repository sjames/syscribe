# Validation

`VALIDATION · OVERVIEW`

The validation engine is a Rust library (`syscribe-model`) that runs every parse-time and model-time check in a single pass over all loaded elements. It is invoked by both the CLI report tool and the web server (which exposes results at `/api/validation`).

## Running validation

```bash
# Markdown report to stdout
cargo run --package syscribe -- -m model/

# JSON via the web API (server must be running)
curl http://localhost:3000/api/validation
```

## Finding structure

Each finding has:

| Field | Description |
|---|---|
| Code | `E___` (error), `W___` (warning) or `I___` (informational) |
| File | Path to the `.md` file |
| Message | Human-readable description |
| Severity | `Error`, `Warning` or `Info` |

Errors block a clean build (exit `1`). Warnings are advisory unless promoted by a CI gate (`--deny`, `--max-warnings`, `--warnings-as-errors`, `--profile`; exit `2`). Informational findings never change the exit status unless selected with `--deny`.

## Rule groups

Ranges are inclusive and name the codes actually in use; gaps inside a range are unassigned or retired numbers. Many groups are **opt-in** — dormant until the model uses the feature (a `FeatureDef`, `[repos]`, `[linkTypes]`, a `Baseline`, a `foreignFormat:` package, …).

| Range | Group | Description |
|---|---|---|
| E000–E015, E019–E027 | Parse-time | Missing frontmatter delimiter (E001), invalid YAML, required fields, ID patterns, status/testLevel/integrity enums, Gherkin structure, ASPICE fields, ID-digit cap (E023), removed `title:` (E025; E003/E024 retired); E000 is an internal fallback that should never appear |
| E016–E018, E107 | Cycle detection | Cycles in `supertype:`, `derivedFrom:`, `subsets:` and `typedBy:` graphs |
| W001–W010, I010, I012 | Parse-time and source drift | Normative `shall`, leaf test coverage (W002/W003), orphan requirements, SIL/ASIL pairing, unused type defs, missing `type:`, `sourceFile`/test-function drift, ingested test results; I010 flags a planned test not yet present; I012 an expired `next-id --reserve` reservation with no element |
| E101–E108, E110–E129 | Cross-reference | Duplicate ids (E101) and qualified names (E108), unresolved or ill-typed `verifies`/`derivedFrom`, scenario names, unresolved `supertype`/`typedBy`/`subsets`/`redefines`/`satisfies` |
| E050, W050 | Build-system integration (§9.10a) | Conflicting `buildExports` variables (`E050`); selected feature exporting nothing (`W050`, catalogued but not currently emitted) |
| E200–E252, E254, E256–E258 | Product lines (§9) | Configuration and FeatureDef fields, feature lifecycle (E246, E258), parameter binding (E202–E207, E222, E229, E230), parameter `drives:` (E256, E257), derived parameters and constraint evaluation (E248–E251), `appliesWhen` (E209, E228), feature-model constraints (E212, E213, E219–E221), `feature-check --deep` (E223–E225, E227), `--config` escapes (E226), single-file feature models (E231–E233), Configuration inheritance (E215, E234–E237, E245), alternative entries and bound values (E252, E254) |
| W011–W027, W048, W234–W237, W239–W241, W245–W246, W248, W252–W253, W255–W256 | Product-line warnings (§9) | t-wise interaction coverage of the stored Configurations (W255, opt-in `[variability] interaction_coverage`), Feature lifecycle (W236, W237, W241), Deprecated `bindTo:` (W256), Dead/always-selected features, untested active requirements, unbound parameters, false-optional, escaping/violable references, orphan features, runtime bindings, empty gating packages, misplaced feature-model fields, machine parameters with no default, duplicate or non-exclusive same-name entries (W252, W253), undeclared or stale Configuration overrides (W234, W235) |
| W023, W028, W029, W089 | Implementation and external refs | Missing `implementedBy:` path or `path#symbol` symbol (§12.8), duplicate `extRef`, unmeasured `wcet:` claim |
| W030–W040 | Safety↔security | Co-engineering, cyber-risk treatment and CAL, HW metrics, freedom from interference, attack-tree feasibility, responsibility and independent assessment, orphan GSN nodes |
| W041–W047, W049, W051, W052, W056, W057, W058, W059, W065, W066, W068, W069 | Schema hygiene | Nested `custom_fields`, non-basic names, standard-library typos and unit/quantity mismatches, stereotype tagged values, `[ids.prefixes]` entries, unrecognised frontmatter keys |
| E300–E304 | ADR | ID pattern, required fields, status enum, reqDomain/domain enums |
| E330, W324, W325 | Amendments (§8.17.2) | Malformed `amendments:` or an unresolved `ref` (E330); an accepted ADR / confirmed Requirement edited since acceptance with no amendment (W324, opt-in `[traceability] require_amendments`); a scope-change without an owner reference (W325) |
| E332, W330–W332 | Link provenance (§3.20) | Malformed `linkProvenance:` (E332); an entry for a target that is not linked (W330); a review by an agent or by the asserter (W331); a link an external check rejected and nobody reviewed (W332) |
| W326–W328 | Code trace (§12.8.1, `trace-code`) | Opt-in `[traceCode] validate = true`: a code unit no `implementedBy:`/`sourceFile:` names and the baseline does not list (W326), a stale baseline entry — now traced, gone or no longer a unit (W327); a malformed `[traceCode]` entry or unreadable baseline (W328) |
| W329 | Required capabilities (`[syscribe] requires`, `minVersion`) | A model-format capability (`syscribe capabilities` `modelFormat`: `planningPriority`, `unitTable`, `parameterDerivedFrom`, …) the model uses but neither lists in `requires` nor gets from its `minVersion`; add it to `requires`. A syscribe without a required capability, or older than `minVersion`, refuses the model outright |
| E310–E329 | §12 Traceability and metadata | breakdownAdr, parent in satisfies, domain mismatch, deployment allocation, HW/SW independence, `refines:` (E316), stereotype resolution/applicability (E317, E318), typed tagged values (E322–E327), specialisation (E328, E329), stereotype profiles (W316) |
| W760–W762 | Agent policy (`[agents]`) | Agent-made commits that changed a protected path or set a human-only status (found from git history); a malformed `[agents]` entry (an agent-written answer to a reserved question is `W323`, under PlanningItem) |
| W300–W316 | Traceability and planning warnings (incl. `W312` failing verifier, `W313`/`W314` ADR supersession, `W315` unfinished achieved work product) | Leaf satisfaction, domain refinement, proposed breakdown ADR, deployment domain, parent integration tests, unsatisfied safety mechanism, use cases without `refines:` (W301 retired); PlanningItem staleness, roster, completion bar, overlapping work (W308–W311) |
| E400–E405, W400–W422 | Diagrams (§8.16) | Mermaid/PlantUML bodies, companion SVG/PUML, `pumlMode`, diagramKind, subject/shape/edge resolution, malformed `shapes:`/`edges:`/`layout:` manifests and stale pins, derived-diagram `include:`/`exclude:` and subject type, SVG ids and hrefs, Mermaid annotations, operation types, PlantUML style file, flow kinds and the `[diagram]` table, IBD `groupBy:`, views (`include:` mapping, named `style:`, `layout:` hints), a Component diagram's unmatched socket (W422) |
| E882–E889, E930–E939, E966, I011, W070–W080, W929, W933, W935, W936, W938 | Behavior (§22.1, §22.4) | State-machine completeness (dead/trap/initial/parallel/transitions), sequence-diagram send/receive completeness |
| E500–E508, W500–W505, W930 | Allocation, derive, structure | Allocation resolution, `derive:` cycles/parse/unknown elements, View viewpoint/expose, exhibitsStates, redundant or misplaced allocations |
| E510–E515, W510–W512, W514 | Multi-repository (§14) | Circular import, missing path, cross-repo ref resolution, import alias/qname, duplicate stable ID, ref pin / drift / submodule gitlink |
| E516–E519, E523–E525, W513 | Hierarchical product lines (§14.7) | `subConfigurations:` dangling / wrong type / not internally valid; cross-tier `parameterBindings:`; the lower tier's `exports:` (E524, E525); open required parameters across the subtree |
| E520–E522, W520 | Release baselines (§8.19) | Drift of a released (E520) or approved (W520) baseline, seal/manifest tamper, unresolved `supersedes` |
| E530–E532, W530–W534 | Reserved | Parked sandboxed-WASM plugin design (`ADR-SYS-PLUGIN-001`); never emitted |
| W540–W544 | SysML v2 submodel ingestion | Stray `.md` in a submodel, unreadable/unparseable `.sysml`, truncated feature chains, unmapped constructs, reversed multiplicity bounds |
| E550–E554, W550–W554 | Stdio plugins and generators | Missing command or `[plugins]` entry, plugin kind mismatch, results-plugin or generator failure, execution failure, bad envelope, dropped elements, generated-file drift (opt-in) |
| E560–E561, W560–W563 | Annotated source | Bad `annotationFormat:` config, invalid marker YAML, skipped blocks, conflicting ingestion modes, auto-filled `implementedBy:` |
| E570–E574, W570–W572 | Imported requirements and overlays | Dangling, unsupported or duplicate overlays, source-owned field in an overlay, local field in a base file, stale `baseHash`, overlay inside an imported subtree, malformed `importedFrom:`/`origin:` |
| W090, W097 | Suspect links | A baselined trace-link target, or `implementedBy:` code symbol, changed since review; an anchor's `elementBaselines:` entry for an element it no longer produces (W097) |
| W092–W094 | Item and question references | A citation (`REQ-X#slug`, `REQ-X#5`, `PI-Y#Qn`) of a missing item/question or a duplicate anchor; an open question cited by a non-draft element; an answered question still cited as "to confirm" |
| W110–W119, E130–E132 | Requirement lint and glossary (§8.11.7, §8.11.8) | Vague terms, escape clauses, placeholders, `must`/`should`, unitless bounds, avoided words and EARS mismatches in requirement statements (`req-lint`; in `validate` with `[reqLint] validate = true`); opt-in two-`shall` sentences (W114) and undefined acronyms (W116); malformed config or waivers (W119); malformed Terms (E130), words defined twice (E131), malformed `earsPattern:` (E132) |
| E331, W095, W096, W098 | Value references (§5.8) | An unresolvable value reference in an external `.tex`/`.typ`/`.adoc`/`.html`/`.txt` document, from `lint-docs` (W098); an unresolvable `{{Elem.attr}}` (E331); a literal copy of a linked attribute's current value (W095, opt-in `[references] copied_values`); a literal equal to a previous value from git history (W096) |
| W333 | Knockout screens (§5.8.1) | Opt-in `[references] knockout`: a cited design value or a bound feature parameter that no in-process check notices when it changes (see [Knockout screens](../model-guide/knockout.md)). |
| W091 | Stale results | A recorded test result predates a change to its TestCase or to a requirement it verifies |
| W618–W620 | Evidence transfer across variants | Slice-identical records of two Configurations (or a global record and a direct one) disagree (pass vs fail); malformed `[results] transfer*` settings or `transferable:`; a global pass withheld because the TestCase's slice varies between products (W620) |
| W104 | Untested architecture element | An active, non-abstract `PartDef`/`InterfaceDef`/`ActionDef`/`StateDef` with no direct (`verifiesElement:`) or satisfied-requirement test and no `testExempt:` rationale |
| W099–W103 | Documentation linting (`lint-docs`) | Dangling ids, qnames, SVG refs and image paths in external docs; enumerated package members |
| E600–E608, E893–E894, W600–W601, W610–W617, W891–W892 | TestPlan, test environments and documentation | TestEnvironment fields and `runsOn`, TestPlan fields, members, selection, demonstrates, configurations; empty PartDef/ActionDef docs |
| I910–I914 | Workflow hints (`validate --hints`) | Opt-in informational findings that name the dedicated command: a hand-edited `claimedBy`, a duplicate `evidence:` entry, a `status` outside the type's vocabulary, a prose Questions section (I913) or acceptance section / task list (I914) with no structured field |
| W632 | Traceability policy (`[traceability]`) | Malformed `[traceability]` entries in `.syscribe.toml` (`require_breakdown_adr`, `require_amendments`) |
| E750–E766, W750–W758, I750 | Binding times (§9.7, §9.8) | Inverted binding window; staged Configurations (`bindingStage:`, `parameterNarrowing:`); malformed `[bindingTimes]` entry in `.syscribe.toml`; the late-bound parameter file (`fallback:`, `params check`, including a file whose values break a feature rule or `parameterConstraints:` entry, E763/E764/W755); constraints a staged Configuration's open choices can break (W756, opt-in `[variability] residual_constraints`; W757 malformed `[variability]`); a realisation stage (`realisedAt:`, the build stage) earlier than or inside the window of what it consumes (E765, W758) and a staged Configuration that leaves it undecided (E766) |
| E780–E782, W780–W783, I780–I781 | Recurring checks and expiry dates (§12.15) | Malformed `recurs:`/`completions:`/`repeats:`; under `validate --as-of`: overdue, expired, undeterminable done date, stale calibration status, due soon, expiring |
| E770–E771, W770–W772 | User-defined element types (§12.10a) | Malformed `[types]` declaration, ill-typed declared field, link or relationship field not admitted, undeclared field, former type/field/status name |
| E630–E636, W630–W631 | User-defined link types (§12.10) | Undeclared/malformed `links:`, unresolved targets, source/target type, cardinality, acyclic types, malformed `[linkTypes]` |
| E700–E705, W700, W704 | Review records (§19) | ReviewRecord fields, ID/status/type enums, reviewed-element resolution, dispositions, unreviewed requirements |
| E706–E729, E734–E737, W317–W323, W334, W335 | PlanningItem (§23) | ID/fields/status/itemType/priority (E729), parent resolution and cycle, top-level `achieves`, evidence, leaf-done-needs-evidence, acceptance criteria (E734–E736 malformed or naming no criterion, E737 a done item with an unmet criterion, W335 on another type), `blockedBy`, `assignedTo`, commit evidence checked against git (E728; W334 a `repo:` that is not checked out), the opt-in `[planning]` gates (W319 active TestCase no item names, W320 commit touches none of the item's paths, W321 done leaf without commit evidence, W322 malformed `[planning]`); E718 is a non-scalar `Argument.evidence` entry; W323 an agent answered a question reserved to a person |
| W701–W703 | Safety / ASPICE | verificationMethod on high-ASIL requirements, L5 test for ASIL D, mixed standards |
| E800–E837, W800–W810 | Tier 2 safety and security | HARA/TARA element fields, ID patterns, enums, cross-references; coverage and traceability gaps, security test methods, assets |
| E841–E865, E878–E881, E890–E892, E895, E896–E898, E924, W811–W814, W860, W861, W890, W893, W894 | Integrity and assurance | Integrity-level propagation, safety↔security links, risk treatment, diagnostic coverage, confirmation measures (E924: status enum), GSN arguments and assumptions, dependent failure analysis (E890–E892, W890), timing quantities and budgets (E895, W893), assets, decomposition pairs |
| E866–E877, W060–W064 | Budgets and trade studies (§22.2, §15) | Budget expressions and bounds; TradeStudy fields, criteria, scores, decision |
| E900–E923, E927, W900–W905, W926–W928, W931–W932 | Tier 4 FTA / FMEA / attack trees | FaultTree, FMEA, TARA sheet and attack-tree fields, IDs, enums, inputs, RPN, cross-links |
| E940–E941 | Tier 4 TARA container | TARASheet fields and ID pattern |
| E950–E956, E925, E926, W950–W953 | IEC 62443 (§13) | Zone/Conduit fields, IDs, status (E926), SL range (E925), resolution, Security-Level gaps |
| W934 | Audit policy (`[audit]`) | Malformed `[audit]` entries in `.syscribe.toml` |
| E980–E984, W980–W987 | Fault-tree analysis (GH #211–#213) | Gate cycles, arity, value ranges, reachability, stray nodes, CCF groups, `missionTime`; W985–W986 flag missing diagnostic data / exposure time in the cut-set driven `metrics` |
| E985–E986, W988–W989 | Safety targets (GH #343) | Malformed `SafetyGoal.target:`, a `rateStatus` outside the vocabulary, a claimed rate above the plausibility bound, malformed `[reliability]` entries |
| E990–E992, W990–W993 | Behavioural model trace (`models:`, `role:`, §12.11) | Unresolved or non-architecture `models:` targets, port correspondence and direction, uncovered architecture ports, connection correspondence, TestCase subjects that cannot evidence a requirement, unknown `role:` values, `models:` on an environment part |
| E942–E944, W940–W946 | Fault-injection campaigns and residual risk (§12.14) | Malformed or dangling `ResidualRisk` decisions, defeats no decision names, decisions the recorded campaign contradicts, stale or expired decisions, campaigns recorded on an older composite, an unreadable record file, decisions the latest record no longer checks |
| W994–W995 | Executable evidence (`@verifies`, §12.12) | Scenario `@verifies` tags or `# verifies:` comments naming a requirement outside the TestCase's `verifies:`, and requirements no tagged scenario claims |
| W996 | System context (`role: external`, §12.13) | A port of a product part in a context composite that connects to nothing |
| E650, E651, W650 | Stereotype checks and selectors (GH #379, #376) | A `MetadataDef` `checks:` entry fails on a carrier, or is malformed; a malformed stereotype selector |
| E673–E675 | Operation calls (GH #398) | A call's `operation:` does not resolve, its arguments do not match the operation's parameters, or a value has the wrong kind or unit |
| E670–E672 | Operations (GH #364) | An operation's `errors:` or `realizedBy:` is wrong, or its signature differs from the realising `ActionDef`'s |
| E680–E683 | Data types (GH #366) | An `AttributeDef`'s `range`/`pattern` is malformed, its `default` or a bound value violates them, or a subtype widens them |
| E684–E688, W684–W686 | Usage conformance (GH #599) | A value against its feature's effective type (inherited through redefinition): an enumeration value that is no literal of the feature's enumeration, a reference that resolves to nothing or to an element of another type (also `subsets:`), a value count outside the multiplicity; a variation holding a non-variant or specialising a variation, a choice that names no variant; a usage marked `isComplete: true` that omits an inherited mandatory attribute |
| E740–E744, W740 | Software unit level (GH #371) | A part's `level` is unknown, or a `level: unit` part lacks a code link (or symbol), a requirement, a unit test or a containing component |
| E730–E733, W734 | Deployment (GH #370, GH #567) | A part's `deploymentKind` is unknown, nodes nest out of order, a component sits on two nodes without `replicated`, a node has lower integrity than its component, or a software component is deployed on no node |
| E690–E694, W694 | Resource budgets (GH #368, #565) | Software memory or CPU allocated to a hardware part exceeds its capacity and margin; a malformed size or margin; a requirement's `budgetChecks:` malformed (E694) or failing (W694) |
| E660–E663, W660–W664 | Architecture rules (GH #369) | An `ArchitectureRule`: a forbidden dependency (with its path), a shared element where independence is claimed, a malformed rule, or a selector that chooses nothing |
| E640, E641, W640–W642 | Cyber risk configuration (GH #222) | `[cyber]` method/tables in `.syscribe.toml`, per-category impact ratings, attack-potential factors |
| E960–E965, E967, W960–W979 | Security-analysis completeness | TARA row integrity, risk inputs and treatment, attack-tree shape, zone/conduit consistency, `VulnerabilityReport` hygiene |

See [Rule Reference](rules.md) for every code.

## Tool qualification

The validator is itself qualified under ISO 26262 Part 8 §11 (TCL2). The `qual/` directory contains the qualification model — about 470 requirements (`REQ-TRS-*`) and about 480 test cases (`TC-TRS-*`), in Syscribe format, covering the validation codes the tool emits (a catalogue test guards that every emitted code is documented) — along with a shell test runner that invokes the binary against crafted fixture models.

Run `syscribe -m qual/` to validate the qualification model, or `bash qual/tests/run_qual.sh` to execute the full TCL2 test suite. See [Tool Qualification](../tool-qualification/index.md) for the complete story.

## Demo model

The UAV demo model in `model/` validates with **0 errors**. Its remaining warnings are deliberate, advisory findings (for example unused type definitions, use cases without `refines:`, and test plans naming draft test cases) that show what the checks report; run `syscribe -m model/ validate` for the current list.

## Computed reverse indices

The validator builds two reverse indices that the report and web API expose:

- `verified_by[req_id]` — list of active TC IDs covering this requirement
- `derived_children[req_id]` — list of child requirement IDs derived from this requirement
