# Syscribe Validation Rule Codes

## Parse-time errors — core (E001–E015, E023–E025, E300–E304)

| Code | Condition |
|---|---|
| `E000` | Internal fallback for an unrecognised walker-pass finding code (derive `E504`–`E506`, SysML v2 ingestion, plugins, …; should not appear in a healthy model) |
| `E001` | File does not begin with `---` (missing frontmatter delimiter) |
| `E002` | YAML frontmatter is not valid YAML 1.2 |
| `E003` | **RETIRED** — never emitted. There is no strict mode; an unrecognised top-level frontmatter key is the warning `W047`. |
| `E004` | A required field is absent |
| `E005` | `type:` value is not in the element type inventory nor a type declared in `[types]` of `.syscribe.toml`; the message lists the declared types (or says none are declared and how to declare one) |
| `E006` | `id:` present but does not match the required pattern for the element type |
| `E007` | `status:` value is not in the allowed enum for the element type (on a `FeatureDef` or `featureTree:` entry: `proposed`, `active`, `deprecated`, `retired`; absent means `active`, ADR-SYS-FEATLIFE-001) |
| `E008` | `testLevel:` is not in `L1`–`L5` |
| `E009` | `silLevel:` is not an integer in 1–4 |
| `E010` | `asilLevel:` is not `QM`, `A`–`D` (or decomposition notation such as `B(D)`); the message lists the valid values |
| `E011` | Native `TestCase` body has no ` ```gherkin ` fenced block |
| `E012` | Native `Requirement` body has no normative text before the first `##` heading |
| `E013` | Both `verifies:` and `verifiesElement:` are absent or empty on a `TestCase` |
| `E014` | `Scenario Outline:` block has no `Examples:` table |
| `E015` | First Gherkin block has no `Feature:` line |
| `E019` | `dalLevel:` is not in `A`–`E` (DO-178C) |
| `E020` | `verificationMethod:` is not `test`/`inspection`/`analysis`/`demonstration` |
| `E021` | `coverageTarget:` is not `statement`/`branch`/`MCDC` |
| `E022` | `requirementKind:` is not `stakeholder`/`system`/`software`/`hardware`/`process`/`regulatory`/`deliverable` |
| `E050` | Two selected features export the same `buildExports` variable name, unresolved by `buildOverrides:` (opt-in; §9.10a) |
| `E251` | A `CalculationDef` with `buildVar:` cannot be evaluated for the Configuration `build-config` was asked for (unresolved input, cycle, domain error, a fractional result for an `integral: true` calculation, a missing parameter value) |
| `E023` | A stable-ID numeric suffix is longer than the configured maximum (`[ids] max_digits`, default 8). The minimum (3) is enforced by `E006`. |
| `E024` | **RETIRED** — formerly flagged a `name:` field on an id-identified type. `name` is now the single, required label on every element, so this code is no longer emitted. |
| `E025` | The removed `title:` field is declared on an element (any type, id-identified or name-identified). The `title` field is removed — rename it to `name`. |
| `E026` | A §3.10 locale documentation variant (a file with `locale:` and `qualifiedName:`) names a `qualifiedName:` that resolves to no element — its documentation cannot be attached, so the file is kept as its own element (§3.10) |
| `E027` | A §3.10 `about:` comment names an entry that resolves to no element (by qualified name or stable id) — the comment cannot be attached to it; the other entries still attach, and when none resolves the file is kept as its own element (§3.10) |
| `E300` | `ADR.id` does not match `ADR-*` pattern |
| `E301` | `ADR` missing `id`, `name`, or `status` |
| `E302` | `reqDomain:` is not `system`, `hardware`, or `software` |
| `E303` | `domain:` is not `system`, `hardware`, or `software` |
| `E304` | `ADR.status` not in `proposed · accepted · deprecated · superseded` |
| `E320` | `ADR.supersedes:` names an element that does not resolve or is not an `ADR` |
| `E321` | An `ADR` is on a `supersedes:` cycle (a self-reference included) |
| `E330` | `amendments:` on an `ADR` or `Requirement` is malformed — not a list of mappings, an entry missing `date`/`by`/`reason`/`kind`, an unknown key, a `date` that is not an ISO date (`YYYY-MM-DD`), a `kind` other than `clarification`/`scope-change` — or an entry's `ref` resolves to nothing (not a question `PI-X#Qn` that exists, an element id or qualified name, or a commit of the model's repository). Fix: correct the entry, or add it with `syscribe set <id> amendment.add kind=clarification\|scope-change reason="…" [ref=…] --by <you>`, which checks it first (GH #454) |
| `E332` | `linkProvenance:` (or an anchor's `elementLinkProvenance:`, GH #575) is malformed (§3.20, `ADR-SYS-LINKPROV-001`): not a map from a link target to a mapping, an entry with no `method:`, a `method`/`verdict` outside its vocabulary, an unknown key, a date that is not ISO (`YYYY-MM-DD`), a `confidence` outside 0..1, or `reviewedAt:` without `reviewedBy:`. A malformed entry is ignored, so its link is unattributed |

## Model-time errors — core (E101–E106, E310–E315)

| Code | Condition |
|---|---|
| `E016` | Cycle detected in the `supertype:` graph |
| `E017` | Cycle detected in the `derivedFrom:` graph |
| `E018` | Cycle detected in the `subsets:` graph |
| `E101` | Two elements have the same `id:` value |
| `E102` | `verifies:` reference cannot be resolved |
| `E103` | `derivedFrom:` reference cannot be resolved |
| `E104` | `verifies:` resolves to something that is not a native `Requirement` |
| `E105` | `derivedFrom:` resolves to something that is not a native `Requirement` |
| `E106` | `testFunctions[].scenario` does not match any Gherkin scenario title in this file |
| `E107` | Cycle detected in the `typedBy:` graph (including a usage typed by itself) |
| `E108` | Two elements — any origin (hand-authored, FMEA/TARA row explosion, SysMLv2 ingestion, stdio plugin, annotated source) — share a qualified name; names both files |
| `E110` | `supertype:` reference cannot be resolved |
| `E111` | `typedBy:` reference cannot be resolved (element-level or an inline `features:` entry) |
| `E112` | `subsets:`, `references:` or `crosses:` reference cannot be resolved |
| `E113` | `redefines:` reference cannot be resolved, or names no feature the owner inherits (a feature never redefines itself or a sibling); the message lists the features it may name, closest first |
| `E114` | `satisfies:` reference cannot be resolved |
| `E115` | A behavior-field reference cannot be resolved: sub-action or parameter `typedBy`, `payload`, `includes`, `extends[].target`, `subject`, `result`, `returnType` |
| `E116` | A `successionConnections`/`bindingConnections`/`flowConnections` endpoint (or `after`/`before`) names no sub-action, control node or parameter of the element (`start`, `done` and a child element of the action or case are valid endpoints) |
| `E117` | A behavior field holds a value outside its closed vocabulary: sub-action or control-node `kind`, `loopKind` (`while`/`until`/`for`/`loop`), parameter `direction`; or a `loopKind: loop` sub-action carries a `condition:` (GH #580) |
| `E118` | `multiplicity:` is malformed (not `N`, `N..M`, `N..*`, `*` or names) or its lower bound exceeds its upper bound — on an element or an inline `features:` entry |
| `E119` | `visibility:` is not `public`, `protected` or `private` |
| `E120` | `supertype:` is declared on a usage (`Part`, `Port`, `Attribute`, …) — type it with `typedBy:` and specialize with `subsets:` |
| `E121` | `isVariant: true` on an element that is neither a member of an `isVariation: true` element nor names one in `variantOf:`; checked on every origin (Markdown, stdio plugin, annotated source, `.sysml` submodel) |
| `E122` | An `EnumerationDef` has no `values:`, or specializes another `EnumerationDef`; checked on every origin |
| `E123` | A usage is typed by a definition of the wrong kind (`Part` by a `PortDef`, `Port` by a `PartDef`, an `Attribute` by an `ItemDef`, …; an `Attribute` with `isReference: true`, a kindless `ref`, may be typed by any definition; the message names the fix, see §8.3.0a), or `conjugates:` is not a `PortDef` naming a `PortDef` |
| `E124` | A value `Enum::literal` names a literal the `EnumerationDef` does not declare |
| `E125` | An `InterfaceDef` or `ConnectionDef` declares `ends:` with fewer than two entries |
| `E126` | An `imports:` target, `aliases:` `for:` target or `dependsOn:` entry does not resolve (a library package or a name in a loaded peer repo is accepted) |
| `E127` | A `connections:` endpoint feature chain whose first segment is not a member of the element it is looked up in (the chain is followed through `typedBy:`/`supertype:`, into a `[repos]` peer element's members when the type resolves only in a peer — REQ-TRS-REPO-002; an untyped, library or unresolved type ends the walk). Never `E512`, even with `[repos]` configured |
| `E128` | A send/accept `via:`/`to:` chain (a `SendAction`/`AcceptAction` sub-action, or a state transition's `accept: {via:}`) whose first segment names no port, part, element or inline feature anywhere in the model; `flowConnections:` `from`/`to` and `successionConnections:` `after`/`before` endpoints on a structural element are walked like `connections:` endpoints (`E127`/`W056`) |
| `E129` | A `TestCase`'s `verifiesElement:` entry resolves to something other than a `PartDef`, `InterfaceDef`, `ActionDef` or `StateDef` (an unresolved entry is `E102`; REQ-TRS-TCELEM-001) |
| `E310` | `Requirement` has `derivedFrom:` but no `breakdownAdr:` |
| `E311` | `breakdownAdr:` cannot be resolved or resolves to a non-`ADR` element |
| `E312` | A parent `Requirement` (has `derivedChildren`) appears in a `satisfies:` list |
| `E313` | `satisfies:` connects an architecture element and a requirement with incompatible `domain`/`reqDomain` |
| `E314` | `PartDef`/`Part` with `isDeploymentPackage: true` has no allocation to a `hardware` element in any §12.9 form (`Allocation` element top-level or per `features:` entry, `allocatedTo:` on the part, legacy authored `allocatedFrom:` on the target) |
| `E315` | `domain: software` element has `supertype:`/`typedBy:` referencing `domain: hardware`, or vice versa |
| `E316` | A `refines:` operand on a `UseCaseDef`/`UseCase` or behavioral `ActionDef`/`Action`/`StateDef`/`State` does not resolve, or resolves to a non-`Requirement`/`RequirementDef` |
| `E319` | Results-gated: `Requirement` at `verified` has an active verifying `TestCase` whose ingested verdict is Fail |

## Warnings — core (W001–W007, W300–W305, W312)

| Code | Condition |
|---|---|
| `W001` | Native `Requirement` normative text contains no `shall` |
| `W002` | Leaf `Requirement` at `approved`/`implemented` has no active `TestCase` in `verifiedBy` (parents are covered by `W305`) |
| `W003` | `Requirement` at `verified` but `verifiedBy` is empty or all entries are `retired` |
| `W004` | `sourceFile:` path does not exist on disk relative to model root |
| `W009` | A TestCase `testFunctions[].function` is not found in its `sourceFile` (live source-drift; planned/draft TestCases report `I010` instead) |
| `W005` | Native `Requirement` has no upstream link (`derivedFrom:`, `derivedFromSafetyGoal:` or `derivedFromCybersecurityGoal:`) and no `derivedChildren` (possible orphan) |
| `W006` | Both `silLevel:` and `asilLevel:` set on the same element — incompatible standards |
| `W007` | A type definition (e.g. `PartDef`, `PortDef`, `ItemDef`) is defined but never used as a `supertype:` or `typedBy:` type by any element. An operation signature is a use: a parameter's `typedBy:`/`type:`, a `returnType:` and an `errors:` entry. (An unrecognised frontmatter key is `W047`.) |
| `W008` | Element has no `type:` field — it will be ignored by most commands |
| `W010` | An `active` `TestCase`'s `testFunctions[].function` last failed, was ignored/skipped, was flaky (passed only after a retry), or was absent in the ingested test results (`ingest-results` sidecar or `validate --results`). Inert unless results have been ingested; gate with `--deny W010`. (The product-line unbound-required-parameter warning is `W017`.) |
| `W300` | Leaf `Requirement` at `approved`/`implemented` has no satisfying architecture element (not raised for `requirementKind` `process`/`regulatory`/`deliverable`) |
| `W301` | **Retired** (GH #121) — no longer emitted; a leaf may be satisfied by several elements |
| `W302` | Leaf `Requirement` at `implemented`/`verified` still has `reqDomain: system` (not raised for non-allocatable kinds) |
| `W303` | `breakdownAdr:` references an ADR with `status: proposed` while the requirement is `approved`, `implemented` or `verified` |
| `W304` | `isDeploymentPackage: true` combined with `domain: hardware` |
| `W305` | Parent `Requirement` at `approved`/`implemented`/`verified` has no active `TestCase` at `testLevel: L3`–`L5` |
| `W313` | An `accepted` `ADR` supersedes an ADR whose status is not `superseded` |
| `W314` | A non-draft element's `breakdownAdr:` resolves to a `superseded` ADR (cite its successor) |
| `W324` | Opt-in, `[traceability] require_amendments = true` (GH #454): an `accepted` `ADR`, or a `Requirement` at `approved`/`implemented`/`verified`, whose normative content (body plus normative frontmatter — the suspect projection, without `status`, `amendments` or editorial fields) changed since the commit that set that status, with no `amendments:` entry dated on or after the latest change. The status commit is the oldest of the newest unbroken run of commits of the file at such a status (`git log --follow`, at most `[agents] audit_limit`, default 200); an uncommitted edit counts: plain `validate` reads no clock, so it is recorded only by an `amendments:` entry the working tree adds to the newest committed version, while `validate --as-of <date>` dates it that day and asks for an entry dated on or after it (ADR-SYS-RECUR-001; commits are dated in UTC by their author timestamp). No git, or the status set only in the working tree: nothing is reported. Fix: `syscribe set <id> amendment.add kind=clarification\|scope-change reason="…" [ref=…] --by <you>`; to replace a decision instead, write a new ADR with `supersedes:` |
| `W325` | A `kind: scope-change` amendment has no owner reference: no `ref`, or its `ref` is not an answered question (`PI-X#Qn` with `status: answered`), a `ReviewRecord`, or a commit made by a person (one with a `Syscribe-As: human` trailer, or with no `Syscribe-Actor` trailer and an author matching none of `[agents] actors`). Fix: get the owner's decision recorded — answer the question, or file the ReviewRecord — and set `ref:` to it (GH #454) |
| `W326` | Opt-in, `[traceCode] validate = true` (GH #451): a code unit under the `[traceCode]` roots (a cargo crate, a build directory or a file, per the `units` rules) that no `implementedBy:` or `sourceFile:` names — not the unit itself, a file inside it, or a directory containing it — and that is not in the trace-code baseline: code added without a design element or TestCase. Fix: add the design element (`implementedBy:`) or TestCase (`sourceFile:`) that names it; or, for accepted backlog, run `syscribe trace-code --write-baseline` and replace its `TODO` with the reason. Gate with `--deny W326`; `syscribe trace-code` lists the same set (exit 2) |
| `W327` | Opt-in, `[traceCode] validate = true` (GH #451): a trace-code baseline entry that no longer describes untraced code — the unit is now traced, its path no longer exists, or it is no longer a code unit under the `[traceCode]` rules. The baseline only shrinks, so a fixed entry must be removed. Fix: `syscribe trace-code --write-baseline` drops every stale entry and keeps the other reasons. Gate with `--deny W327` |
| `W328` | A malformed `[traceCode]` entry in `.syscribe.toml` (GH #451): the value is not a table, an unknown key (known: `roots`, `units`, `exclude`, `build_files`, `baseline`, `validate`, snake_case or camelCase), `roots` missing/empty, naming no directory, or naming one that resolves outside the repository root (GH #589 — its files are not listed; for code in another git repository set `repo_root` to a common parent, or use a submodule), a `units` entry with an unknown `kind` (known: `cargo-crate`, `build-dir`, `file`) or key, a non-boolean `validate`, or an unreadable baseline file. The entry is ignored (`validate` keeps going; `syscribe trace-code` refuses to run, exit 1). Fix the entry; `syscribe help trace-code` shows the shape |
| `W329` | A model uses a model-format capability (`syscribe capabilities`, `modelFormat`: e.g. `planningPriority` for `PlanningItem.priority`, `unitTable` for `[units]`, `parameterDerivedFrom` for a parameter's `derivedFrom:`) that its `.syscribe.toml` does not list in `[syscribe] requires` and whose `since` is above the declared `minVersion` (GH #496, #629). The message names the capability, its `since` and what it covers; add the name to `[syscribe] requires` (a syscribe without it then refuses the model, exit 1). Raised on the element, or on `.syscribe.toml` for a config key. Nothing when the model declares neither `minVersion` nor `requires`; gate with `--deny W329`. An older syscribe refuses a model whose `minVersion` it does not meet, and one that lacks a required capability |
| `W330` | A `linkProvenance:` entry (or an anchor's `elementLinkProvenance:` entry for one of its elements) names a target the element does not link to: the link was removed, or the key is not written as on the link. Remove or correct the entry; gate with `--deny W330` |
| `W331` | A recorded review of a trace link does not count: `reviewedBy:` matches `[agents] actors`, or names the actor that asserted the link, or it is recorded in the own source of an element without a file of its own (a comment block, plugin output), whose reviews live on its anchor's `elementLinkProvenance:` (GH #575). A person reviews it with `link-review accept <src> <tgt> --by <name> --as-human`; gate with `--deny W331` |
| `W332` | An external check rejected a trace link (`linkProvenance.<target>.check.verdict: rejected`) and no person has reviewed it. Correct or remove the link, or review it with `link-review accept`; gate with `--deny W332` |
| `W333` | Opt-in, `[references] knockout = true` (GH #585, `ADR-SYS-KNOCKOUT-001`): a design value cited as `{{Elem.attr}}` by a non-draft `Requirement` or `TestCase`, or a feature parameter bound by a non-draft `Configuration`, that no in-process check notices when it changes: graded `unnoticed` or `mentioned-only` by the constraint, budget and `parameterConstraints:` checks of a knockout screen, raised by a fresh `knockout --record` entry when one is better (with `knockout_ring = "near"` also `loose`). Reported on the holder's file (a parameter: on the Configuration's), with the lens, the mentions and any unwired literal copies in machines, scenario steps or linked constraints. Add a check that reads the value, or record a screen that includes the scenarios (`knockout --config <C> --record`); see `syscribe help knockout`. |
| `W315` | A `done` `PlanningItem` achieves a non-Requirement work product (`SafetyGoal`, `CybersecurityGoal`, `ADR`, `Argument`, `TestPlan`, `Baseline`) whose status is still `draft`/`review`/`proposed` |
| `W312` | Results-gated: `Requirement` at `approved`/`implemented` has an active verifying `TestCase` whose ingested verdict is Fail |
| `W306` | A high-integrity `Requirement` (`silLevel >= 4`/`asilLevel: D`) is not a fully integrated safety mechanism — draft, unsatisfied (leaf), or active in no `Configuration`. Gate with `--deny W306` |
| `W307` | A non-`draft` `UseCaseDef` carries no `refines:` link to a requirement (advisory, draft-suppressed; `--deny W307`) |
| `I010` | Informational: a **planned** `TestCase` (`status: draft`/`review`/`approved`) has a `sourceFile:` or `testFunctions[].function` that is not present yet — the planned-verification counterpart of `W004`/`W009`; never affects the exit status |
| `I750` | Informational (`validate --config`): an element is variant-retained — the staged Configuration's projection keeps it because its `appliesWhen:` depends on a feature still open at that stage; also listed by `residual` (§9.8). Never affects the exit status |
| `I012` | Informational: a reservation made by `next-id --reserve` (GH #432) is older than `[ids] reservation_ttl` (default 24 h) and no element has its id; the next `next-id` run frees it, or release it with `next-id --release <id>`. Reported on the reservation store file; never affects the exit status |
| `I011` | Informational: plant fields (`fmu:`, `plants:`, `plantStep:`, `plantConnections:`) are present but this build has no FMI support, so they are not checked (rebuild with `cargo build --features fmi`) |
| `I910` | Informational (`validate --hints` only): a `PlanningItem` has `claimedBy` without `claimedAt` — `claim` always writes both, so the claim was hand-edited; use `claim <id> --by <agent>` / `release <id>` |
| `I911` | Informational (`validate --hints` only): the same `evidence:` entry (same `ref:` or `path:`) is listed more than once |
| `I912` | Informational (`validate --hints` only): `status` is outside the type's vocabulary; names the nearest valid value and the `set <id> status=<value>` command that applies it |
| `I913` | Informational (`validate --hints` only): a `PlanningItem` body has a *Questions* heading while `questions:` is empty — record each with `set <id> question.add text=…` so `syscribe questions` can track it |
| `I914` | Informational (`validate --hints` only): a `PlanningItem` body has an *Acceptance criteria* or *Definition of done* heading, or a Markdown task-list line (`- [ ]`, `- [x]`), while `acceptance:` is empty — record each criterion with `set <id> acceptance.add text=…` so `validate` and `done` check it (GH #624). Nothing is inferred from the prose |

## Safety / ASPICE warnings (W701–W703)

| Code | Condition |
|---|---|
| `W701` | `Requirement` with `asilLevel: B`, `C`, or `D` has no `verificationMethod` |
| `W702` | `Requirement` with `asilLevel: D` has no active `TestCase` at `testLevel: L5` (HIL) |
| `W703` | Both `asilLevel:` (ISO 26262) and `dalLevel:` (DO-178C) set on the same element |

## Integrity level propagation (E841–E843, W808)

Once an element in the traceability chain has `asilLevel`, `silLevel`, or `plLevel`, all
downstream elements reached via `derivedFromSafetyGoal:`, `derivedFrom:`, or `satisfies:`
must also carry the same field. A lower level is allowed only with `breakdownAdr:`.

| Code | Condition |
|---|---|
| `E841` | `derivedFromSafetyGoal:` element missing integrity level when `SafetyGoal` has one |
| `E842` | `derivedFrom:` element missing integrity level when parent `Requirement` has one Also applies when the target is a `[repos]` peer element (its declared level; nothing propagates, GH #544). |
| `E843` | `satisfies:` element missing integrity level when the satisfied `Requirement` has one Also applies when the target is a `[repos]` peer element (its declared level; nothing propagates, GH #544). |
| `W808` | Element's integrity level is lower than its source but no `breakdownAdr:` is set Also applies when the target is a `[repos]` peer element (its declared level; nothing propagates, GH #544). |

Level ranking: `asilLevel` A < B < C < D; `silLevel` 1 < 2 < 3 < 4.

## Confirmation measures & DIA/CIA responsibility (E847–E851, E924, W038, W039)

| Code | Condition |
|---|---|
| `E847` | `ConfirmationMeasure` missing `id`, `name`, or `status` |
| `E848` | `ConfirmationMeasure.id` does not match `CM-*` pattern |
| `E849` | `ConfirmationMeasure.measureType` not in `confirmation_review · functional_safety_audit · functional_safety_assessment · cybersecurity_assessment` |
| `E850` | `ConfirmationMeasure.independenceLevel` not in `I1 · I2 · I3` |
| `E851` | A `confirms:` ref does not resolve to any model element |
| `E924` | `ConfirmationMeasure.status` not in `planned · in_progress · completed` |
| `W038` | A non-draft work product (`Requirement`, `PartDef`, `Part`, `SafetyGoal`, `CybersecurityGoal`) has no `responsibility:` field. **Opt-in:** dormant unless some element declares `responsibility:`. Gate with `--deny W038` |
| `W039` | A high-integrity item lacks its required independent assessment: an `asilLevel: D` **or** `silLevel: 3`/`silLevel: 4` `SafetyGoal`/native `Requirement` not confirmed by an I3 `functional_safety_assessment`; or a `calLevel: CAL4` `CybersecurityGoal` not confirmed by an I3 `cybersecurity_assessment`; or a `calLevel: CAL3` `CybersecurityGoal` not confirmed by an I2 or I3 `cybersecurity_assessment`. **Opt-in:** dormant unless at least one `ConfirmationMeasure` exists. Gate with `--deny W039` |

## Tier 2 parse-time errors — HARA (E800–E806, E833–E837)

| Code | Condition |
|---|---|
| `E800` | `HazardousEvent` missing `id`, `name`, or `status` |
| `E801` | `severity` not in `S0 · S1 · S2 · S3` |
| `E802` | `exposure` not in `E0 · E1 · E2 · E3 · E4` |
| `E803` | `controllability` not in `C0 · C1 · C2 · C3` |
| `E804` | `HazardousEvent.id` does not match `HE-*` |
| `E805` | `SafetyGoal` missing `id`, `name`, or `status` |
| `E806` | `SafetyGoal.id` does not match `SG-*` |
| `E833` | `consequence` not in `Ca · Cb · Cc · Cd` (IEC 61508) |
| `E834` | `freqExposure` not in `Fa · Fb` |
| `E835` | `avoidance` not in `Pa · Pb` |
| `E836` | `demandRate` not in `W1 · W2 · W3` |
| `E837` | `plLevel` not in `a · b · c · d · e` |

## Tier 2 parse-time errors — TARA (E807–E824)

| Code | Condition |
|---|---|
| `E807` | `DamageScenario` missing `id`, `name`, or `status` |
| `E808` | `DamageScenario.id` does not match `DS-*` |
| `E809` | `damageSeverity` not in `severe · major · moderate · negligible` |
| `E810` | `impactCategories` entry not in `safety · financial · operational · privacy` |
| `E844` | `DamageScenario`/`ThreatScenario` `hazardRef` does not resolve, or resolves to a non-`HazardousEvent`/`SafetyGoal` |
| `E811` | `ThreatScenario` missing `id`, `name`, or `status` |
| `E812` | `ThreatScenario.id` does not match `TS-*` |
| `E813` | `attackFeasibility` not in `high · medium · low · very_low` |
| `E814` | `attackVector` not in `network · adjacent · local · physical` |
| `E845` | `ThreatScenario.riskTreatment` not in `avoid · reduce · share · retain` |
| `E815` | `CybersecurityGoal` missing `id`, `name`, or `status` |
| `E816` | `CybersecurityGoal.id` does not match `CSG-*` |
| `E817` | `securityProperty` not in `confidentiality · integrity · availability · authenticity` |
| `E818` | `calLevel` not in `CAL1 · CAL2 · CAL3 · CAL4` |
| `E819` | `SecurityControl` missing `id`, `name`, or `status` |
| `E820` | `SecurityControl.id` does not match `SC-*` |
| `E821` | `controlType` not in `prevention · detection · response · recovery` |
| `E822` | `VulnerabilityReport` missing `id`, `name`, or `status` |
| `E823` | `VulnerabilityReport.id` does not match `VR-*` |
| `E824` | `cvssScore` outside 0.0–10.0 |

## Tier 2 cross-reference errors (E825–E832)

| Code | Condition |
|---|---|
| `E825` | `SafetyGoal.hazardousEvents` entry does not resolve to a `HazardousEvent` |
| `E826` | `ThreatScenario.damageScenarios` entry does not resolve to a `DamageScenario` |
| `E827` | `CybersecurityGoal.threatScenarios` entry does not resolve to a `ThreatScenario` |
| `E828` | `SecurityControl.implementsGoals` entry does not resolve to a `CybersecurityGoal` |
| `E829` | `VulnerabilityReport.mitigatedBy` entry does not resolve to a `SecurityControl` |
| `E830` | `VulnerabilityReport.affectedElements` entry does not resolve to any known element |
| `E831` | `derivedFromCybersecurityGoal` does not resolve or resolves to a non-`CybersecurityGoal` |
| `E832` | `derivedFromSafetyGoal` does not resolve or resolves to a non-`SafetyGoal` |

## Tier 2 coverage warnings (W800–W808)

| Code | Condition |
|---|---|
| `W800` | `HazardousEvent` not referenced by any `SafetyGoal.hazardousEvents` (not raised when S/E/C derive QM) |
| `W801` | `SafetyGoal` has no integrity level (`asilLevel`, `silLevel`, or `plLevel`) |
| `W802` | `CybersecurityGoal` not implemented by any `SecurityControl.implementsGoals` |
| `W803` | `VulnerabilityReport` has `status: open` |
| `W804` | `CybersecurityGoal` has no `Requirement` with `derivedFromCybersecurityGoal` pointing to it |
| `W805` | `SafetyGoal` has no `Requirement` with `derivedFromSafetyGoal` pointing to it |
| `W806` | `SafetyGoal` has no `hazardousEvents:` — not grounded in any hazard analysis |
| `W807` | `Requirement` with `derivedFromCybersecurityGoal` has no `verificationMethod` |

## Quantitative HW safety metrics and safety targets (E846, W033, E985, E986, W988, W989)

| Code | Condition |
|---|---|
| `E846` | `diagnosticCoverage` or `latentDiagnosticCoverage` is outside `0.0`–`1.0` |
| `W033` | A `SafetyGoal` with diagnostic-coverage data has a computed SPFM/LFM/PMHF below/above its ASIL/SIL target, or a goal whose project opted in (its own `target:` or a `.syscribe.toml` limit) has a credible rate-only or demand-mode figure (PFH, PFDavg) at or above it (GH #343). Opt-in; gate with `--deny W033` |
| `W985` | A fault-tree event contributing to a `SafetyGoal`'s metrics declares no `diagnosticCoverage` (or, once any event of the goal declares it, no `latentDiagnosticCoverage`) — treated as 0 (conservative); one finding per event and field (GH #213) |
| `W986` | A `SafetyGoal`'s fault tree has dual-point (order-2) cut sets but declares no `missionTime` — PMHF uses a default exposure of 10000 h (GH #213) |
| `E985` | A `SafetyGoal.target:` is malformed: not a mapping, an unknown key, `mode` not `continuous`/`demand`, `value` not a positive number (at most 1 in demand mode), a `unit` that does not fit the mode (`/h` continuous, `probability` demand), or a demand-mode target without a positive `proofTestInterval` duration (GH #343) |
| `E986` | `rateStatus:` on a `FaultTreeEvent` or FMEA row is not one of `verified`, `secondary`, `unverified` (GH #343) |
| `W988` | A `failureRate` claimed as `rateStatus: verified` or `secondary` fails with a probability above the plausibility bound over the tree's `missionTime` (default 0.1; `[reliability] plausibleProbability`); an unverified rate is labelled in the verdict instead (GH #343) |
| `W989` | A malformed `[reliability]` entry in `.syscribe.toml` (a key, an unknown ASIL/SIL level or limit, a value out of range); the entry is ignored (GH #343) |

## Safety↔security co-engineering & cyber-risk (W028, W030, W031, W032)

| Code | Condition |
|---|---|
| `W028` | The same `extRef` value is declared by two or more elements (opt-in; §3) |
| `W030` | A `DamageScenario` whose `impactCategories` includes `safety` has no `hazardRef` (cross-domain gap; opt-in) |
| `W031` | A `ThreatScenario` whose computed risk is `high`/`critical` has no `riskTreatment` and is addressed by no `CybersecurityGoal`. Gate with `--deny W031` |
| `W032` | A `CybersecurityGoal.calLevel` is below the expected minimum CAL for the max risk over its listed threats. Gate with `--deny W032` |

## Freedom From Interference (W034)

| Code | Condition |
|---|---|
| `W034` | For an allocation target with ≥2 sources (edges from the §12.9 unified allocation-edge set), a mixed-criticality source pair has no freedom-from-interference argument (`ffiRationale:` or `accepted` `breakdownAdr:`). An `approved` `DependentFailureAnalysis` whose `analyses` name both sources also excuses the pair. Opt-in; gate with `--deny W034` |

## Integrity-level propagation — ASIL/SIL decomposition and HARA (E865, E878–E880, W811–W814, W860)

| Code | Condition |
|---|---|
| `E865` | ASIL/SIL decomposition siblings (uniformly-lower children, or a QM channel / `decomposedFrom:`) at any integrity level share a `satisfies:` target — channels must be architecturally independent (§22.3) |
| `W860` | An ASIL/SIL requirement (any level) has a single uniformly-lower child — a decomposition needs ≥2 independent channels (§22.3) |
| `E878` | ASIL decomposition children of a parent at ASIL A–D do not form an allowed ISO 26262-9 pair (D = C+A | B+B | D+QM, C = B+A | C+QM, B = A+A | B+QM, A = A+QM); fires when the children claim a decomposition (all lower, a QM channel, or `decomposedFrom:`) (#214) |
| `E879` | `decomposedFrom:` is not an original ASIL A–D, or is lower than the element's own `asilLevel` (#214) |
| `E880` | `ftti:` is not `<number><unit>` with unit `ns`, `us`, `ms`, `s`, `min` or `h` (#215) |
| `W811` | `SafetyGoal` `asilLevel` is lower than the ASIL derived from the S/E/C of its linked `HazardousEvent`s (ISO 26262-3 Table 4) (#215) |
| `W812` | `SafetyGoal` at ASIL C/D or SIL 3/4 has no `safeState:` or `ftti:` (draft-suppressed) (#215) |
| `W813` | `HazardousEvent` has a partial ISO 26262 S/E/C set (some but not all of `severity`/`exposure`/`controllability`; draft-suppressed) (#215) |
| `W814` | `HazardousEvent` mixes ISO 26262 S/E/C parameters with IEC 61508 risk-graph parameters (#215) |

## Safety mechanisms (E896–E897, W894)

| Code | Condition |
|---|---|
| `E896` | `SafetyMechanism` missing `id`, `name` or `status`, `id` not `SM-*`, status outside `draft`/`review`/`approved`/`retired`, or a `reactionTime` that is not a duration (coverage range: generic `E846`) |
| `E897` | A `SafetyMechanism.covers` entry does not resolve or is not an `FMEAEntry`/`FaultTreeEvent`/`Requirement`/`SafetyGoal`/`HazardousEvent` |
| `W894` | A non-draft `SafetyMechanism`'s `reactionTime` exceeds the FTTI of a goal it covers |

## Dependent failure analysis (E890–E892, W890)

| Code | Condition |
|---|---|
| `E890` | `DependentFailureAnalysis` missing `id`, `name`, `status` or `analyses`, `id` not `DFA-*`, status not `draft`/`review`/`approved`/`retired`, or fewer than two `analyses` |
| `E891` | A `DependentFailureAnalysis.analyses` entry does not resolve to any model element |
| `E892` | A `sharedResources` entry is not a mapping, lacks `resource`, has an unknown `kind` or a `couplingFactor` outside 0..1 |
| `W890` | An `approved` `DependentFailureAnalysis` has a shared resource with no `mitigation` |

## GSN safety-argument layer (E852–E860, W040)

| Code | Condition |
|---|---|
| `E852` | `Argument` missing `id`, `name`, or `status` |
| `E853` | `Argument.id` does not match `ARG-*` |
| `E854` | `Argument.argumentType` not in `claim · strategy · solution · context · justification · assumption · undeveloped` (absent → `claim`) |
| `E855` | An `Argument.supports`/`evidence` ref does not resolve to any model element |
| `E856` | `AssumptionOfUse` missing `id`, `name`, or `status` |
| `E857` | `AssumptionOfUse.id` does not match `AOU-*` |
| `E858` | An `AssumptionOfUse.appliesTo` ref does not resolve to any model element |
| `E859` | `AssumptionOfUse.appliesTo` resolves to a non-`SafetyGoal`/`CybersecurityGoal`/`Argument`/`Requirement` (REQ-TRS-SEC-004) |
| `E860` | `ConfirmationMeasure.confirms` resolves to an element that is not a `SafetyGoal`/`CybersecurityGoal`/`HazardousEvent`/`Requirement`/`FaultTree`/`FMEASheet`/`TARASheet`/`ADR`/`Argument`/`TestPlan`/`Allocation` (REQ-TRS-SEC-005) |
| `E718` | An `Argument.evidence` entry is not a scalar reference (expected a string id/qname — e.g. a `PlanningItem`-style `{ref:, path:}` mapping on an `Argument`) |
| `W040` | A `claim`/`strategy` `Argument` has neither `supports` nor `evidence` (orphan GSN node) |
| `E881` | An `Argument` is part of a cycle — it (transitively) supports itself through `supports:` / `evidence:` links (circular reasoning; GH #217) |
| `E882` | a state-machine transition's `accept:` has more than one trigger kind, an unknown trigger key, `via`/`as` without a `payload`, an `after` that is a constant but not a non-negative duration (a variable or expression is typed by `E935` and read when the timer is armed), a `when` that does not parse, or a `done` naming no state of the machine (GH #277) |
| `E883` | a `variables:` entry of a `StateDef` is malformed: not a mapping, no `name`, an invalid or duplicate name, or an initial `value` that does not evaluate (GH #277) |
| `E884` | a transition's or `initialEffect`'s `assign:` has a statement that is not `name := expression`, or assigns a name that is not a declared variable (GH #277) |
| `E885` | `internal:` on a transition is not a boolean, or an internal transition has a `target:` (GH #277) |
| `E886` | a `TestCase` whose `subject:` is an executable state machine has a Gherkin step outside the executable vocabulary (GH #280); for a composite also a malformed `Where`/`Except under` line, an `Except under` with no `Where` before it, a step naming an undeclared property, or a property named twice in one scope; for a state machine or action also any `Where`/`Except under` line (GH #342, §8.12.8); for a state machine or a composite also a malformed action step (`action <A> ran` or `<part> ran action <A>` as a `Given`/`When`, a count that is not a non-negative integer, an order list of fewer than two actions, more than one action in a single-action form; GH #635, §8.12.9) |
| `E887` | an executable `ActionDef` has a wiring error: more than one `else` succession of a decision, an `else` that is not last, a decision with no outgoing succession, a decision guard not in the expression language, a `while`/`until` loop without `condition:`, `loopKind: for`, `loopKind: loop` (it never ends, GH #580), or an `AcceptAction` whose `after:` is not a non-negative duration (GH #276); also, on any `ActionDef`, executable or not, an operation call (`SendAction`/`PerformAction` with `operation:`) whose `timeout:` is not a non-negative duration (PI-SEQ-365#Q2) |
| `E888` | a plant declaration or wiring is malformed (needs the `fmi` feature): an `fmu:` with an unknown key, no `file`, a `kind` other than `cosimulation` or unusable `parameters`; a TestCase `plantStep` that is not a positive duration, `plants` that do not resolve to a Part with `fmu:`, or plants without a state-machine `subject:` (GH #291) |
| `E889` | a `plantConnections` entry is wrong (needs the `fmi` feature): it names an unknown plant variable or machine variable, reads an input or writes an output or a parameter, names two plants alike, has a unit dimension different from the FMU variable's, or uses an unsupported type (GH #291) |
| `E930` | a part of a composite has more than one behaviour (several `exhibitsStates`, or a state machine and an `fmu:`), or its `exhibitsStates` entry does not resolve to a StateDef (needs a composite with an executable machine; GH #297). An `fmu:` and a `plant:` on one part are two behaviours too (GH #340). |
| `E931` | a composite `connections:` entry joins ports wrongly: the part or port does not exist, or a message does not go from an out/inout port to an in/inout port (GH #297) |
| `E932` | an executable machine sends or accepts through a port its part definition does not have, or in the wrong direction (GH #297); or, through a port typed by a `PortDef`, an event the type does not carry, carries the other way (after `isConjugated`), or a payload field its `ItemDef` does not have (GH #331, §8.8.5) |
| `E933` | a composite `bindingConnections:` entry names a variable the part's machine does not have, or joins variables of different type or unit dimension (GH #297). An in-process plant end must be one of its outputs (read) or inputs (written), of the matching dimension, and one end of every plant binding is a machine variable (GH #340). |
| `E934` | a composite is malformed: a part without a name, two parts with one name, or a connection `delay:` that is not a duration (GH #297). A composite with an in-process plant part (`plant:`) and no `plantStep:` is `E934` too (GH #340). |
| `E935` | a type or unit error that the evaluator would raise whenever evaluation reaches it, found statically in an executable state machine: a guard or `when` that is not boolean, a comparison or sum of unequal dimensions, an assignment of the wrong kind or dimension, `and`/`or`/`not` over a number, `min`/`max` over unequal dimensions, `sqrt` of an odd dimension, a non-integer or dimensional `pow` exponent; names that are not variables (event payload fields) are never errors (GH #272), except a field of an event accepted through a port typed by a `PortDef`, which has its `ItemDef` field's type; a `send` payload value of the wrong kind or dimension for that field is reported too (GH #331, §8.8.5). The same errors in the `equations:` of a `PlantDef`, and a derivative or output whose dimension differs from the one declared, are `E935` too (GH #340). A literal `send` payload value (a number with an optional unit, not an expression or `{{…}}` placeholder) outside the `range:` of the `AttributeDef` typing that `ItemDef` field — converted to the type's `unit:` — is `E935` too, as is such a value in a composite scenario's `<part> receives <Event> via <port> with <field> = <value>` step (REQ-TRS-DATA-004, GH #571). |
| `E936` | an `injection:` on an `FMEAEntry` row or a `FaultTreeEvent` is malformed: not a list, an item that is not a mapping, an unknown key or `kind` (stuck, offset, silent, drop, delay, corrupt), a field missing for its kind, a `value`/`by` that is not an expression, or a `delay` whose `by` is not a non-negative duration; or, when a composite is built for a scenario, a fault that names a variable, port or value that does not fit the part it applies to (GH #306). A `parameter` fault (`parameter`, `value`) changes a parameter of an in-process plant; `stuck`/`offset` may name a plant output and `silent` freezes a plant (GH #340). |
| `E937` | a `fault <id> is injected/cleared` step of a composite TestCase names an id that is not an `FMEAEntry` or `FaultTreeEvent` with a well-formed `injection:` (GH #306), or an `Except under` clause names such an id (GH #342) |
| `E938` | a `PlantDef` is malformed: an entry of `parameters:`/`inputs:`/`outputs:`/`states:` without a name or with an unknown key, a value that does not evaluate, a duplicate name, no output, an equation that is neither `der(state) = expression` nor `output := expression`, a name the plant does not declare, a state without one `der(…)` or an output without one `:=`, an algebraic loop between outputs, a `method:` other than `rk4`/`euler`, a `maxStep:` that is not a positive duration; or a plant key (`outputs:`, `states:`, `equations:`, `method:`, `maxStep:`, `inputs:` as mappings) on an element that is not a `PlantDef` (GH #340) |
| `E939` | a `plant:` declaration is wrong: not on a `PartDef`/`Part`, not a `PlantDef` reference or a `{def | library, unit, parameters}` mapping, a `def:` that does not resolve to a `PlantDef` (or names one with errors), an unknown `library:` plant, a `unit:` on a `def:`, or a parameter override that names no parameter or has the wrong dimension (GH #340) |
| `W861` | An `Argument` of `argumentType: solution` has no `evidence:` — a GSN solution must cite what discharges it (draft-suppressed; GH #217) |

## Budget expression validation (E866–E868, W060)

| Code | Condition |
|---|---|
| `E866` | A budget `CalculationDef`'s `evaluate:` does not resolve to a `ConstraintDef` |
| `E867` | The budget `body:` expression has a syntax error |
| `E868` | A `feature_ref` operand resolves to no numeric attribute in scope |
| `W060` | The budget value violates the `evaluate:` constraint (best-effort; draft-suppressed; `--deny W060`) |

## Trade studies (E869–E877, W061–W064, §15)

| Code | Condition |
|---|---|
| `E869` | `TradeStudy` missing `id`, `name`, `status`, `criteria`, `alternatives`, or `scores` |
| `E870` | `TradeStudy.id` does not match `TRD-*` |
| `E871` | A `criteria:` entry is missing `name`, `weight`, or `direction` |
| `E872` | A `criteria[].weight` is not in `[0.0, 1.0]`, or all weights are zero |
| `E873` | A `criteria[].direction` is not `maximize`/`minimize` |
| `E874` | `alternatives:` is empty |
| `E875` | An `alternatives:` entry is missing `name` |
| `E876` | A `scores:` entry references an unknown alternative or criterion |
| `E877` | A `scores[].score` is not a number |
| `W061` | A `status: complete` study has no `decision:` ADR |
| `W062` | `objective:` is present but unresolved (draft-suppressed) |
| `W063` | The score matrix is incomplete (draft-suppressed) |
| `W064` | An `alternatives[].element` is present but unresolved (draft-suppressed) |

## State machine warnings (W070–W080, W929, §22.1)

| Code | Condition |
|---|---|
| `W070` | Dead state — no transition anywhere in the machine (ancestor or nested declarations included) enters a substate and it is not `isInitial: true` |
| `W071` | Trap state — neither a substate, its ancestors nor its descendants have an outgoing transition and it is not `isFinal: true` |
| `W072` | Non-determinism — two+ transitions from one source with the same `accept` payload, none guarded A transition with its own `appliesWhen:` takes no part without a Configuration; under `--config` it counts like any other (REQ-TRS-SMVAR-002) |
| `W073` | Missing initial — a single-region `StateDef` with substates has no `isInitial: true` substate |
| `W074` | Multiple initial — more than one substate is `isInitial: true` Without a Configuration, initial substates that each carry `appliesWhen:` count as one; under `--config` each one the product has counts (REQ-TRS-SMVAR-002) |
| `W075` | A transition uses the deprecated `from:`/`to:`/`trigger:` keys instead of `source:`/`target:`/`accept:` |
| `W076` | Unresolved endpoint — a transition `source`/`target` names no state and resolves to no element. Under `--config` also a transition whose source or target sub-state the product leaves out (`appliesWhen:` on the sub-state and not on the transition): a transition is never removed on account of another entry (REQ-TRS-SMVAR-001) |
| `W077` | Cross-region transition between two regions of an `isParallel` state |
| `W078` | Parallel arity — an `isParallel: true` state declares fewer than two regions |
| `W079` | Unresolved behavior — a state `entry`/`do`/`exit` action or transition `effect` resolves to no element |
| `W929` | Incomplete transition — a top-level transition has no `source:`, or any transition has no `target:` (§8.8.3); it would otherwise contribute no edge. Draft-suppressed; `--deny W929` |
| `W080` | A manifest `Sequence` diagram's subject `ActionDef` has a `SendAction`/`AcceptAction` not referenced by any `edges:` entry (never raised on a derived Sequence diagram, which generates every message itself) |

## Diagram errors and warnings (E400–E405, W400–W422)

| Code | Condition |
|---|---|
| `E400` | `diagramKind: Mermaid` but body has no ` ```mermaid ` block |
| `E401` | `diagramKind: PlantUML` but body has no ` ```plantuml ` block |
| `E402` | `svgFile:`/companion SVG path does not exist on disk |
| `E403` | `pumlMode:` declares an unrecognised value (only `companion`) |
| `E404` | `pumlMode: companion` set but the element has no `diagramKind:` |
| `E405` | `shapes:`, `edges:` or `layout:` is present but malformed — not a map, an entry missing `ref`/`source`/`target`, an unknown `kind:`, a `parent:` naming no shape, or a `layout:` entry without numeric `x`/`y`; the entry is skipped instead of the diagram rendering empty (REQ-TRS-VIS-002) |
| `W400` | Diagram has no `diagramKind` — rendering mode ambiguous |
| `W401` | `subject:` does not resolve to a known element |
| `W402` | Shape `ref:` does not resolve (and is not a sub-feature of a known element) |
| `W403` | Edge `source`/`target` is not a defined shape id in this diagram |
| `W404` | An operation parameter's `typedBy` or an operation's `returnType` does not resolve to a known element (a warning, since standard-library types may be unregistered) |
| `W405` | SVG body is inconsistent with `svgMode` |
| `W406` | Frontmatter `shapes`/`edges` id has no matching `id="..."` in the inline SVG — checked only when the diagram's SVG is inline (not for `pumlMode: companion`, `svgMode: companion`/`svgFile:`, a manifest diagram (any `shapes:`, list or mapping form) that has no inline SVG block, Mermaid/PlantUML kinds, or a `layout:` diagram with no ` ```svg ` block) |
| `W407` | Inline SVG element `id` has no matching frontmatter `shapes`/`edges` entry (same inline-SVG scope as `W406`) |
| `W408` | Mermaid `%% ref:` annotation does not resolve to a known element |
| `W409` | Mermaid diagram has no `%% ref:` annotations |
| `W410` | Mermaid `%% link:` annotation does not resolve to a known element |
| `W411` | Shape `link:` value does not resolve to a known element |
| `W412` | SVG `href="..."` attribute does not resolve to any model element file |
| `W413` | `pumlMode: companion` body contains no image reference to its companion (REQ-TRS-PUML-030) |
| `W414` | `pumlMode: companion` `.puml` file not yet generated (REQ-TRS-PUML-031) |
| `W415` | `[plantuml] style_file` path in `.syscribe.toml` does not exist (REQ-TRS-PUML-042) |
| `W416` | A `layout:` key names no shape or edge of the diagram (stale pin) (REQ-TRS-VIS-002) |
| `W417` | `include:`/`exclude:` on a manifest diagram (ignored), or an entry that names no member of the subject (REQ-TRS-VIS-003) |
| `W418` | A derived diagram's `subject:` type is not valid for its `diagramKind:` (§8.16.8 valid subject types, incl. `FaultTree`/`AttackTree`/`SafetyCase` and `Traceability`/`ZoneConduit`/`ThreatGraph`, GH #223, and `Deployment`: a `Package` covering a deployment node or a part with a `deploymentKind`, GH #567, and `Component`: a `PartDef`/`Part` or a `Package` with a `PartDef` that has an interface port, GH #367, and `Class`: a `Package` or a `PartDef`/`ItemDef`/`AttributeDef`/`EnumerationDef`/`PortDef`/`InterfaceDef`, GH #366); the diagram is drawn empty (REQ-TRS-VIS-003) |
| `W419` | A `flowKind:` or `side:` names no flow kind (`power`, `signal`, `command`, `data`, `protection`, `mechanical`) or side, or a `[diagram]` entry in `.syscribe.toml` (including a `[diagram.stereotypes.<Def>]` one) is malformed; the value is ignored (REQ-TRS-VIS-028, REQ-TRS-META-040) |
| `W420` | `groupBy:` on a derived diagram names no grouping (the groupings are `domain` and `stereotype`; on a `Component` diagram `domain` and `package`), or is set on a diagram kind other than `IBD` or `Component`, on a manifest diagram or on an element that is not a `Diagram`; the field is ignored (REQ-TRS-VIS-029) |
| `W421` | the mapping form of `include:` is malformed or not on a derived IBD (an unknown key, a `kinds` entry that is no flow kind, a `domains` entry that is no domain, a `features` entry that is no feature), a `style:` names no `[diagram.style.<name>]` or is set on an element that is not a `Diagram`, or a `layout:` hint is malformed (`flow` other than left-to-right/top-to-bottom, `layers` not a list or an entry matching no part); ignored (REQ-TRS-VIS-031) |
| `W422` | A derived `Component` diagram has a socket (a port that requires an interface: conjugated by `isConjugated`, a `~` type or a conjugate `PortDef`, or unconjugated with `direction: in`) that no connection reaches and whose interface no lollipop on the diagram provides; the message names the port and the interface (REQ-TRS-VIS-033, GH #367) |

## Build-system integration (E050, W050, §9.10a)

| Code | Condition |
|---|---|
| `W050` | A selected feature contributes no build variable (no `buildExports:`/`buildVar:`). Catalogued but not currently emitted (the resolver computes it; no command surfaces it, so `--deny W050` has no effect). `E050` is in the parse-time table |

## Allocation and derive errors, structural warnings (E500–E508, W500–W505, W930)

| Code | Condition |
|---|---|
| `E500` | A feature with `type: Allocation` has an `allocatedFrom:` that does not resolve |
| `E501` | A feature with `type: Allocation` has an `allocatedTo:` that does not resolve |
| `E502` | An `allocatedFrom:` entry (any element) does not resolve to a known element |
| `E503` | An `allocatedTo:` entry (any element) does not resolve to a known element |
| `E504` | Cyclic dependency between `derive:` fields (a field reads itself directly or via other derived fields); reported on each participating element naming the cycle; the cyclic fields are not evaluated |
| `E505` | A `derive:` formula does not parse, the `derive:` value is not a mapping, or a formula is not a string |
| `E506` | A `derive:` formula's `elements["QName"]` names no element |
| `E507` | A `View`/`ViewDef` table declaration is malformed (GH #531, REQ-TRS-VIEWTAB-003): `columns:` is missing, empty or not a list; a column is neither a field name nor a map with exactly one of `field:`/`tagPrefix:`, or has an unknown key or `align`; `rows:`, `where:`, `caption:`, `label:` or `nest:` is not a non-empty string; `sort:` is not a field name or a list of them; a `marks:` entry lacks `when:`/`symbol:`; a `where:`/`when:` clause is not `<field> == <value>`, `<field> != <value>` or `<field>`; or `nest:` is combined with `rows:`. `view render` refuses the view |
| `E508` | A `Document` declaration is malformed (GH #532, REQ-TRS-DOCGEN-002): `template:` is missing; `template:`, `rendered:`, `version:`, `audience:` or `config:` is not a non-empty string; `artefacts:` is not a path or a list of paths; or `config:` does not resolve to a `Configuration`. `doc build` refuses the document |
| `W500` | `viewpoint:` on a View does not resolve to a `ViewpointDef` |
| `W501` | `exhibitsStates:` entry does not resolve to any known element |
| `W502` | `expose:` entry on a View does not resolve to any known element, or is a wildcard (`X::*`) over a view, which has no members — a leading `::` names a target from the model root (GH #534) |
| `W504` | A `View`/`ViewDef` table declaration names a field no row can have (GH #531, REQ-TRS-VIEWTAB-003): a column, a `sort:` key, `nest:`, or a field of a `where:`/`marks:` condition that is not a frontmatter field, `custom.<key>`, a computed field (`ref`, `qname`, `summary`, `body`, `verifiedBy`, `satisfiedBy`, `derivedChildren`, `openQuestions`) or, with `rows:`, a key of the list's entries; also a `rows:` list that none of the exposed elements carries |
| `W505` | A non-draft `Document` names a `template:` that does not exist on disk (GH #532, REQ-TRS-DOCGEN-002); paths resolve like a TestCase's `sourceFile` (`repo:`, `model:`, bare = model root) |
| `W930` | A `features:` entry on a non-`Allocation` element declares an allocation (`type: Allocation`, or `allocatedFrom:`/`allocatedTo:`) — only a `type: Allocation` element carries features-form allocations (§12.9), so it contributes no allocation edge; use `allocatedTo:` on the source or a standalone `Allocation` element |
| `W503` | The same allocation edge is declared by more than one form — `allocatedTo:` on the source, an `Allocation` element, a legacy authored `allocatedFrom:` on the target (redundant) |

## Documentation warnings (W600, W601)

| Code | Condition |
|---|---|
| `W600` | `PartDef`/`Part` has an empty documentation body |
| `W601` | `ActionDef`/`Action` has an empty documentation body |

## Review records (E700–E705, W700, W704, §19)

| Code | Condition |
|---|---|
| `E700` | `ReviewRecord` missing `id`, `name`, `status`, `reviewType`, or `reviews` |
| `E701` | `ReviewRecord.id` does not match `RR-*` |
| `E702` | `ReviewRecord.status` not in `open · closed · waived` |
| `E703` | `ReviewRecord.reviewType` not in the allowed enum |
| `E704` | A `reviews:` entry does not resolve |
| `E705` | An `items[].disposition` not in `open · closed · not_applicable` |
| `W700` | A `status: closed` review has an `items[]` with `disposition: open` |
| `W704` | A non-`draft` native Requirement appears in no `ReviewRecord.reviews:` list (opt-in; `--deny W704`) |

## Agent policy (W760–W762, ADR-SYS-AGENTPOLICY-001)

| Code | Condition |
|---|---|
| `W760` | An agent-made commit (a `Syscribe-Actor` trailer without `Syscribe-As: human`, or an author matching `[agents] actors`) changed a path matched by `[agents] protected_paths`. Reported by `validate` from the last `audit_limit` commits; the writers' own checks refuse the same change up front. With `[agents] sidecar_writers` set, a file under `.syscribe/` other than `scripts/` is treated as `sidecar_audit` says: `exempt` (default) never reports it, because git cannot tell a listed command's write from a hand edit; `command` reports it unless the commit's `Syscribe-Command` names a listed writer (`--commit` writes that trailer) |
| `W761` | An agent-made commit set an element to a status listed for its type in `[agents] human_only_status` |
| `W762` | A malformed `[agents]` entry in `.syscribe.toml` — an unknown key, a wrong type (e.g. a `require_by` or `human_only_answers` that is not `true`/`false`), an unknown element type or status, an unknown `require_before_done` rule, a `sidecar_audit` that is not `exempt` or `command`, a `claim_ttl` that is not a duration such as `24h`. The entry is ignored (`sidecar_audit` falls back to `exempt`, `claim_ttl` to `24h`); the rest of the policy still applies |

## Native PlanningItem (E706–E717, E719–E729, E734–E737, W308–W311, W317–W323, W334, W335, §23, ADR-SYS-PLANITEM-001, ADR-SYS-PLANITEM-002, ADR-SYS-PLANITEM-003)

| Code | Condition |
|---|---|
| `E706` | `PlanningItem.id` does not match `PI-*` |
| `E707` | `PlanningItem` missing `id`, `name`, or `status` |
| `E708` | `PlanningItem.status` not in `todo · in_progress · blocked · done` |
| `E709` | `PlanningItem.itemType` (if present) not in `bug · task · feature` |
| `E729` | `PlanningItem.priority` (if present) not in `urgent · high · medium · low` (GitHub's default Priority field, lowercased; GH #622, `ADR-SYS-PLANITEM-002`). The message lists the four values and names the nearest one (`normal` → `medium`, `P0` → `urgent`, `Highest` → `urgent`). An absent `priority:` ranks as `medium`. `next` offers the most pressing item first by the effective priority (the highest own priority of the item and of the open work waiting on it, computed, never written). Fix: `set <PI> priority=<level>`. On a software `PartDef`/`Part` the same key is the integer scheduling priority (`E691`); on any other type it is `W047` |
| `E710` | `parent:` reference does not resolve (under `--config` a target that exists but is gated out of the Configuration is not dangling) |
| `E711` | `parent:` resolves to something that is not a `PlanningItem` |
| `E712` | A `parent:` chain forms a cycle |
| `E713` | A top-level item (no `parent:`) has no `achieves:` entry |
| `E714` | An `achieves:` entry does not resolve (under `--config` a target that exists but is gated out of the Configuration is not dangling) |
| `E715` | An `achieves:` entry does not resolve to a native Requirement, `SafetyGoal`, `CybersecurityGoal`, `ADR`, `Argument`, `TestPlan` or `Baseline` |
| `E716` | An `evidence[].ref` does not resolve (and is not waived by that entry's own `rationale:`) |
| `E717` | An `evidence[].path` does not exist on disk (and is not waived) |
| `E719` | A leaf item (empty computed `children`) at `status: done` has no non-waived, resolving `evidence:` entry — graded harder than the analogous `W300` (a warning), since claiming done with no proof is a correctness defect. An entry with a `rationale:` is a waiver and never counts, even when its target resolves; the message says why there is no proof — no entry, only waived entries (named), or no unwaived entry that resolves (GH #593). Fix: add an entry without `rationale:` (`set <PI> evidence.add ref=…\|path=…\|commit=…`) |
| `E720` | A `blockedBy:` entry does not resolve to any model element (under `--config` a target that exists but is gated out of the Configuration is not dangling). An entry citing a question (`PI-X#Q1`, GH #595) resolves when `PI-X` is a PlanningItem with that question; otherwise the message says why (no such item, not a PlanningItem, no such question) |
| `E721` | A `blockedBy:` chain forms a cycle (directly or through other PlanningItems) |
| `W308` | A non-empty `blockedBy:` while `status` is not `blocked` — likely stale. The converse (`status: blocked` with empty `blockedBy:`) raises nothing — being blocked needs no proof, unlike claiming done. A `blockedBy:` entry citing a question (`PI-X#Q1`, GH #595) is not counted: while `open` it is the intended wait (`next` skips the item until the question is answered or deferred), and once `answered` or `deferred` it is met silently, like a `done` PlanningItem blocker — the entry stays as the record of why the item waited. |
| `E722` | `assignedTo:` names a username not present in the declared `[users]` roster (checked only when non-empty) |
| `E723` | `assignedTo:` is not a valid Unix-style username `^[a-z_][a-z0-9_-]{0,31}$` (checked unconditionally) |
| `W309` | A `[users]` key in `.syscribe.toml` is not a valid username — entry ignored, excluded from the roster |
| `W310` | A `done` `PlanningItem`'s `achieves:` Requirement hasn't met the verification bar `validate` already applies to it directly — an active TestCase for a leaf, an active integration-level (`L3`/`L4`/`L5`) TestCase for a parent (mirrors `W002`/`W305`, scoped to the specific PlanningItem, issue #114) |
| `W311` | Two `PlanningItem`s that are both active (`status: in_progress`, or explicitly claimed via `claimedBy:` and the claim not older than `[agents] claim_ttl`, default 24h) overlap by a shared `achieves:` Requirement or an `evidence[].path` resolving to the same repo-relative path — likely duplicate concurrent work (issue #115) |
| `E724` | A `PlanningItem` `questions:` is not a list of mappings, or an entry lacks `id`/`text` or has an `id` that is not `Q<n>`, or its `answerBy` is not `human · any` (until fixed, an unrecognised `answerBy` counts as `human`) |
| `E725` | Two `questions:` entries on one `PlanningItem` share an `id` |
| `E726` | A question's `status` is absent or outside `open · answered · deferred` |
| `E727` | A question is `answered` but has no non-empty `answer` |
| `W317` | A `PlanningItem` at `status: done` has an `open` question — answer it or `defer` it (`deferred`/`answered` raise nothing) |
| `W318` | A `questions:` field on an element that is not a `PlanningItem` — it is ignored there; move it to the PlanningItem that owns the decision |
| `W323` | A `PlanningItem` question reserved to a person (its own `answerBy: human`, or no `answerBy` under `[agents] human_only_answers = true`) is answered, but an agent wrote the answer: its `answeredBy` matches `[agents] actors`, or the git history shows the commit that last changed the answer was an agent's (a `Syscribe-Actor` trailer without `Syscribe-As: human`, or an author matching `actors`). An answer git cannot attribute (not committed yet, or not in git) raises nothing. Fix: a person confirms or replaces the answer — `syscribe set <PI> question.answer <Qn> text=… --by <person> --as-human --commit` — or, if agents may answer it, the question says `answerBy: any`. Gate with `--deny W323` |
| `W319` | Opt-in, `[planning] require_testcase_evidence = true` in `.syscribe.toml` (GH #456): a `status: active` TestCase that no `PlanningItem`'s `evidence: - ref:` names (by id or qualified name) — work done and tested but never recorded against a plan. Fix: add it to the item that delivered it, `syscribe set <PI-id> evidence.add ref=<TC-id>`; accept an existing gap with `validate --write-baseline` / `--baseline-file`. `coverage --json` lists the same set as `testCasesWithoutPlanningEvidence` |
| `E728` | A non-waived `PlanningItem` `evidence: - commit:` entry is malformed (not hexadecimal, fewer than 7 or more than 40 characters — an unquoted hash YAML reads as a number, such as `1234567` or `7666202e104`, is malformed too — quote it), or, resolved against the git repository containing the model root, is unknown (a typo, a rebased-away or unfetched commit), an ambiguous abbreviation (give more characters) or names an object that is not a commit (GH #455). The message says which. With `repo: <dir>` (GH #588) the hash is resolved in the git repository that directory names (relative to the repository root — `repo_root`, else the model's git work tree), and the message names it; the `repo:` itself is `E728` when it is malformed (empty, absolute, or containing `..`), is not a directory, or is not a git repository of its own (a plain directory or an uninitialised submodule never falls back to the enclosing repository), and when it sits on an entry with no `commit:`. A `repo:` directory that does not exist (not checked out) is `W334`, not `E728`. Resolution is skipped when git cannot be run or the model is in no repository; a malformed hash or `repo:` is still reported. Fix the hash (`git log --oneline` in the right repository shows it), check out or correct the `repo:` directory, or waive the entry with a `rationale:` |
| `W320` | Opt-in, `[planning] check_commit_paths = true` (GH #455): a resolving `evidence: - commit:` entry touches none of the paths its `PlanningItem` names — its `evidence: - path:` entries and, for each `evidence: - ref:`, that element's file, `implementedBy:` and `sourceFile:` (a directory matches any file below it). An item that names no local path is not judged. Fix: name the commit that actually delivered the work, or add the path it changed as evidence |
| `W321` | Opt-in, `[planning] require_commit_evidence = true` (GH #455): a leaf `PlanningItem` at `status: done` has no non-waived `evidence: - commit:` entry that resolves. Fix: `syscribe set <PI-id> evidence.add commit=<sha>` with the commit that delivered it |
| `W334` | A non-waived `PlanningItem` `evidence: - commit:` entry's `repo: <dir>` names a directory that does not exist under the repository root (`repo_root`, else the model's git work tree) — the repository is not checked out, which is normal in a partial checkout such as one made with the `repo` tool (GH #588). The message names the path. The commit cannot be checked, so it counts as evidence for `E719` and `W321` like a commit where git cannot be run; `W320` cannot judge it. Every other problem with the entry stays `E728`: a malformed, unknown or ambiguous hash, a malformed `repo:` (including `..`), one that exists but is not a directory or not a git repository of its own, and `repo:` without `commit:`. Fix: check the repository out (then the commit is verified), correct the `repo:` directory, or waive the entry with a `rationale:`. Gate with `--deny W334` where every repository must be present, such as a full CI checkout |
| `E734` | A `PlanningItem`'s `acceptance:` is not a list of mappings, or an entry has no non-empty `id` or `text`, or its `id` is not `A<n>` (`A1`, `A2`, …) (GH #624, `ADR-SYS-PLANITEM-003`). The message names the entry. An `acceptance:` with no value declares nothing. Fix: `acceptance: [{id: A1, text: "…"}]`, or `set <PI> acceptance.add text=…`, which allocates the id. A guarded write (MCP, web API) that introduces it is refused |
| `E735` | Two `acceptance:` entries of one `PlanningItem` share an `id`. A criterion id is local to its item and never reused for another criterion. A guarded write that introduces it is refused |
| `E736` | A `PlanningItem` `evidence:` entry's `criterion:` is not an `A<n>` string or a non-empty list of them, or names an id the item's `acceptance:` does not define (also on an item with no `acceptance:`). The message lists the ids the item defines. Fix: name a defined criterion (`set <PI> evidence.add … criterion=A1`), add the criterion first (`acceptance.add`), or drop the `criterion:`. An entry with no `criterion:` is allowed and raises nothing. A guarded write that introduces it is refused |
| `E737` | A `PlanningItem` at `status: done` that declares `acceptance:` has a criterion no evidence meets — leaf or composite; criteria are never rolled up from children (GH #624, `ADR-SYS-PLANITEM-003` decision 4). A criterion is met by an `evidence:` entry naming it (`criterion:`) that is not waived and resolves by the test `E719` uses — except that a `ref:` to a PlanningItem counts only once that item is `done` — or by a waived entry (a non-empty `rationale:`), shown as waived. One finding per item names each unmet criterion with its `text`, says when its only entries do not resolve or name a step not yet done, and gives the `set <PI> evidence.add … criterion=<id>` command. `E719` is unchanged: a done leaf whose criteria are all waived still needs one non-waived, resolving entry. Under `--config` an entry whose target is inactive is reported as the `W019` escape, as for `E719`. `done <PI>` reports it as its `acceptance` check, and `[agents] require_before_done = ["evidence"]` refuses `done` on it; it does not refuse a guarded write on its own |
| `W335` | An `acceptance:` field on an element that is not a `PlanningItem` — it is ignored there; move the criteria to the PlanningItem that delivers the work (a product obligation belongs in a `Requirement`) |
| `W322` | A malformed `[planning]` entry in `.syscribe.toml` — the value is not a table, a key is not one of `require_testcase_evidence`, `check_commit_paths`, `require_commit_evidence` (snake_case or camelCase), or a value is not `true`/`false`. The entry is ignored and the gate stays off |

`claimedBy:`/`claimedAt:` are advisory ownership markers (issue #115), written/cleared by the
dedicated `claim <PI-id> --by <agent-id>`/`release <PI-id>` commands — not the generic MCP
write path. Every other PlanningItem field is still queried via `list`/`show`/`ls`/`find`/`refs`
and written via the generic MCP element tools; no dedicated CLI subcommand or MCP tool for
those yet.

## Behavioural model trace (E990–E992, W990–W993, §12.11)

Dormant unless some part declares `models:`, except `E992`, which checks every `role:`. See spec §12.11 and `docs/model-guide/behaviour-models.md`.

| Code | Condition |
|---|---|
| `E990` | a `models:` target does not resolve, or is not an architecture element (a `PartDef`/`Part` with a `domain:`); or a part usage carries `models:` without a part type (GH #330, §12.11) |
| `E991` | a `portMap:` key is not a port of the executable part, an executable port corresponds to no port of the elements it models, or the counterpart has an incompatible direction or a different `PortDef` type or conjugation (GH #330, #331, §12.11) |
| `W990` | a port of an element named by `models:` has no counterpart in any part that models it and is not named in `abstracts:` (GH #330, §12.11) |
| `W991` | an executable composite's connection has no counterpart architecture connection, or an architecture connection between two elements the composite models has no executable counterpart; HW/SW boundary connections and environment parts are skipped, and an architecture element used directly is its own counterpart (GH #330, #332, §12.11) |
| `W992` | a TestCase verifies a requirement whose architecture satisfiers no part of its `subject:` models (or every such part names the requirement in `abstracts:`): its scenarios cannot be evidence for it; a part that is not the product (`role: environment` or `role: external`) is never evidence (GH #330, #332, §12.11) |
| `E992` | a `role:` on a composite's `features:` entry that is not a known role (`environment`, `external`), or that is on a port or on an entry not typed by a `PartDef`/`Part` (GH #332, §12.11) |
| `W993` | a part usage marked `role: environment` carries its own `models:` or `portMap:`; it is ignored, since an environment part is not the product (GH #332, §12.11) |

## Executable evidence (W994–W995, §12.12)

Scenario-level `@verifies` claims, checked against the TestCase's `verifies:`. `requirement-coverage` and `exec-coverage` report the evidence itself.

| Code | Condition |
|---|---|
| `W994` | a scenario's `@verifies` tag or `# verifies:` step comment names a reference that is not a requirement in its TestCase's `verifies:`; the claim is ignored (GH #344, §12.12) |
| `W995` | every scenario of a TestCase is tagged `@verifies` and none claims one of its `verifies:` requirements: no scenario is evidence for it (GH #344, §12.12) |

## Fault-injection campaigns and residual risk (E942–E944, W940–W946, §12.14)

`inject --record` keeps each campaign in `.syscribe/campaigns.json`; a `ResidualRisk` (`RISK-*`) records the decision on a defeated fault set. The campaign checks are dormant until a campaign is recorded; `validate` judges the campaigns recorded without `--config`, `validate --config C` those recorded with it.

| Code | Condition |
|---|---|
| `E942` | a malformed `ResidualRisk`: `id` (RISK-*), `name`, `status` or a non-empty `faultSet` missing; `status` not proposed, accepted, mitigated or rejected; `accepted` without `approvedBy`, `mitigated` without `mitigatedBy`; `reviewDate`/`expires` not a YYYY-MM-DD date; `approvedBy` not a username or not in the `[users]` roster; `campaignHash` not at least 12 hex digits (GH #341, §12.14) |
| `E943` | a `ResidualRisk` `faultSet`, `goal` or `mitigatedBy` entry that resolves to no element (GH #341, §12.14) |
| `E944` | a `ResidualRisk` reference of the wrong kind: a `faultSet` entry that is not an FMEA row or fault-tree event, a `goal` that is not a SafetyGoal, a `mitigatedBy` that is not a Requirement or SafetyMechanism (GH #341, §12.14) |
| `W940` | a fault set defeats an invariant in the latest campaign recorded with `inject --record` and no `ResidualRisk` (proposed, accepted or mitigated) names exactly that set; sets whose faults are all in environment parts are skipped; reported on the composite (GH #341, §12.14) |
| `W941` | a `ResidualRisk` the latest recorded campaign contradicts: proposed or accepted, but the design now survives its fault set; or mitigated, but the set still defeats an invariant (GH #341, §12.14) |
| `W942` | a `ResidualRisk`'s `campaignHash` matches the current hash of no composite whose recorded campaign ran its fault set: the decision was taken on a different design (GH #341, §12.14) |
| `W943` | under `validate --as-of <date>` only (ADR-SYS-RECUR-001): a proposed or accepted `ResidualRisk` whose `expires` date has passed as of that date (GH #341, §12.14). Plain `validate` reads no clock and never raises it |
| `W944` | the latest recorded campaign of a subject ran on a composite hash the composite (as projected for the record's configuration) no longer has, or the composite can no longer be built to check: its verdicts may not hold; run the recorded `inject … --record` command again (GH #341, §12.14) |
| `W945` | the campaign record file `.syscribe/campaigns.json` exists but cannot be read or parsed: no campaign is judged, and `inject --record` refuses to overwrite it (GH #341, §12.14) |
| `W946` | a proposed, accepted or mitigated decision names a fault set the latest record for its configuration did not run (a narrower re-record dropped it): the decision is no longer checked; re-run the recorded command (GH #341, §12.14) |

## System context (W996, §12.13)

Opt-in: only a part that holds a `role: external` usage is checked.

| Code | Condition |
|---|---|
| `W996` | in a context composite (a part holding a `role: external` usage), a port of a product part (inline or a child `Part` file; ports along its `typedBy:`/`supertype:` chain, child `Port` files included) that no connection, flow or binding of the composite reaches (GH #337, §12.13) |

## IEC 62443 Zone/Conduit (E950–E956, E925, E926, W950–W953, §13)

| Code | Condition |
|---|---|
| `E950` | `Zone` missing `id`/`name`/`status`/`targetSL` |
| `E951` | `Zone.id` not a `ZN-*` id |
| `E952` | `Conduit` missing `id`/`name`/`status`/`fromZone`/`toZone` |
| `E953` | `Conduit.id` not a `CD-*` id |
| `E954` | `Conduit.fromZone`/`toZone` unresolved or not a `Zone` |
| `E955` | `Zone.members:` entry unresolved or not a `PartDef`/`Part` |
| `E956` | `PartDef`/`Part.inZone:` unresolved or not a `Zone` |
| `E925` | `targetSL:`/`achievedSL:` on a `Zone`/`Conduit`/`PartDef`/`Part` outside the Security Level range `1`–`4` |
| `E926` | `Zone`/`Conduit` `status:` not in `draft · review · approved · deprecated` |
| `W950` | `Zone.achievedSL < targetSL` (SL gap) |
| `W951` | `Conduit.achievedSL` below a connected zone's `targetSL` (opt-in) |
| `W952` | A part declares `targetSL` but belongs to no zone (opt-in) |
| `W953` | An `approved` `Zone` (`targetSL >= 2`) referenced by no `Conduit` |

## Multi-repository composition (E510–E515, W510–W512, W514, §14)

Active only when `[repos]` is configured in `.syscribe.toml`.

| Code | Condition |
|---|---|
| `E510` | Circular repo import — a repo transitively imports back into this model |
| `E511` | `repos.<alias>.path` is absent on disk and no `ref:` is configured |
| `E512` | A cross-repo `verifies`/`derivedFrom`/`satisfies`/`allocatedTo`/`supertype`/`typedBy`/`subsets`/`references`/`crosses`/`redefines` reference resolves in neither the local model nor any loaded repo (reported instead of `E102`/`E103`/`E110`–`E114`/`E503` when `[repos]` is configured) |
| `E513` | `repoImports[].repo` names an alias not present in `[repos]` |
| `E514` | `repoImports[].qname` does not resolve to any element in the named repo |
| `E515` | Two repos export the same stable ID — the local model and a peer, or two different peer repos (the id namespace is global) |
| `W510` | A repo in `[repos]` has no `ref:` — composition is not pinned (opt-in; `--deny W510`) |
| `W511` | A peer repo's git `HEAD` has drifted from its configured `ref:` (opt-in; `--deny W511`) |
| `W512` | A peer submodule's gitlink disagrees with its configured `ref:` (opt-in; `--deny W512`) |
| `W514` | A cross-repo reference given by trailing `::` segments ends the qualified name of more than one peer element (lists the candidates); it still resolves but is checked against none — write a mount path, the peer qname or a stable id (GH #541) |

## Hierarchical product-line composition (E516–E519, E523–E525, W513, §14, ADR-SYS-HPLE-001, ADR-SYS-HPLE-002)

A `Configuration` may declare `subConfigurations:` naming one or more other `Configuration`s it consolidates — reachable locally or via `[repos]`, at any depth. Dormant unless some `Configuration` declares `subConfigurations:`.

| Code | Condition |
|---|---|
| `E516` | A `subConfigurations:` entry does not resolve to any element, locally or in a loaded peer repo (by peer-native qname, stable id, or `repoImports:` mount path — a mount path naming nothing in its peer) |
| `E517` | A `subConfigurations:` entry resolves to a real element that is not a `Configuration` |
| `E518` | A `subConfigurations:` entry resolves to a `Configuration` that is not itself internally valid (a validation error, such as `E216`–`E220`/`E244`, named in the message; a void feature model; or `feature-check --deep`'s `E225`) — or the chain exceeds the bounded consolidation depth |
| `E519` | A `parameterBindings:` entry resolved transitively through `subConfigurations:` targets a `FeatureDef` the owning peer `Configuration` does not itself select — the cross-tier extension of `E203` |
| `E523` | A transitively-resolved `parameterBindings:` entry double-binds a parameter some nearer tier on the path — local or peer, the owner itself or an intermediate consolidator — already supplies |
| `E524` | (`validate`, consolidating repository) An upper tier's `requires:`/`excludes:`/`crossTreeConstraints:` names a lower-tier `FeatureDef`, or a `parameterBindings:` key names a lower-tier parameter, that the lower tier's governing `exports:` (the nearest enclosing package declaring one) does not list; the message lists what that `exports:` offers. A lower tier with no `exports:` exposes everything (§14.7, `REQ-TRS-HPLE-009`) |
| `E525` | (`validate`, the declaring model) A package's `exports:` is not a list of strings, or an entry is not a `FeatureDef` (qualified name or `FEAT-*` id) or a dotted `<FeatureDef>.<param>` that resolves, or resolves outside the declaring package's subtree (§14.7, `REQ-TRS-HPLE-009`) |
| `W513` | Opt-in, `--deny`-gateable: a selected, required, no-default parameter anywhere in a consolidated `subConfigurations:` subtree remains unbound after every tier's own `parameterBindings:` — never a hard error, since deferral to a still-higher tier is the deliberate mechanism this feature exists for |

`parameterBindings:` itself is reused unchanged, extended to resolve transitively through `subConfigurations:` at any depth using a parameter's ordinary, already-mounted qname — peer-native or a `repoImports:` mount path `<package>::<as>::X` (no new addressing syntax); its existing intrinsic checks (`E204` fixed, `E205` range, `E206` enum, `E222` unresolved, `W027` runtime `bindingTime:`) apply identically whether the target is local or reached transitively. `E203` (feature not selected) and `W017` (required-and-unbound) stay scoped to a `Configuration`'s own local selection — the cross-tier equivalents are `E519` and `W513` respectively. A lower tier carries zero awareness of, or reference to, whoever consolidates it: `drives:` (and the deprecated `bindTo:`) is explicitly not the mechanism here and resolves purely within its own model (`E256`). An upper tier's feature constraints may name a lower-tier `FeatureDef` and are judged against the consolidated selections (`E219`/`E220`, `--deep` `E225`); a lower tier may narrow what an upper tier can name with `exports:` (`E524`/`E525`) (`ADR-SYS-HPLE-002`).

## Documentation linting (W099–W103, `lint-docs`)

The `lint-docs` command scans external `.md`/`.svg` docs, and the other text file types of `[documents]` (`.tex`, `.typ`, `.adoc`, `.html`, `.txt` by default), for references that no longer resolve.

| Code | Condition |
|---|---|
| `W099` | An unresolvable stable-ID token (`REQ-*`/`TC-*`/…) in prose |
| `W100` | A qualified name inside a ` ```mermaid ` block that does not resolve |
| `W101` | An SVG `sysml:ref="…"` that does not resolve — neither itself nor any `::`-ancestor (same rule as `W402`) |
| `W102` | A local image/diagram embed path that does not exist (remote URIs accepted) |
| `W103` | Advisory: a package `_index.md` body enumerates three or more of the package's own direct members by stable id — membership is generated (`show <package>`); describe purpose instead. Does not affect the exit status |
| `W104` | An active, non-abstract `PartDef`/`InterfaceDef`/`ActionDef`/`StateDef` has no active `TestCase` naming it in `verifiesElement:` and satisfies no requirement with an active verifying `TestCase`; suppress with a non-empty `testExempt:` rationale (REQ-TRS-TCELEM-001) |

## §12.8 Implementation trace (W029)

| Code | Condition |
|---|---|
| `W029` | A non-`draft` requirement with an integrity level declares a `wcet:` claim but no active measuring `TestCase` verifies it (timing analog of `W702`; `--deny W029`) |

## Tier 4 — Fault Tree Analysis (E900–E909, E927, W900–W901, W926, W927)

| Code | Condition |
|---|---|
| `E900` | `FaultTree` missing `id`, `name`, `status`, or `topEvent` |
| `E901` | `FaultTree.id` does not match `FT-*` |
| `E902` | `topEvent` does not resolve or resolves to a non-`SafetyGoal` |
| `E903` | `FaultTreeGate` missing `id`, `name`, or `gateType` |
| `E904` | `FaultTreeGate.id` does not match `FTG-*` |
| `E905` | `gateType` not in `AND · OR · XOR · NOT · inhibit` |
| `E906` | `inputs` entry does not resolve to a `FaultTreeGate` or `FaultTreeEvent` |
| `E907` | `FaultTreeEvent` missing `id`, `name`, or `eventKind` |
| `E908` | `FaultTreeEvent.id` does not match `FTE-*` |
| `E909` | `eventKind` not in `basic · undeveloped · house` |
| `E927` | `FaultTreeEvent.ref` (the modelled architecture element) does not resolve to a known element |
| `W900` | `FaultTree` has no gates or events (tree is empty) |
| `W901` | `FaultTreeGate` has no `inputs` |
| `W926` | `FaultTreeEvent.fmeaRef` does not resolve to a known `FMEAEntry` (FTA↔FMEA cross-link) |
| `W927` | `FMEAEntry.ftaRef` does not resolve to a known `FaultTreeEvent` (FMEA↔FTA cross-link) |
| `E980` | A `FaultTree` has a gate cycle (including a gate listing itself in `inputs`); the finding names the gates on the cycle. `fault-tree analyze` and `metrics` refuse to evaluate such a tree |
| `E981` | Gate arity: a `NOT` gate with more than one input, an `XOR` gate with more than two, or an `inhibit` gate without a conditioning input (it needs the input event plus its condition, ≥ 2 inputs) |
| `E982` | `FaultTreeEvent.failureRate` is negative or not finite |
| `E983` | `probability:` on a `FaultTree`, `FaultTreeGate` or `FaultTreeEvent` is outside `0.0`–`1.0` |
| `E984` | `FaultTreeEvent.ccfBeta` (beta-factor common-cause fraction) is outside `0.0`–`1.0` |
| `W980` | A gate or event of a `FaultTree` is not reachable from the tree's top node (the unreferenced node reaching most nodes) — it does not affect cut sets or metrics |
| `W981` | A `FaultTreeGate`/`FaultTreeEvent` lives outside any `FaultTree` directory — it is ignored by analysis and metrics |
| `W982` | An `AND`/`OR` gate has a single input (a pass-through) |
| `W983` | A `ccfGroup:` has a single member in its tree — a common-cause group needs ≥ 2 events |
| `W984` | A `ccfGroup:` declares no `ccfBeta`, or its members disagree on it (the largest value is used) |
| `W987` | `FaultTree.missionTime` is not a positive duration such as `"8760 h"` |

## Tier 4 — FMEA (E911–E914, E922, E923, W902–W904, W928)

| Code | Condition |
|---|---|
| `E911` | `FMEASheet` missing `id`, `name`, or `status` |
| `E912` | `FMEASheet.id` does not match `FMEA-*` |
| `E913` | FMEAEntry `id` does not match `FM-*` |
| `E914` | `fmeaSeverity`, `occurrence`, or `detection` outside 1–10 |
| `E922` | An `entries:` row contains an unrecognised key (silent data loss in a safety analysis — error) |
| `E923` | An `FMEASheet` `entries:` row has no string `id:` (or is not a mapping) — it cannot become an `FMEAEntry` and is dropped from validation and `fmea report`; reported on the sheet, naming the row's 1-based position and its `failureMode:`/`name:` |
| `W902` | `FMEASheet` has no `entries` |
| `W903` | Computed RPN > 100 and no `recommendedAction` set. RPN is `fmeaSeverity × occurrence × detection` when all three are present (an explicit `rpn:` is used only when a factor is missing — see `W928`) |
| `W904` | Entry `ref` does not resolve to a known model element |
| `W928` | An `entries:` row declares `fmeaSeverity` (or `severity`), `occurrence`, `detection` **and** an explicit `rpn:` that differs from their product — the computed `S × O × D` is kept; the message names the row, the explicit and the computed value. Silent when `rpn:` equals the product or any factor is absent |
| `W931` | An `FMEAEntry` row declares no `fmeaSeverity`, `occurrence` and/or `detection` — its RPN cannot be computed and it escapes the RPN/severity rules (draft-suppressed; GH #218) |
| `W932` | An `FMEAEntry` with `fmeaSeverity` ≥ 9 (and `occurrence` ≥ 2 or absent) has no `recommendedAction`, regardless of RPN — severity-priority rule; not raised when `W903` already fires (draft-suppressed; GH #218) |

## Tier 4 — TARA container (E940–E941, W905)

| Code | Condition |
|---|---|
| `E940` | `TARASheet` missing `id`, `name`, or `status` |
| `E941` | `TARASheet.id` does not match `TARA-*` |
| `W905` | `TARASheet` has no rows in any section table |

## Tier 4 — Attack path analysis (E915–E921, W035–W037)

| Code | Condition |
|---|---|
| `E915` | `AttackTree` missing `id`, `name`, `status`, or `threatRef` |
| `E916` | `AttackTree.id` does not match `AT-*` |
| `E917` | `threatRef` does not resolve, or resolves to an element that is not a `ThreatScenario` |
| `E918` | `AttackTreeGate` missing `id`, `name`, or `gateType`, or `id` does not match `ATG-*` |
| `E919` | `AttackTreeGate.gateType` not in `AND · OR` |
| `E920` | `inputs` entry does not resolve to an `AttackTreeGate` or `AttackStep` |
| `E921` | `AttackStep` missing `id`/`name`, `id` not `ATS-*`, or `attackFeasibility` not in `high · medium · low · very_low` |
| `W035` | `AttackTree` computed (weakest-link) feasibility ≠ linked `ThreatScenario.attackFeasibility` (computed vs declared) |
| `W036` | `AttackTree` has no gates or steps (tree is empty) |
| `W037` | `AttackTreeGate` has no `inputs` |

## Asset identification — ISO/SAE 21434 §15.3 (E861–E864, W810)

| Code | Condition |
|---|---|
| `E861` | `Asset` missing `id`, `name`, or `status` |
| `E862` | `Asset.id` does not match the `ASSET-*` pattern |
| `E863` | `Asset.cybersecurityProperties` entry not in `confidentiality · integrity · availability · authenticity` |
| `E864` | `DamageScenario.assets` entry does not resolve to an `Asset` element |
| `W810` | `Asset` not referenced by any `DamageScenario.assets` (asset-identification gap) |

## Security test method — ISO/SAE 21434 §13.3 (W809)

| Code | Condition |
|---|---|
| `W809` | `TestCase.securityTestMethod` not in `fuzz · penetration_test · security_regression · vulnerability_scan · threat_modeling` |

## Product Line Engineering errors (E200–E250)

| Code | Condition |
|---|---|
| `E200` | `Configuration.id` does not match `CONF-*` |
| `E201` | A PLE element missing a required field: a `Configuration` missing `id`/`name`/`status`/`featureModel`, **or** a `FeatureDef` missing its mandatory `FEAT-*` `id`. (A `FeatureDef` carries `name` as its label; a stray `title:` on it is `E025`.) |
| `E202` | (`feature-check`) A driven parameter's value — taken from the parameter whose `drives:` names it, or from the deprecated `bindTo:` — falls outside the driven parameter's narrowing `range:` (§9.7, `ADR-SYS-HPLE-002`) |
| `E203` | `Configuration.parameterBindings` binds a parameter for a feature not selected — and, for a staged Configuration, that no later stage can select (a parameter of an `undecided` feature may be bound early, `REQ-TRS-GENVAR-005`) |
| `E204` | `Configuration.parameterBindings` binds a parameter declared `isFixed: true` |
| `E205` | Bound parameter value violates `range:` constraint |
| `E206` | Bound parameter value not in `enumValues:` |
| `E207` | Circular `derivedFrom:` dependency between parameters of the same `FeatureDef` |
| `E209` | `appliesWhen:` is malformed, or an operand does not resolve to a `FeatureDef` (operands of `and`/`or`/`not` expressions are each checked); the message names the accepted form and the closest feature. Also checked on the `appliesWhen:` of an inline `features:` entry (nested ones included) or `connections:`/`flowConnections:`/`bindingConnections:`/`successionConnections:` entry, the message naming the entry by its path (`outer.inner`, `connections[0]`) (§9.10, GH #601) Also on a `subStates:` or `transitions:` entry of a state machine, naming the sub-state by its path or the transition by its endpoints and position (REQ-TRS-SMVAR-002) |
| `E210` | **Retired** — never emitted. Was the §9.9 two-level completeness check (a selected system feature satisfied by no component `Configuration`); two-level feature models are retired (`ADR-SYS-HPLE-002`). The number is not reused. |
| `E211` | **Retired** — never emitted. Was the §9.9 rule "at most one component `Configuration` per package satisfies a system feature" (`ADR-SYS-HPLE-002`). The number is not reused. |
| `E212` | `FeatureDef.requires:` or `excludes:` does not resolve to a `FeatureDef` (a `featureTree:` entry may use its sheet's dotted tree path); the message names the accepted forms and the closest feature. A `FeatureDef` of a lower tier the model consolidates through `subConfigurations:` (peer-native qualified name, `FEAT-*` id or `repoImports:` mount path) resolves (§14.7, `REQ-TRS-HPLE-006`) |
| `E214` | **Retired** — never emitted. Was an unresolved `contributesTo:` target (§9.9); `contributesTo:` is now `W047` (`ADR-SYS-HPLE-002`). The number is not reused. |
| `E215` | A `Configuration`'s `derivedFrom:` base (§9.8 inheritance) is not `approved` or `released` |
| `E213` | Cross-feature `parameterConstraints` references unresolved parameter path (`<FeatureDef>.<param>`) |
| `E216` | (`validate`, `feature-check`) A `Configuration` sets a mandatory feature (`mandatory: true`, or legacy `groupKind: mandatory`) to `false` — in its own or an inherited `features:` entry — while its effective selection selects the parent, or sets a mandatory top-level feature to `false`. A mandatory feature the Configuration and its ancestors do not name is not an error: the effective selection selects it with its parent (and leaves it open with an open parent), §9.8 *Effective selection*. Not raised for a Configuration with `W016`; an inherited violation names the ancestor (`inherited from …`); not a guarded-write gate (§9.8, `ADR-SYS-CFGVAL-001`, `ADR-SYS-CFGVAL-002`) |
| `E217` | (`validate`, `feature-check`) A selected `groupKind: alternative` feature has a number of selected children outside its cardinality (default exactly one; `cardinality:` is a multiplicity, an exact `"2"` meaning `2..2`); open children count toward the lower bound (as `E216`) |
| `E218` | (`validate`, `feature-check`) A selected `groupKind: or` feature has a number of selected children outside its cardinality (default `1..*`; `cardinality:` as for `E217`) (as `E216`) |
| `E219` | (`validate`, `feature-check`) In a `Configuration`, a selected feature's `requires:` target is not selected; a feature still open (any feature a `draft` Configuration does not name, or one a staged Configuration leaves to a later stage) is unknown, and only a definite violation is reported (as `E216`). A target in a consolidated lower tier is met when at least one `Configuration` of the `subConfigurations:` subtree selects it; the message names the lower-tier `Configuration`s judged and their repository (§14.7, `REQ-TRS-HPLE-006`) |
| `E220` | (`validate`, `feature-check`) In a `Configuration`, a selected feature's `excludes:` target is also selected (as `E216`). A target in a consolidated lower tier is violated when any `Configuration` of the `subConfigurations:` subtree selects it; the message names those `Configuration`s and their repository (§14.7, `REQ-TRS-HPLE-006`) |
| `E244` | (`validate`, `feature-check`) In a `Configuration`, a feature is selected but its parent feature is explicitly deselected (`false`); a parent the Configuration does not name is implied by the selected child and counts as selected for every validity check (as `E216`) |
| `E221` | Cross-feature `parameterConstraints` expression evaluates to `false` for a `Configuration` whose `appliesWhen:` holds (comparison/arithmetic over dotted refs; `validate` and `feature-check`, so `bind` refuses it; default severity) |
| `E222` | `parameterBindings` key does not resolve to a declared `FeatureDef` parameter (bad path / unknown feature / undeclared parameter); the message names the accepted form and the path or parameter it most likely meant |
| `E229` | A dependent's `bindingTime:` window closes **before** the window of a value it depends on opens — a parameter against the sibling in its `derivedFrom:` expression or its driver (the parameter whose `drives:` names it, or a deprecated `bindTo:` target), a feature against a feature it `requires:` (§9.7). Checked only when both ends declare a window. Emitted by `validate` and `feature-check` (once per command). |
| `E230` | A `FeatureDef`'s or parameter's `bindingTime:`/`latestBindingTime:`, or a design element's `realisedAt:`, is not a stage of the effective binding-time vocabulary — `compile`/`load`/`runtime` plus any declared in `[bindingTimes]` (§9.7) |
| `E223` | (`feature-check --deep`) feature model is **void** — no valid configuration exists |
| `E224` | (`feature-check --deep`) a **dead feature** — selectable in no valid configuration. A `retired` feature is deselected by decision and never reported; a feature dead only because of a retirement is `W241` |
| `E225` | (`feature-check --deep`) a `Configuration` is not a valid model of the feature model's structural constraints (mandatory/group/cardinality/parent), found by the solver — reported only where none of `E216`/`E217`/`E218`/`E244` is (it is still listed as invalid); a staged `Configuration` with open features is judged by `E758` instead, a `draft` one only when no value of the features it does not name fits. With `subConfigurations:`, the selections of each `Configuration`'s consolidated lower tiers are fixed facts, so a cross-tier `requires:`/`excludes:` it breaks is also `E225`; the lower feature trees are not explored (`E223`/`E224`/`W018` cover the model's own features) (`REQ-TRS-HPLE-006`) |
| `E226` | (`validate --config`) an active element's structural reference escapes the configuration (target inactive in this variant) |
| `E227` | (`feature-check --deep`) a structural reference is provably violable: a valid configuration activates the source without the target |
| `E228` | (`validate`) invalid `appliesWhen:` placement (§9.10): nested under a package that already declares one; or on a `FeatureDef`/`Configuration`, a package whose subtree contains one, or the model-root package |
| `E231` | (§9.6a single-file feature model) a `featureTree:` entry is not a mapping, has no `name:`, or its dotted `name:` path is malformed — the entry is skipped |
| `E232` | (§9.6a) a `featureTree:` entry's resolved qualified name collides with an existing element (or another entry) of the same qname |
| `E233` | (§9.6a) a `crossTreeConstraints:` entry is not a mapping, has no `feature:`, has an empty path segment in `feature:`/`requires:`/`excludes:`, or its `feature:` does not resolve to a `FeatureDef` synthesized from the same sheet's `featureTree:` |
| `E240` | A `{{Feature.param}}` placeholder is used but the model has no `FeatureDef` or no `Configuration` |
| `E241` | A placeholder names no `FeatureDef`, the feature declares no such parameter, or a feature-shaped `{{…}}` does not parse as `{{<feature>.<param>}}`; the message names the accepted form and the closest match |
| `E242` | A placeholder's element is active in a `Configuration` that does not select the parameter's feature (gate it with `appliesWhen`); for a value bound to a parameter, the entry's own condition and its enclosing entries' count too (§9.10, GH #601); a staged `Configuration` that leaves the feature undecided is named as such, with its stage and the window in which a later stage can still deselect it (GH #612) |
| `E243` | A placeholder has no binding, fixed value or default in a configuration where the element is active, and the element is approved/implemented/verified — not where the parameter is still open at a staged `Configuration`'s stage (its window reaches a later stage or contains `runtime`; GH #612, as `W017`); a required parameter whose window closed without a value still is |
| `E247` | A placeholder in a typed field (`failureRate`, `diagnosticCoverage`, `latentDiagnosticCoverage`, `silLevel`, `asilLevel`, `calLevel`) resolves, in a configuration where the element is active, to a value the field does not accept; or a value bound to a parameter (`features:` entry `value:`/`default:`, `Attribute` `value:`, `AttributeDef` `default:`) is, in a configuration where it is active, outside the parameter's `range:`/`enumValues:` (§9.10, GH #601) |
| `E248` | A `derivedFrom: <expression>` parameter whose expression does not parse, or fails (a circular reference across features, a dimension or domain error, a derived `buildVar` that cannot be computed) for a `Configuration` that selects its feature and gives every input a value (§9.7; `validate`, `feature-check`, `build-config`) |
| `E249` | A derived parameter value outside its `range:`, or not a whole number for an `Integer` parameter, in a `Configuration` that selects its feature (§9.7; `validate`, `feature-check`) |
| `E252` | (`validate`, also under `--config`) a stored `Configuration` makes two same-name entries of one `features:` list (an alternative group) active, and at least one of them carries `appliesWhen:`; the message names the Configuration, the attribute path and both conditions. An entry a staged Configuration leaves undecided is not a clash (§9.10, GH #601) |
| `E254` | The `unit:` of a value bound to a feature parameter (`"{{Features::F.p}}"` in a `features:` entry, `Attribute` or `AttributeDef`) differs from the parameter's `unit:` (`SI::` ignored); omit `unit:` to take the parameter's. When the parameter declares no unit the entry's `unit:` is accepted (§9.10, GH #601) |
| `E256` | (`validate`) A parameter entry's `drives:` is not a string or a list of strings, an entry is not a dotted `<FeatureDef>.<param>` reference (the `FeatureDef` by qualified name or `FEAT-*` id), or it names no declared parameter of a `FeatureDef` of the same model — a `drives:` stays within one model; a lower tier's parameter is set with `parameterBindings:` (the message says so) (§9.7, `ADR-SYS-HPLE-002`, `REQ-TRS-HPLE-008`) |
| `E257` | (`validate`) A `drives:` edge conflicts: a driven parameter with more than one distinct driver (`drives:` and `bindTo:` counted together; a `bindTo:` and a `drives:` stating the same edge count once), a driven parameter that is fixed (`isFixed: true`, `value:`) or derived (`derivedFrom:`), a parameter that drives itself, or a cycle of `drives:` edges (the message names every parameter on it) (§9.7, `REQ-TRS-HPLE-008`) |
| `E250` | A `parameterConstraints` expression has no truth value although every parameter it reads has one (an unsupported construct, a type or domain error) — a gate that cannot pass or fail is an error, never silent (`validate`, `feature-check`) |
| `E234` | (§9.8) a `Configuration`'s `derivedFrom:` base does not resolve to any element of the model — the base must be local (consolidate a peer product line with `subConfigurations:`); the configuration inherits nothing |
| `E235` | (§9.8) a `Configuration`'s `derivedFrom:` base resolves to an element that is not a `Configuration`; the configuration inherits nothing |
| `E236` | (§9.8) a `Configuration` is on a `derivedFrom:` inheritance cycle — reported on every member; none of them inherits (`E017` is not raised for Configuration cycles) |
| `E237` | (§9.8) a `Configuration`'s `derivedFrom:` names more than one base — a Configuration inherits from at most one; it inherits nothing |
| `E245` | (§9.8) a `Configuration`'s `overrides:` is not a list of strings, or, in a model with a feature model, an entry names no `FeatureDef` or declared parameter (a key reached only through `subConfigurations:` is not part of the `derivedFrom:` chain and cannot be overridden) (GH #626) |
| `E238` | (`validate`) a `Configuration` names an abstract feature (`isAbstract: true`) in `features:`, selected or not: an abstract feature is not a choice, it follows from the concrete features |
| `E239` | (`validate`) a `Configuration`'s `features:` key does not resolve to a `FeatureDef`, so it selects nothing; the message names the accepted forms and the closest feature |
| `E246` | (`validate`) a `Configuration` whose status is not `retired` (drafts included) selects a `retired` feature in its effective selection — named, or implied by a selected descendant or as a mandatory member, which the message names; a retired feature is in no product (ADR-SYS-FEATLIFE-001) |
| `E258` | (`validate`) a `FeatureDef`'s `replacedBy:` is malformed (not a reference or a list of them), names no `FeatureDef`, the feature itself or a `retired` feature, or is set on a `proposed`/`active` feature — only a `deprecated` or `retired` feature names a replacement (ADR-SYS-FEATLIFE-001) |

## Product Line Engineering warnings (W011–W027, W048)

| Code | Condition |
|---|---|
| `W011` | `FeatureDef` with `groupKind: optional` selected in zero `Configuration` files (not raised for a `retired` feature) |
| `W012` | `FeatureDef` with `groupKind: optional` and no `mandatory: true` selected in every `Configuration` |
| `W013` | **Retired** — never emitted. Was the §9.9 hint "component feature with no `contributesTo:`" (`ADR-SYS-HPLE-002`). The number is not reused. |
| `W014` | `parameterConstraint` has `appliesWhen:` referencing a feature not in any `Configuration` |
| `W015` | A requirement is active in a `Configuration` (its `appliesWhen` holds) but no non-draft `TestCase` that runs in that `Configuration` verifies it. Only emitted when the variability dimension is active; honours draft suppression; gate with `--deny W015`. Reported **once per requirement**, listing every configuration where it is uncovered. For a parent requirement the message adds whether the live leaves below it are all verified in those configurations (covered through its children only — it still needs a direct test), not all verified, or none is active there.  |
| `W016` | A `Configuration` parsed **zero** feature selections while a feature model exists — e.g. it used an unrecognized `selections:` key instead of the `features:` map. Surfaces the otherwise-silent all-N/A footgun. Not emitted when no `FeatureDef` is present. |
| `W017` | A selected feature declares a required parameter (`isRequired: true`, not fixed, no `default:`) that the `Configuration` does not bind. (`W010` is test-result ingestion — see the core warnings.) |
| `W018` | (`feature-check --deep`) a **false-optional** feature — declared `optional` but forced selected whenever its parent is |
| `W019` | (`validate --config`) an active element's traceability reference escapes the configuration (target inactive in this variant); `satisfies:` of an inactive Requirement is exempt |
| `W020` | (`feature-check --deep`) a traceability reference is provably violable across some valid configuration |
| `W021` | (`feature-check --deep`) a dead element — its `appliesWhen` is unsatisfiable under the feature model (dead only because of a retired feature: `W241`) |
| `W253` | (`feature-check --deep`) an alternative group (same-name `features:` entries, one at least gated) has, in some valid product found by the SAT engine, two active entries, or none while its element is active; the message gives a witness selection (§9.10, GH #601) |
| `W022` | (`feature-check --deep`) a requirement active in some configuration but covered in none |
| `W238` | **Retired** (0.50.0) — no longer emitted: an abstract feature's value in a configuration is derived from the concrete selection, so an `appliesWhen:` that names one is meaningful |
| `W239` | (`feature-check`) an abstract feature with no children: it groups nothing |
| `W236` | (`validate`) a `review`, `approved` or `released` `Configuration` selects a `deprecated` feature in its effective selection (named or implied, which the message says); the message names the replacement (`replacedBy:`, followed to the end of the chain). Gate with `--deny W236` (ADR-SYS-FEATLIFE-001) |
| `W237` | (`validate`) an `approved` or `released` `Configuration` selects a `proposed` feature in its effective selection: no released product should rely on a feature still under review (ADR-SYS-FEATLIFE-001) |
| `W241` | (`validate`, `feature-check --deep`) what a retirement makes dead: a feature that is not retired below a `retired` feature or whose `requires:` names one, and a non-draft element whose own `appliesWhen:` is false once every retired feature is deselected (`validate`, three-valued); `feature-check --deep` reports every feature or element that is in no product with the retirements but is without them, in place of `E224`/`W021`. The message names the retired feature (ADR-SYS-FEATLIFE-001) |
| `W234` | (§9.8) a `Configuration` overrides an inherited decision it does not declare: an own `features:` entry, or a `parameterBindings:` entry (numbers compared by value), gives a key a different value than the nearest `derivedFrom:` ancestor that authors it, and the Configuration's own `overrides:` does not list the key; the message names the ancestor, its value and the entry to add. Restating the value, or setting a key no ancestor authors (one the base only implied or left undecided), is not an override. Raised for every status; gate with `--deny W234`. An override of a staged ancestor's decision is `E754` instead (GH #626) |
| `W235` | (§9.8) an `overrides:` entry overrides nothing: the Configuration does not set the key, sets it to the value the nearest ancestor authoring it gave, no `derivedFrom:` ancestor authors it, or the Configuration has no `derivedFrom:` (GH #626) |
| `W240` | (`feature-check`) the model has more features than the deep-analysis limit (5000), so abstract features' derived values are not computed and an `appliesWhen:` on one reads false |
| `W024` | (`feature-check`) an orphan `FeatureDef` — referenced by no `appliesWhen:` and selected by no `Configuration` (gates nothing, ships in nothing); not raised for a `retired` feature; gate with `--deny W024` |
| `W025` | (`validate`, `feature-check`) a `parameterConstraints` violation (as `E221`) where the constraint declares `severity: warning`; gate with `--deny W025` |
| `W026` | (`validate`) a `Package` declares `appliesWhen:` but gates no projectable element (empty subtree); gate with `--deny W026` |
| `W245` | As `E243`, for a draft or review element |
| `W246` | A placeholder's parameter is bound by the running system (its window contains `runtime`) and a `Configuration` that activates the placeholder gives it no initial value where only `runtime` is left: unstaged, its window starts at `runtime`; staged, no stage before `runtime` follows its own. Silent where a `runtime`-stage Configuration binds it, and for a Configuration a staged one derives from (GH #612). Names the Configurations |
| `W252` | (`validate`) two or more entries of one `features:` list share a `name:` and none carries `appliesWhen:` — a plain duplicate, read by its first entry; rename one, or make them alternatives with exclusive conditions. A feature of the same name inherited through `supertype:`/`typedBy:` is a redefinition, not a duplicate (§9.10, GH #601) |
| `W248` | A feature parameter used in a state-machine expression has no `value:` or `default:`, so `validate` checks those expressions in the base model with a stand-in of the parameter's type; one finding per parameter, on its FeatureDef, naming the machines, and the TestCases whose executable scenario steps use it (GH #609) (not for a `runtime`, derived or driven parameter, nor in the `--config` lens, where `W017` covers it). `validate --config` checks them at the bound value |
| `W255` | (`validate`, opt-in `[variability] interaction_coverage = <t>`, t = 1–3) the complete Configurations that are neither `draft` nor `retired` leave valid t-tuples of feature decisions uncovered; one finding per model, on `.syscribe.toml`, with the covered/valid counts and the first 5 uncovered tuples. `syscribe sample --t <t>` proposes valid Configurations that cover them; written proposals are `draft` and count once approved. Gate with `--deny W255` (§9.11.1, `ADR-SYS-SAMPLE-001`, REQ-TRS-SAMPLE-007) |
| `W256` | (`validate`) A parameter entry uses the deprecated `bindTo:`. It still takes effect; the message gives the `drives:` entry to write on the driver (`drives: [<feature>.<param>]` on the named parameter) — every variability link points from the user to the used (§9.7, `ADR-SYS-HPLE-002`). Gate with `--deny W256` |
| `W027` | (`validate`) a `Configuration` binds a parameter whose `bindingTime: runtime` (resolved by the running system, not at configuration time); gate with `--deny W027` |
| `W048` | (§9.6a) `featureTree:`/`crossTreeConstraints:` is declared on an element whose `type:` is not `FeatureModel`, or `parameterConstraints:` on anything other than `Package`/`LibraryPackage`/`Namespace`/`FeatureModel`, or `exports:` on anything other than a `Package`/`LibraryPackage` (§14.7) — the field is inert and ignored |
| `W023` | (§12.8) a non-`draft` `Part`/`PartDef`/`Interface`/`InterfaceDef` has an `implementedBy:` path that does not exist on disk. Opt-in (only when `implementedBy:` is present); draft-suppressed; remote (`scheme://`) targets and package-registry references (`crates.io:tokio@1.38.0`, `npm:…`, `pypi:…`, `maven:…`, `nuget:…`, `github:org/repo@v1`) accepted as external and not checked. Path resolution matches `sourceFile`. For a `path#symbol` entry only the path part is checked. Gate with `--deny W023`. |
| `W089` | (§12.8, GH #564) an `implementedBy:` entry `path#symbol` on a non-`draft` `Part`/`PartDef`/`Interface`/`InterfaceDef` whose local file exists but does not define the symbol: no capture group 1 of the `[matchers]` function patterns for the file's extension (the patterns `W009` uses) equals the symbol's last segment (split on `::`, `.`, `#`, `/`). Silent when no matcher covers the extension (there is no generic text match), for remote URIs and package-registry references, and when the file is missing (`W023`). Gate with `--deny W089`. |

## Coverage policy (E898)

| Code | Condition |
|---|---|
| `E898` | The `[coverage]` table is invalid, or an integrity-rated parent requirement is judged by a rule looser than `both` (`W305` names the rule applied) |

## Timing quantities and budgets (E895, W893)

| Code | Condition |
|---|---|
| `E895` | A `quantities` entry is not a mapping, has an unknown `kind` or `unit`, a non-positive / non-numeric `value`, or the same `kind` twice |
| `W893` | A timing budget is exceeded: the chain derived from a requirement/goal sums over its value, or a derived requirement's latency + reaction exceeds the goal's FTTI (draft-suppressed) |

## Test environments (E893–E894, W891–W892)

| Code | Condition |
|---|---|
| `E893` | `TestEnvironment` missing `id`, `name` or `status`, `id` not `TE-*`, a `status`/`environmentKind`/`calibrationStatus` outside its enum, or a `calibrationDue` that is not `YYYY-MM-DD` |
| `E894` | A `runsOn` entry does not resolve to a `TestEnvironment` |
| `W891` | A test or plan `requiresCapabilities` that none of its `runsOn` environments offers |
| `W892` | A non-draft test or plan runs on a `retired` environment or one with `calibrationStatus: expired` |

## TestPlan (E600–E608, W610–W617)

| Code | Severity | Condition |
|---|---|---|
| `E600` | error | `TestPlan` missing `id`/`name`/`status`, or `id` does not match `^TP(-[A-Z0-9]{2,12})+-[0-9]{3,8}$` |
| `E601` | error | a `testCases:` entry does not resolve to a `TestCase` |
| `E602` | error | a `selection.testLevels` value is not one of `L1`–`L5` |
| `E603` | error | a `demonstrates:` target does not resolve to a `Requirement`/`SafetyGoal`/`CybersecurityGoal`/`Argument` |
| `E604` | error | `status` is not one of `draft · review · approved · active · retired` |
| `E605` | error | a `selection.domains` value is not one of `system`/`hardware`/`software` |
| `E606` | error | a `configurations:` entry does not resolve to a `Configuration` |
| `E607` | error | a required-coverage declaration is malformed: `conditions:` is not a map of axis → non-empty list of uniquely named points, `minUnits:` is below 1 or not an integer, `mode:` is not `each`/`product`, `points:` is not a list of maps, `points:` is given with `mode:`, or `mode:`/`points:` has no axis to apply to (ADR-SYS-COVERAGE-001, REQ-TRS-PLANCOV-001) |
| `E608` | error | a `points:` entry names an axis or a point that `conditions:` does not declare (REQ-TRS-PLANCOV-001) |
| `W610` | warning | `scope` is not in the recommended vocabulary (`unit·smoke·integration·hil·certification·security·regression`) |
| `W611` | warning | a member `TestCase` is active in **none** of the plan's bound configurations (escaping member) |
| `W612` | warning | the effective TestCase set is empty (no resolvable `testCases:` and no `selection:` match) |
| `W613` | warning | a `TestCase` named explicitly in `testCases:` has status `draft`/`retired` |
| `W614` | warning | an `approved`/`active` plan `demonstrates:` a `Requirement` that no member verifies (honours goal-closure — a member verifying a leaf of a demonstrated parent counts) |
| `W615` | warning | results-gated: an `approved` plan has members whose ingested verdict is Fail, flaky or Missing — one finding per plan listing them (only when a results sidecar is loaded). For a plan with `runsOn:` and recorded results (`ingest-results --format records`), a member without `testFunctions:` is judged on each listed environment: a failure there, or no passing result there, is listed as `<test> @ <environment>` (REQ-TRS-RESENV-001). A plan with `configurations:` is judged on those Configurations' results only, and an entry found in one's own results ends `in <config>` (REQ-TRS-PLANCFG-001) |
| `W617` | warning | an `approved` plan declares required coverage (`conditions:`/`points:`, `minUnits:`, `runsOn:`; ADR-SYS-COVERAGE-001) and a cell of the grid — member × rig × condition point — has no pass in the ingested results (missing, failed, or on fewer than `minUnits` distinct units); one finding per plan lists the cells as `<test> @ <rig> [axis=point] (missing|FAILED|n of m units)` (results-gated, REQ-TRS-PLANCOV-002); a plan with `configurations:` is judged on those Configurations' results only, and a cell then reads `… in <config> (…)` (REQ-TRS-PLANCFG-001) |
| `W616` | warning | two plans share an identical `(configurations, scope)` pair and their effective member sets are redundant: one contains the other, or Jaccard overlap ≥ 0.5 (likely redundant) |

A duplicate `TestPlan` `id` is the generic `E101` (duplicate stable id).

## Evidence transfer (W618–W620, ADR-SYS-EVXFER-001, ADR-SYS-EVXFER-002)

Dormant unless `[results] transfer` is set; see `docs/model-guide/evidence-transfer.md`.

| Code | Severity | Condition |
|---|---|---|
| `W618` | warning | two Configurations hold direct records for the same key (test, scenario, environment) of a TestCase whose stored slices are identical (`ADR-SYS-EVXFER-001`, `[results] transfer` on), and one records `pass` while the other records `fail`: the model misses a difference between the products, or the test is not deterministic. Also a global (config-less) record and a Configuration's direct record of the same key that disagree when the TestCase's slice is the same in every complete Configuration (`ADR-SYS-EVXFER-002` rule 9; named `global`). One finding per key, on the TestCase, naming both. Not raised with transfer `off`, for a `transferable: false` TestCase (between Configurations), or for a staged Configuration (REQ-TRS-EVXFER-006, REQ-TRS-EVXFER-009) |
| `W619` | warning | a malformed `[results] transfer` / `transfer_max_asil` / `transfer_max_sil` / `transfer_max_dal` entry in `.syscribe.toml` (the default applies), or a `transferable:` on a TestCase that is not `true`/`false` (read as false) (REQ-TRS-EVXFER-006) |
| `W620` | warning | with `[results] transfer` on, a non-draft TestCase's global (config-less, `ingest-results` without `--config`) `pass` or `waived` verdict is withheld from at least one Configuration because its verification slice is not the same in every complete Configuration that contains it (`ADR-SYS-EVXFER-002`): a result that names no product counts only on an invariant slice. One finding per TestCase, naming the Configurations and the first differing slice member. Failure-class verdicts always count and raise nothing. Fix: ingest per Configuration (`ingest-results --config`, or `results attach --config <CONF>` for stored evidence), or make the slice the same. Not raised with transfer `off` (REQ-TRS-EVXFER-009) |

## User-defined element types (E770, E771, W770–W772, ADR-SYS-USERTYPE-001)

Dormant unless `.syscribe.toml` declares `[types]`. `syscribe -m <root> types` lists the declared vocabulary.

| Code | Condition |
|---|---|
| `W770` | A `[types.<Name>]` declaration in `.syscribe.toml` is malformed — a name that is not UpperCamel, reuses a built-in element type, a declared link type or another declared name (case-insensitively, `renamedFrom` included); an `idPrefix` that is malformed or already a built-in, declared or `[ids.prefixes]` prefix; bad `statuses`, `links` (an undeclared link type), `traceLinks` (only `satisfies`, `refines`, `allocatedTo`, `dependsOn`), `sysmlKind`, `home`, `renamedFrom` or `renamed`; or a field with an unknown `type`, a `values` list on a non-enum, a bad `unit`/`range`/`pattern`/`default` — the declaration is ignored as a whole, so its elements raise `E005`. An unknown key (in the declaration or a field) is also `W770` (key ignored, declaration kept) |
| `E770` | A `custom_fields:` value on an element of a declared type is not of its declared field type: not a string/integer/number/boolean, not a `YYYY-MM-DD` date or RFC 3339 date-time, not one of an enum's `values`, not a username (and with a `[users]` roster, not on it), a number whose unit is not convertible to the declared unit, out of `range`, not matching `pattern`, or a list on a non-list field |
| `E771` | An element of a declared type holds a `links:` key its declaration's `links` does not admit, or a built-in relationship field (`satisfies`, `refines`, `allocatedTo`, `dependsOn`, `verifies`, `derivedFrom`, …) its `traceLinks` does not admit |
| `W771` | An element of a declared type carries a `custom_fields:` key its declaration does not declare (unless `openFields = true`; `mg_*` keys are exempt), or a top-level field that is neither a common field (`id`, `name`, `status`, `tags`, `extRef`, `metadata`, `links`, `custom_fields`, …) nor admitted — instead of `W047` |
| `W772` | An element uses a former name: a type in the declaration's `renamedFrom`, a field or status in its `renamed` table. Accepted under the new name; `types migrate` rewrites it |

The built-in codes apply to declared types as to built-in ones: `E005` lists the declared types; `E004` an absent `id`/`name` on an id-identified type or a `required` field with no `default`; `E006` an id not matching `^<idPrefix>(-[A-Z0-9]{2,12})*-[0-9]{3,8}$` (or an `[ids.prefixes]` extra); `E101` a duplicate id; `E007` a status outside the declared `statuses` (any status on a type with `statuses = []`); `W046` accepts a declared id-identified type as an `[ids.prefixes]` key; `E318` and `[linkTypes]` `sourceTypes`/`targetTypes` accept declared type names.

## Recurring checks and expiry dates (E780–E782, W780–W783, I780, I781, ADR-SYS-RECUR-001)

`recurs:` on a TestCase, PlanningItem, ReviewRecord or an element of a `[types]` type declared `recurs = true`;
`completions:` on a recurring PlanningItem or user-type element; `expires = true` on a declared `date` field. The
shape codes are raised by every `validate`; the agenda codes only by `validate --as-of <date>` (plain `validate`
reads no clock), are not raised on a `draft` element, and are `--deny`-gateable. `syscribe -m <root> due` lists the
agenda (`syscribe help due`).

| Code | Condition |
|---|---|
| `E780` | `recurs:` is malformed: not a single-unit ISO 8601 period (`P6M`, `P2W`; no `PT`, no combined units, no zero) nor a recognised word (`daily`, `weekly`, `monthly`, `quarterly`, `yearly`, `annually`, `every <n> days\|weeks\|months\|years`); a map without `every:` or with an unknown key; an `on:` that does not fit the unit (`MM-DD` for years, `DD` for months, a weekday for weeks, none for days); a `since:`/`until:` that is not a `YYYY-MM-DD` date, or `until:` before `since:`. Also a malformed `[due]` entry in `.syscribe.toml` (bad `within` period, `active_statuses` not a list of strings) |
| `E781` | A `completions:` entry is malformed: not a list of maps, no `date:` or not a `YYYY-MM-DD` date, an `outcome:` other than `done`, `skipped`, `failed`, a `by:` that is not a username (or not on the `[users]` roster), an `evidence:` entry that is not `ref:`/`path:`/`commit:` (with an optional `rationale:`), or an unknown key |
| `E782` | `repeats:` on a ReviewRecord does not resolve, resolves to something that is not a ReviewRecord, names the record itself, or the chain it starts has a cycle or ends at a ReviewRecord with no `recurs:` |
| `W780` | (`--as-of`) A recurring element is overdue (past its next due date plus `grace:`) or was never done and has no `since:` |
| `W781` | (`--as-of`) An expiry date (a declared date field with `expires = true`, a TestEnvironment's `calibrationDue`) has passed on an element in an active status |
| `W782` | (`--as-of`) The done date of a recurring element cannot be determined: a TestCase with results but no date (no timestamp, no ingest date), a user type's `doneField` holding no date |
| `W783` | (`--as-of`) A TestEnvironment's `calibrationDue` has passed while `calibrationStatus:` is still `valid` (the status is never computed from the clock) |
| `I780` | (`--as-of`) A recurring element is due (from its due date to the end of its grace) or due soon (within its `lead:`, else `[due] within`, P30D) |
| `I781` | (`--as-of`) An expiry date falls within its `lead` (a field's `lead`, else `[due] within`) |

`recurs:`/`completions:`/`repeats:` on an element that does not admit them is `W047` (`W771` on a user type); `expires`/`lead`/`recurs`/`doneField` misdeclared in `[types]` is `W770`.

## User-defined link types (E630–E636, W630, W631, ADR-SYS-LINKTYPE-001)

Dormant unless `.syscribe.toml` declares `[linkTypes]` or an element carries `links:`.

| Code | Condition |
|---|---|
| `W630` | A `[linkTypes.<name>]` entry in `.syscribe.toml` is malformed (bad/colliding name or inverse, unparseable `cardinality`, non-zero lower bound without `sourceTypes`, unknown element type, unsupported `extends`, `relax`/`coverage` without `extends`, a code not relaxable for the base) — the entry is ignored as a whole, so its uses raise `E630`; or an entry has an unknown key (key ignored, entry kept) |
| `E630` | A `links:` key is not a declared link type — the message lists the declared types, or says none are declared and how to add a `[linkTypes.<name>]` table to `.syscribe.toml` |
| `E631` | `links:` is not a mapping, or a key's value is not a reference or a list of references |
| `E632` | A `links:` target does not resolve (by id or qualified name, like `satisfies:`) |
| `E633` | The element's `type:` is not in the link type's declared `sourceTypes` |
| `E634` | A resolved target's `type:` is not in the link type's declared `targetTypes` (names the target) |
| `E635` | An element holds more targets of a link type than its `cardinality` upper bound |
| `W631` | A non-`draft` element whose type is in a link type's `sourceTypes` holds fewer targets than the `cardinality` lower bound |
| `W632` | A malformed `[traceability]` entry in `.syscribe.toml` (unknown key; `require_breakdown_adr`/`require_amendments`/`require_reviewed_links` that is not `true`/`false`; `unattributed_links` that is not `"counted"`/`"uncounted"`, or `"uncounted"` without `require_reviewed_links`); the entry is ignored and the default kept (`E310` stays in force, `W324` stays off) |
| `E636` | A cycle — including a self-link — formed solely by links of an `acyclic = true` type; reported once per cycle, naming its members |

A type that `extends` `satisfies`/`verifies`/`derivedFrom`/`refines` is treated as that base link by
every base rule and reverse index (`E104`, `E105`, `E310`, `E312`, `E313`, `E316`, `W002`, `W300`,
`W303`, `W305`, …) except the codes it lists in `relax` (`E310`/`W303` are relaxed only when
every derivedFrom-like link on the requirement relaxes them); `coverage = false` keeps the checks but
gives no coverage credit. The built-in fields themselves are never relaxed.

## Custom fields (W041)

| Code | Severity | Condition |
|---|---|---|
| `W041` | warning | a `custom_fields` value is not a scalar or a list of scalars (e.g. a nested map); names the offending key |

## Naming (W042)

| Code | Severity | Condition |
|---|---|---|
| `W042` | warning | A qualified-name segment — an element's own name **or** a package/directory (namespace) name — is not a SysMLv2 **basic name** (`[A-Za-z_][A-Za-z0-9_]*`) and is not a stable id. Hyphens/spaces/punctuation are not allowed — rename using `_` or CamelCase. Such a name cannot be referenced in `appliesWhen`/`parameterConstraints` (where `-` is the subtraction operator). |
| `W065` | warning | An id-identified element (`Requirement`, `TestCase`, `ADR`, `PlanningItem`, …) is stored in a file whose stem differs from its `id` (convention: `<id>.md`). Opt-in: only checked when `.syscribe.toml` sets `[ids] check_file_names = true`. Draft-suppressed; skipped for synthesized/plugin/annotation elements. Gate with `--deny W065`. |

## Built-in types (W043, W044)

| Code | Severity | Condition |
|---|---|---|
| `W043` | warning | A type reference names a member of a **closed** auto-imported package (`ScalarValues`, `Base`) that the package does not declare (e.g. `ScalarValues::Flota`) — a likely typo; the message lists the known members. Recognised members resolve with no `W404`/`W043`. The **open** packages `ISQ`/`SI` are curated-recognised (clean) but lenient — an unrecognised `ISQ`/`SI` member is never flagged. |
| `W044` | warning | An element/feature declares both a recognised `ISQ` quantity type and a recognised `SI` unit whose physical **dimensions differ** (e.g. `ISQ::MassValue` + `unit: SI::metre`); names both dimensions. Lenient when either side is unrecognised. |
| `W057` | warning | An `ISQ::` quantity type or `SI::` unit is not known to this tool's tables (a subset of the SysML v2 library; SI-prefixed units such as `kN`, `mm`, `MHz` are parsed and known) — usually a typo; no dimensional check is possible for it. A bare `unit:` (`kg`, `kgg`) that is not known is `W057` only when it is a near miss of a known unit, with a `did you mean` hint; any other domain unit (`USD`, `percent`) stays permissive, and units declared under `[units]` in `.syscribe.toml` are known (REQ-TRS-FMT-002) |
| `W056` | A `connections:` endpoint's later segment (the port after the part) is not found on the part it follows — advisory; models often wire a sibling port loosely |

## Stereotypes — metadata applications (E317, E318, E322–E329, E650, E651, W045, W316, W650)

A stereotype is a `MetadataDef` applied via an element's `metadata:` field (SysMLv2 metadata, not UML).

| Code | Severity | Condition |
|---|---|---|
| `E317` | error | A `metadata:` application does not resolve to a `MetadataDef`. A `metadata:` list on a `features:` entry, at any depth, is checked like an element's, with its tagged values (`W045`, `E318`, `E322`–`E327`); the message starts `inline feature '<path>':` (REQ-TRS-USAGE-008). |
| `E318` | error | A `metadata:` application's `MetadataDef` declares `annotates:` that excludes the annotated element's type (abstract `Element`/`Definition`/`Usage` match; stdlib metadata recognised). |
| `W045` | warning | A tagged-value key in a `metadata:` application is not a declared feature of the `MetadataDef`; also on a `features:` entry's application (REQ-TRS-USAGE-008). |
| `E322` | error | A tagged value has the wrong type or a unit of a different dimension than its `MetadataDef` feature declares (`typedBy`, `unit`); also raised on the definition when a feature's `default` violates its own typing. |
| `E323` | error | A tagged value is outside the feature's declared `range` (`lo..hi`). |
| `E324` | error | A tagged value is not in the feature's declared `enumValues`. |
| `E325` | error | A tagged value has fewer or more values than the feature's declared `multiplicity` (an omitted required value included; a `default` counts as one value). |
| `E326` | error | A reference-typed tagged value (`typedBy:` an element-type name such as `PartDef`) does not resolve, or resolves to an element of another type. |
| `E327` | error | A `constraints:` entry of a `MetadataDef` evaluates false for an application (`A implies B` is accepted), or does not parse (reported on the definition). |
| `E328` | error | An abstract `MetadataDef` (`isAbstract: true`) is applied directly; apply a specialisation of it. |
| `E329` | error | A `MetadataDef` `supertype:` is not a valid specialisation: it does not resolve, is not a `MetadataDef`, is on a cycle, or the sub-definition widens a `range`, adds `enumValues`, or `annotates` a kind its supertype does not. |
| `E650` | error | A `MetadataDef` `checks:` entry fails on an element that carries the stereotype (`severity: error`, the default), or the entry is malformed — no `expr:`, a bad `severity:`, an expression that does not parse, or a call naming a stereotype that does not exist (reported on the definition). |
| `W650` | warning | A `MetadataDef` `checks:` entry with `severity: warning` fails on an element that carries the stereotype. Draft-suppressed; gate with `--deny W650`. |
| `E651` | error | A stereotype selector is malformed (a mapping needs `stereotype:`, optional `where:`; or the string `Def where <expr>`), its `where` expression does not parse, or it names no `MetadataDef`. Reported on the TestPlan whose `selection.stereotypes` holds it. |
| `E660` | error | An `ArchitectureRule` of kind `forbid-dependency`, `allow-only` or `layering` (`severity: error`) is violated: a component chosen by `from` depends, directly or through a chain of connections, usages and allocations (and performed actions and operation calls when `via` names `performs`, `operations`), on one chosen by `to`. The message names the rule and the whole path. |
| `W660` | warning | The same violation under `severity: warning`. |
| `E661` | error | An `ArchitectureRule` of kind `independence` (`severity: error`) is violated: the two chosen sets both depend on a shared component. One finding per shared component, with a path from each set. |
| `W661` | warning | The same violation under `severity: warning`. |
| `E662` | error | An `ArchitectureRule` is malformed — id not `AR-…`, `name` missing, unknown `kind`, `from`/`to` missing (where the kind needs them), `layers` or `maxDepth` missing or malformed, a malformed waiver or a selector with an unknown key, an empty selector, a bad domain or an unknown stereotype, a bad `via` or `severity` — and is not evaluated. |
| `E663` | error | An `ArchitectureRule` of kind `max-depth` (`severity: error`) is violated: a dependency chain starting at a chosen component is longer than `maxDepth`. The message names the rule, the start, the depth and the chain; a chain contained in a longer reported one is not reported again (REQ-TRS-ARCH-007). |
| `E670` | error | An operation's `errors:` is wrong: an entry does not resolve or is not an `ItemDef`, `AttributeDef` or enumeration, or the operation is asynchronous (`isAsync: true`) and so returns nothing (REQ-TRS-OPS-001). |
| `E671` | error | An operation's `realizedBy:` does not resolve to an `ActionDef` (REQ-TRS-OPS-002). |
| `E672` | error | An operation's signature differs from that of the `ActionDef` that realises it: a parameter the action lacks, an extra action parameter, a different direction, type or unit, or a return that does not correspond (one finding per difference; REQ-TRS-OPS-003). |
| `E673` | error | A sub-action's `operation:` is on something other than a `SendAction`/`PerformAction`, or does not name an operation (`<owner>::<name>`: the owner does not resolve or declares no such operation) (REQ-TRS-OPCALL-001). |
| `E674` | error | A call that names an operation passes an argument that is not one of its input parameters, or omits an `in`/`inout` parameter (REQ-TRS-OPCALL-002). |
| `E675` | error | An argument value of a call that names an operation has a different kind (number, boolean, string) or unit dimension than its parameter declares, found statically; names and untypable values are not checked (REQ-TRS-OPCALL-003). |
| `E680` | error | An `AttributeDef`'s `range:` (or a `features:` entry's) is not an interval (`lo..hi`, `[lo, hi]`, `(lo, hi)`, `[lo, hi)` or `(lo, hi]`, with `lo <= hi`; `*` for an open end: `[0, *)`, `(*, 85]`, `0..*`, `*..85`) or not text, or its `pattern:` is not a valid regular expression (REQ-TRS-DATA-001). A `*` end with a square bracket (`[0, *]`), `*` on both ends, and `inf`/`+inf`/`-inf` are refused; the message names the cause and `*` (REQ-TRS-DATA-005). |
| `E681` | error | An `AttributeDef`'s `default:` is outside its (inherited) `range:`, not a number under a numeric range, or does not match its `pattern:` (REQ-TRS-DATA-002). |
| `E682` | error | A `value:` bound to an inline feature (at any nesting depth) or a usage element is outside the `range:` — converted to its `unit:` — or does not match the `pattern:` in full of the feature's effective type: its own `typedBy:`, resolved from the owner's package outward like `E111`, else the type of the feature it redefines (explicitly or by name) or subsets, transitively — or of a `range:`/`pattern:` on the entry itself or on the entry it redefines. A list is checked member by member and the message names the member; a value bound to a feature parameter (`{{Feature.param}}`) is checked against the value it takes in every stored Configuration, also without `--config`, and the message names the placeholder, the value and the Configurations (`… is bound to {{Features::Radio.channel}}, which is 150 in CONF-DEMO-002, outside the range [1, 100] of Types::Channel`); a Configuration where the element or entry is inactive, the parameter's feature is not selected, the parameter has no value, or it is still open at the Configuration's `bindingStage:` and not bound there checks nothing; `--config` names its Configuration the same way, once (REQ-TRS-DATA-003, REQ-TRS-USAGE-002, REQ-TRS-USAGE-006, REQ-TRS-VARVAL-009). |
| `E683` | error | A specialising `AttributeDef` widens its supertype: a `range:` not contained in the supertype's (an open end of the supertype is not covered by a closed end; a subtype may close a `*` end, never open a closed one, REQ-TRS-DATA-005), or a different `pattern:` (REQ-TRS-DATA-002). Also a `range:`/`pattern:` on a `features:` entry that does not narrow the effective type's or the redefined entry's (REQ-TRS-USAGE-006). |
| `E684` | error | A value of a feature whose effective type is an `EnumerationDef` is not one of its literals: a literal of another enumeration (`Other::lit`; the message names both enumerations), or a bare name that is no literal (the message lists the literals, closest first). `Enum::lit` naming a literal its own enumeration lacks stays `E124` (REQ-TRS-USAGE-003). |
| `E685` | error | A reference value names no element. A `value:` is a reference when the feature is `isReference: true` or its effective type is an occurrence or structure definition (`PartDef`, `ItemDef`, `PortDef`, `ActionDef`, …); it names a qualified name (relative to the owner's package, walking outward), an id or a feature of an enclosing namespace, optionally followed by a feature chain into inline features (`Pkg::Part.feature`) — never a display name (REQ-TRS-USAGE-004). |
| `E686` | error | The number of values a `value:` gives (a scalar is one, a list as many as its members) is outside the feature's effective multiplicity: its own `multiplicity:`, else that of the feature it redefines or subsets, else the SysML v2 §7.6.3 default `1..1` for an attribute, item, part or port owned by a definition or usage. A named bound is not compared (REQ-TRS-USAGE-005). |
| `E687` | error | A variation holds something other than variants: a usage owned by an `isVariation: true` element that is not `isVariant: true` (a variation's `features:` entries are implicitly its variants), or a variation definition whose `supertype:` is a variation. Checked on every origin (REQ-TRS-USAGE-007, SysML v2 §7.6.7). |
| `E688` | error | A feature that redefines a variation usage (explicitly or by name) chooses something that is none of its variants: a `typedBy:` that names neither a variant nor a variant's type, a `subsets:` that names no variant, or a `value:` that names no variant; the message lists the variants. Stating no choice (or the variation's own type) is not a finding, nor is a variant typed by a definition unrelated to its variation. The variants of an inline variation entry (`isVariation: true` on a `features:` entry) are its nested entries (REQ-TRS-USAGE-007). |
| `E690` | error | The static memory of the components allocated to a hardware part (and of everything they contain, each counted once) exceeds `capacity × margin / 100` for a resource it declares a capacity for (`ramCapacity`, `flashCapacity`, `nvmCapacity`); RAM includes `stack`. Names the part, the resource, the use, the limit and the contributors, largest first (REQ-TRS-BUD-002). |
| `E691` | error | A budget field is malformed: a size (`ram`, `flash`, `nvm`, `stack`, `ramCapacity`, `flashCapacity`, `nvmCapacity`) that is negative, not a number or `<number> <unit>`, or has an unknown or ambiguous unit (`KB`; use `kB` or `KiB`), or a `margin` outside 0–100 (REQ-TRS-BUD-001). Also: a `period` or `deadline` that is not a positive duration, a `priority` that is not an integer, a malformed `cpuMargin`, or a `scheduling` other than `edf`/`rate-monotonic` (REQ-TRS-BUD-004). `priority:` means this integer only on a `PartDef`/`Part`; on a `PlanningItem` it is `urgent · high · medium · low` (`E729`, GH #622) |
| `E692` | error | The CPU utilisation of the tasks (software parts with a `period` and a `wcet` duration) allocated to a hardware part that declares `cpuMargin` or `scheduling`, counting contained components once, exceeds its limit: the bound (1 for `edf`, Liu–Layland `n (2^(1/n) − 1)` for `rate-monotonic`) × `cpuMargin` / 100. Names the utilisation, the limit and the tasks, largest first (REQ-TRS-BUD-006). |
| `E693` | error | A software part's `wcet` (when it is a duration) is greater than its `deadline` (REQ-TRS-BUD-005). |
| `E694` | error | A `Requirement`'s `budgetChecks:` is malformed (not a list of mappings, an unknown key, a missing `element` or `resource`, a `resource` other than `ram`/`flash`/`nvm`/`cpu`, a `maxUtilisation` outside 0–100), or an entry's `element` does not resolve, is not a `PartDef`/`Part`, or declares no capacity for the resource (no `<resource>Capacity`; no `cpuMargin`/`scheduling` for `cpu`). An invalid entry keeps the requirement from being verified by the roll-up (REQ-TRS-BUD-007). |
| `W694` | warning | A `budgetChecks:` entry of a `Requirement` fails: the utilisation of the resource on the element is above the limit (`maxUtilisation`, else the part's margin, or its CPU bound × `cpuMargin`). Names the requirement, the element, the resource, the utilisation and the limit. A requirement with a failing check is not verified by the roll-up, so `W002` stays (REQ-TRS-BUD-007). |
| `E730` | error | A part's `deploymentKind` is not one of `soc`, `core`, `partition`, `container`, `process`, `thread` (REQ-TRS-DEPL-001). |
| `E731` | error | A deployment node contains (through `features:`) a node that is not of a later kind than its own, outermost first: `soc` > `core` > `partition` > `container` > `process` > `thread` (REQ-TRS-DEPL-001). |
| `E732` | error | A component is allocated to two or more distinct parts that declare a `deploymentKind`, and is not marked `replicated: true` (REQ-TRS-DEPL-002). |
| `E733` | error | A component is allocated to a deployment node that declares a lower `asilLevel` (QM < A < B < C < D) or `silLevel` than the component; nodes or components that declare none are not checked (REQ-TRS-DEPL-003). |
| `W734` | warning | A software component (`domain: software`, no `deploymentKind`) is deployed on no node: neither it, a part containing it, nor a part it contains is allocated to a part with a `deploymentKind`. Raised only when the model declares a deployment node (REQ-TRS-DEPL-004). |
| `E740` | error | A part's `level` is not `component` or `unit` (REQ-TRS-UNIT-001). |
| `E741` | error | A non-`draft` `level: unit` part has no `implementedBy:` code link (REQ-TRS-UNIT-002). |
| `E742` | error | A non-`draft` `level: unit` part satisfies no requirement (REQ-TRS-UNIT-002). |
| `E743` | error | A non-`draft` `level: unit` part has no unit-level test: no `testLevel: L1` TestCase verifies it or a requirement it satisfies (REQ-TRS-UNIT-002). |
| `E744` | error | A non-`draft` `level: unit` part is contained (through `features:`) by no part with `level: component` (REQ-TRS-UNIT-002). |
| `W662` | warning | An `ArchitectureRule` selector (`from` or `to`) chooses no component, so the rule would pass without checking anything. |
| `W663` | warning | The same violation under `severity: warning`. |
| `W664` | warning | An `ArchitectureRule` waiver is expired — under `validate --as-of <date>` only, when `expires` is that date or earlier, so it no longer suppresses anything (plain `validate` reads no clock and applies every well-formed waiver; ADR-SYS-RECUR-001) — or suppresses nothing (REQ-TRS-ARCH-008). |
| `W740` | warning | A `level: unit` part has an `implementedBy:` local path that names no symbol (`path#symbol`); remote URIs and package references are not judged (REQ-TRS-UNIT-002). |
| `W316` | warning | `[metadata] profiles` in `.syscribe.toml` names an element that is not a package with `profile: true` (or does not exist). |

## Stable-ID prefixes, unknown fields, locale variants and about comments (W046, W047, W049, W051, W052)

| Code | Condition |
|---|---|
| `W046` | An `[ids.prefixes]` entry in `.syscribe.toml` is malformed: the key is not an id-identified element type, or a prefix does not match `^[A-Z][A-Z0-9]{1,11}$`. The offending entry/prefix is ignored; well-formed siblings still apply. Also an `[ids] reservation_ttl` that is not a positive whole number and a unit (`24h`, `30m`, `7d`, `90s`); the default of 24 h then applies |
| `W047` | A top-level frontmatter key is not a recognised schema field (and is not `custom_fields:`) — likely a typo (`reqDomian`, `verifis`). One finding per key; move author-defined data under `custom_fields:` (§3.15). Also a key inside a `features:` entry (nested lists included, the entry named by its path `outer.inner`) that is not an inline-feature field (§3.6.1); an element field there (e.g. `connections`) is told to move to the owner's top level (REQ-TRS-SCHEMA-003). Also a key inside a `subStates:` or `transitions:` entry of a `StateDef`/`State` that is not a sub-state (§8.8.2) or transition (§8.8.3) field, naming the sub-state by its path or the transition by its endpoints and position; `appliesWhen` is a key of both (GH #649, §8.8.3) and is not reported; a trigger key beside `accept:` (`after`, `when`, …) is told to move inside it (REQ-TRS-SCHEMA-004, GH #642). `bindingTime:`/`latestBindingTime:` on a `features:` entry, or at the top level of an `Attribute`/`AttributeDef`, is `W047` with a hint to the derived binding (`show --config`, `refs`): only a `FeatureDef` and its parameters declare a binding time (REQ-TRS-BT-042). `defaultValue:` on a `FeatureDef` or a `featureTree:` entry is `W047` with a message naming the replacements — `mandatory: true`, an explicit `features:` entry in each Configuration, or a shared `derivedFrom:` base — since a feature has no default selection (§9.6, `ADR-SYS-CFGVAL-002`). The retired two-level fields (§9.9, `ADR-SYS-HPLE-002`) are `W047` naming their replacement and create no link: `contributesTo:` on any element (add the feature to the upper feature's `requires:`), `satisfies:` on a `Configuration` (name it in the upper `Configuration`'s `subConfigurations:`). Gate with `--deny W047` |
| `W049` | `qualifiedName:` on a file without `locale:` differs from the element's path-derived qualified name. It is not an identity override (the qualified name is purely path-derived, §4.5/§11.3) and is ignored — move or rename the file instead (§3.1) |
| `W058` | A name-identified element's `name:` differs from the file (or directory) name that forms its qualified name, so references written with the `name:` do not resolve (exempt: a `name:` containing a space or starting with `<`; `FeatureModel` and `FMEASheet`) |
| `W059` | A `visibility: private` element is referenced (`supertype:`/`typedBy:`) from outside the namespace that owns it |
| `W051` | A §3.10 locale variant is partly ignored: its target already has documentation for that locale (an earlier variant, or the element's own `locale:` — the first wins), its `type:` differs from the target's, or it declares fields other than `type`/`name`/`locale`/`qualifiedName` (a variant never redefines the element's structure) (§3.10) |
| `W052` | A §3.10 `about:` comment is partly ignored: it declares fields other than `type`/`name`/`about`/`locale` (a comment defines no element), an `about:` entry is not a non-empty string, or `about:` lists nothing; or `about:` is set on a package `_index.md`, which defines its package and is never a comment (§3.10) |

## Binding times (E750–E766, W750–W758, I750, ADR-SYS-BT-001)

Dormant unless `.syscribe.toml` declares `[bindingTimes]`; the built-in vocabulary is `compile < load < runtime`.

| Code | Condition |
|---|---|
| `E750` | `latestBindingTime:` is earlier than `bindingTime:` on a `FeatureDef` or one of its parameters — the binding window closes before it opens (§9.7) |
| `E751` | A `Configuration`'s `bindingStage:` is not a stage of the effective binding-time vocabulary — `compile`/`load`/`runtime` plus any declared in `[bindingTimes]`; the Configuration is then checked as unstaged (§9.8) |
| `E752` | A staged `Configuration` selects a feature (a `features:` entry of its own) or binds a parameter (a `parameterBindings:` entry) whose binding window does not contain its `bindingStage:` (§9.8) |
| `E753` | A staged `Configuration` is `derivedFrom:` a staged base whose `bindingStage:` is **later** than its own (§9.8) |
| `E754` | A `Configuration`, staged or not, sets a `<feature>.<param>` binding to a different value, or flips a feature selection, that the nearest `derivedFrom:` ancestor authoring it decided when that ancestor is staged — a staged decision is closed for every descendant, and listing the key in `overrides:` does not reopen it (§9.8, GH #626) |
| `E755` | A `parameterNarrowing:` entry is malformed, names no declared `FeatureDef` parameter, mismatches the parameter's kind (range vs `enumValues`), or **widens** the parameter's declared `range:`/`enumValues:` or an ancestor Configuration's narrowing (§9.8) |
| `E756` | A `parameterBindings:` value lies outside what the parameter was narrowed to along the `derivedFrom:` chain (§9.8); `E205`/`E206` judge a value against the declaration, this against the narrowing |
| `E757` | A required parameter (no default, not fixed) of a selected feature is unbound in a staged `Configuration`'s chain and its binding window closed **before** that Configuration's `bindingStage:` — no later stage can bind it; reported in place of `W017` (§9.8) |
| `E758` | A staged `Configuration` closes the last valid completion: the choices made up to its `bindingStage:` (its effective selection restricted to features whose window opens no later) leave no valid configuration. Reported by `feature-check --deep` on the earliest Configuration of a `derivedFrom:` chain to do so; a staged Configuration with open features is judged by this instead of `E225` (§9.8) |
| `E759` | A parameter's `fallback:` — the safe value for a missing or invalid late binding — lies outside the parameter's own `range:` or `enumValues:` (§9.7). Reported once each by `validate` and `feature-check` |
| `E760` | `params check`: the values file has a key the contract does not — an unknown top-level key, feature toggle, feature or parameter (§9.8) |
| `E761` | `params check`: the values file is not valid YAML, is not a mapping where one is expected, or a value has the wrong type for the parameter (§9.8) |
| `E762` | `params check`: a required parameter of the contract is missing from the values file or is still an open `null` placeholder (§9.8) |
| `E763` | `params check`: the values file's feature toggles, with what the Configuration has closed, break a feature rule — a mandatory member deselected, a feature selected without its parent, a group outside its cardinality, a `requires:` or an `excludes:` — judged on the one effective selection with the evaluation `validate` uses; the message names the features and the code `validate` gives the rule (`E216`–`E220`, `E244`) (§9.8, REQ-TRS-BT-040) |
| `E764` | `params check`: the values file's parameter values, with what the Configuration has closed, break a `parameterConstraints:` entry (derived parameters computed from the file's values); an entry that reads a value the file does not set is reported as undetermined, not as this (§9.8, REQ-TRS-BT-040) |
| `E765` | A design element's effective `realisedAt:` (its own, else that of its `typedBy:` definition, else of the nearest `supertype:` that states one), or a build variable's build stage (`[variability] build_stage`, default `compile`), is **earlier** than the opening of the binding window of a feature or parameter it consumes in every product — a top-level conjunct of its effective `appliesWhen:` or of an entry's gate, a `{{Feature.param}}` placeholder (followed through `drives:`/`bindTo:` and `derivedFrom:`), a parameter whose `consumedBy:` names it or a path its `implementedBy:` covers, or a build variable's own feature or parameter: no product can decide the item while the realisation can still accept it. A declaration check, like `E229`; `realisedAt: runtime` never conflicts (§9.10a, ADR-SYS-BT-003) |
| `E766` | A staged `Configuration` leaves a feature or parameter a present realisation consumes undecided at the realisation's stage — an open feature that leaves its gate undecided, or a parameter with a window reaching past the stage that no Configuration of the chain at that stage or earlier binds. Reported once, on the earliest `Configuration` of the `derivedFrom:` chain at or past the stage; not waivable. `build-config --config` refuses on it for a build variable (§9.10a, ADR-SYS-BT-003) |
| `W752` | `validate --config` / `residual`: an element references a variant-retained one yet applies only where it does not (their `appliesWhen:` conditions can never hold together), so it relies on the absence of an element the staged projection keeps because its condition is still open (§9.8) |
| `W753` | A non-draft requirement with a SIL/ASIL/CAL level is influenced — through its `appliesWhen:` or a `{{Feature.param}}` placeholder — by a feature or parameter bound at `load` or later, and no non-draft verifying `TestCase` lists it in `coversVariability:`. Opt-in (draft-suppressed, silent without binding windows); gate with `--deny W753` (§9.8) |
| `W754` | A `TestCase`'s `coversVariability:` entry names no feature or parameter of the feature model (§9.8) |
| `W755` | `params check`: as `E764`, for a `parameterConstraints:` entry with `severity: warning`; gate with `--deny W755` (§9.8, REQ-TRS-BT-040) |
| `W756` | Opt-in (`[variability] residual_constraints = true`): a staged `Configuration` that is not `draft` leaves at least one constraint its open choices can break — a feature rule some values of its open features break, or a `parameterConstraints:` entry values inside the effective ranges of its open parameters break or that cannot be decided (`unknown`); the running system has to enforce it. `residual --config` lists each with an example. Gate with `--deny W756` (§9.8, REQ-TRS-BT-041) |
| `W757` | A malformed `[variability]` entry in `.syscribe.toml` — an unknown key, a `residual_constraints` that is not `true`/`false`, a `build_stage` that names no stage of the binding-time vocabulary (the build stage stays `compile`), an `interaction_coverage` that is not 1, 2 or 3 (the gate stays off), a `[variability]` that is not a table; the entry is ignored (§9.8) |
| `W758` | As `E765`, where the item's binding window contains the consumer's stage but reaches past it — a product that decides it later cannot reach the realisation. Dormant unless both the consumer and the item state a stage; draft-suppressed; gate with `--deny W758` (§9.10a, ADR-SYS-BT-003) |
| `W750` | A `[bindingTimes.<name>]` entry in `.syscribe.toml` is malformed — a name that is not a basic name or that redeclares a built-in stage, an unknown key, a non-string value, neither `after:` nor `before:`, a neighbour that is not a declared stage (or is itself ignored), a cyclic order, `after:` not earlier than `before:`, or the same position as another stage (see below); the entry is ignored whole and the rest of the vocabulary stays in force |
| `W751` | `params check`: the values file was generated from a different model state (its `projection-hash` header differs from the contract's), or carries none — regenerate it with `params export`; gate with `--deny W751` (§9.8) |

## Suspect links (W090, W097, ADR-SYS-SUSLINK-001)

| Code | Condition |
|---|---|
| `W090` | Suspect link: a trace-link target's normative content (body + normative frontmatter) changed since the source's `traceBaselines:` entry for it was captured (for an element with no `.md` of its own — a `foreignFormat:` plugin's, an `annotationFormat:` package's or a `sysmlSubmodel: true` package's — the `elementBaselines:` entry for it on its anchor `_index.md`, GH #573) — or, for an `implementedBy:` entry `path#symbol` baselined under that key, the code symbol's source text changed (GH #564; message `suspect code symbol`). Review, then re-baseline with `suspect accept <src> <tgt>` (the target as written, e.g. `repo:src/x.rs#parse`). Unbaselined links and symbols are silent; a baselined symbol that is no longer found is `W089`/`W023`, not `W090`. Gate with `--deny W090` |
| `W097` | (GH #573, #575) An anchor's `elementBaselines:` or `elementLinkProvenance:` entry (on the `_index.md` of a `foreignFormat:`/`annotationFormat:`/`sysmlSubmodel: true` package, or on a `FeatureModel` sheet) is keyed by a qualified name that is not an element without a file of its own under that anchor (a plugin, annotated-source or SysML v2 element, or a `featureTree:` entry): it was renamed or removed, so the entry is never read. Fix: remove the entry, then baseline the element's links again with `suspect accept <element> <target>` (for `elementLinkProvenance:`, record their provenance again with `link-review`) under its current name. Gate with `--deny W097` |

## Item and question references (W092–W094, GH #453)

| Code | Condition |
|---|---|
| `W092` | Dangling item or question reference, or a bad item anchor. An element body (or, under `lint-docs`, an external doc) cites `REQ-X#slug` for an anchor REQ-X does not define, `REQ-X#5` / `REQ-X item 5` beyond its count of top-level numbered items, or `PI-Y#Q31` for a question PI-Y does not carry; or a Requirement defines the same `{#slug}` twice, or writes a malformed `{#…}` token (slug must be `[a-z][a-z0-9-]*`). Only references whose element part resolves to a Requirement (item forms) or PlanningItem (`#Qn`) are checked. Fix: correct the reference (`check-ref REQ-X#slug` shows what resolves), add the missing `{#slug}` after the item's number, or rename the duplicate anchor. Prefer anchors to numbers, which shift when an item is inserted A citation of a `[repos]` peer element's item or question is checked against the peer element, the finding on the local file (GH #546). |
| `W093` | An element whose status is past draft (anything but none, `draft`, `proposed`, `todo`, `in_progress`, `blocked`, `open`, or a retiring status such as `deprecated`/`superseded`/`retired`) cites a PlanningItem question `PI-Y#Qn` that is still `open` — it relies on an undecided point. A PlanningItem citing its own question is exempt (`W317` covers `done`). Fix: answer the question (`set PI-Y question.answer Qn text=…`) and state the answer in the text, or move the citing element back to `draft` |
| `W094` | An `answered` question is cited with "to confirm"-style wording in the same sentence ("to confirm", "to be confirmed", "TBC", "pending confirmation", "awaiting"; case-insensitive, whole words; replace the list with `[references] open_markers = [...]` in `.syscribe.toml`, an empty list disables the check). Also raised against `.syscribe.toml` for a malformed `[references]` entry (unknown key, `open_markers` not a list of strings, or `copied_values` not `true`/`false`), which is then ignored. Fix: rewrite the sentence to state the recorded answer (`check-ref PI-Y#Qn` prints it). Heuristic and advisory in `lint-docs` |

## Value references (E331, W095, W096, W098, GH #452; W333, GH #585)

| Code | Condition |
|---|---|
| `E331` | A value reference `{{Elem.attr}}` in an element body does not resolve (GH #452): its element part names no element (by stable id, exact qualified name, or a basic name — the last qualified-name segment — that exactly one element has) or a basic name several elements share (the message lists their qualified names), its attribute path names no attribute of that element, or the attribute holds no single scalar value (a list, a map, or a `features:` entry with neither `value:` nor `default:`, such as a port). The message lists the element's attributes that have a value. References are read outside code (inline code spans and fenced blocks stay literal) but inside fenced `gherkin`/`feature` scenario blocks, and in the expressions of an executable state machine (`variables:`, `subStates:`, `transitions:`, `initialEffect:`, `entryAction:`, GH #590). In a machine or a scenario step it is also `E331` when the reference cannot be read as an expression: a unit word written after a value that already carries its unit (`{{Grid.clearingMs}} ms`) (an attribute bound to a feature parameter, `value: "{{Features::F.p}}"`, reads as that placeholder instead, GH #601; a variant-dependent one is checked at its first alternative and refused in a run without `--config`); the machine is then checked with `0` (`0 s` in an `after:`) in its place, and lowering it for a run reports the same `E331` and runs nothing. Not a value reference, so never `E331`: an element part that resolves to a `FeatureDef`, a `::` path or `FEAT-` id that resolves to nothing (a feature-parameter placeholder, `E240`/`E241`), an unresolved bare name starting with a lowercase letter (`{{ user.name }}`, template text). Fix: name the element by id or full qualified name and pick an attribute from the list (`syscribe -m <root> show <Elem>` shows them), or give the attribute a `value:` |
| `W095` | Opt-in, `[references] copied_values = true` (GH #452): an element body (prose or a scenario) states, as a numeric literal, the current value of an attribute of an element it links to — any outgoing reference (`satisfies`, `verifies`, `verifiesElement`, `derivedFrom`, `refines`, `allocatedTo`/`allocatedFrom`, `typedBy`, `supertype`, `achieves`, `evidence` `ref:`, user-defined `links:`) or the element of one of its own `{{…}}` references. Noise filter: the literal must be a whole token (not part of an id such as `TC-47244`, a version, a date, a time or a word; a unit right after it, `10ms`, is allowed); thousands separators (space, `,`, `_`, `'`) are read; values below 10 and integers from 1900 to 2100 (years) are ignored; code is skipped. A value written as a plain number with an optional unit word is compared by magnitude (the unit is not converted). Advisory in `lint-docs`, where a document's links are its `{{…}}` targets. Fix: replace the literal with the reference the message suggests (`{{Elem.attr}}`); `refs Elem.attr` lists every copy |
| `W096` | A stale copy (GH #452): a non-draft element's body states, as a numeric literal, a previous value of an attribute of an element it links to or references (the links and noise filter of `W095`), different from the attribute's current value and from every current value of the linked elements' attributes. Previous values come from the committed versions of the file that holds the attribute (`git log --follow` plus one `git cat-file --batch` per file, at most `[agents] audit_limit` commits, default 200). Independent of `copied_values`; no git, or no repository: nothing is reported. Fix: update the literal to the current value, or better replace it with the reference the message suggests (`{{Elem.attr}}`); `refs Elem.attr` lists every stale copy |
| `W098` | `lint-docs`: a value reference in an external document (`.tex`, `.typ`, `.adoc`, `.html`, `.txt`, read by `lint-docs` with the delimiters `[documents.delimiters]` gives the file type) does not resolve: unknown element, unknown attribute or feature parameter, or an attribute with no single value. A feature parameter that only lacks a value outside a Configuration is not reported. `render <file>` refuses the same reference as `E331` (GH #530, REQ-TRS-DOCREF-002) |

## Requirement quality lint and glossary (W110–W119, E130–E132, GH #586, ADR-SYS-REQLINT-001)

| Code | Condition |
|---|---|
| `W110` | Requirement lint (GH #586, ADR-SYS-REQLINT-001; `req-lint`, and `validate` with `[reqLint] validate = true` for statuses past `draft`): a vague term in an obligation sentence (one with `shall`, `must` or `should`) of a native Requirement's normative text — `adequate`, `appropriate`, `acceptable`, `clear`, `easy`, `efficient`, `fast`, `flexible`, `intuitive`, `meaningful`, `minimal`, `quickly`, `reasonable`, `relevant`, `robust`, `seamless`, `significant`, `sufficient`, `suitable`, `timely`, `typical`, `user-friendly`, `various`, `best`, `better`, `optimal`, `optimise`/`maximise`/`minimise` (with inflections and `-ly` forms), `state-of-the-art`, … plus `[reqLint] extra_vague_words`. Not reported inside a glossary `Term`'s name, synonym or acronym, inside an escape phrase (`W111`), or for `clear` used as a verb (after `to`, `and`, `or`, `shall`, `not`). Code, `{{…}}` references, quoted strings, link targets, URLs, anchors and stable ids are not read. Fix: state the observable property, define the word as a `Term`, or waive it in `lintWaivers:` with a reason |
| `W111` | Requirement lint: an escape or open-ended clause in an obligation sentence — `if possible`, `where possible`, `as appropriate`, `as applicable`, `where applicable`, `if necessary`, `as required`, `as needed`, `if needed`, `where meaningful`, `to the extent possible`, `etc.`, `and so on`, `including but not limited to`, `and/or` plus `[reqLint] extra_escape_phrases`. Fix: state the condition, list the cases, or split the requirement |
| `W112` | Requirement lint: a placeholder anywhere in the normative text (not only obligation sentences) — `TBD`, `TBC`, `TBS`, `TBR` (case-sensitive) or `to be determined/defined/decided/confirmed`. Fix: complete the statement before it is reviewed |
| `W113` | Requirement lint: `must` or `should` as the modal of an obligation (ISO/IEC/IEEE 29148 §5.2.4 uses `shall`; a sentence-initial `Should` is a condition, not a modal). The LSP offers a quick fix replacing it with `shall` |
| `W114` | Requirement lint, opt-in (`[reqLint] enable = ["W114"]` or `req-lint --enable W114`): two or more `shall` in one sentence — likely two requirements. A `shall` after `otherwise`, `else`, `when absent` or `if not` (the response of the same requirement) is not counted. Reported at the second counted `shall`. Fix: split into numbered items or separate requirements |
| `W115` | Requirement lint: a bound with no unit — `at most`/`at least`/`no more than`/`within`/`less than`/`up to`/`≤`/… followed by a number (or a range `5–10`, `5 to 10`) that is followed by the end of the sentence, punctuation or a function word instead of a unit. A unit glued to the number (`10ms`), a `%`, an id-like or version-like token and a word naming the quantity (`3 retries`) are accepted. Fix: give the unit, or a value reference `{{Elem.attr}}` that carries it |
| `W116` | Requirement lint, opt-in (`[reqLint] enable = ["W116"]`): an acronym (two or more capitals, an optional trailing `s`) that is not a glossary `Term`'s name, synonym or acronym and is not expanded in the same requirement (`Long Form (ACR)` or `ACR (Long Form)`). A known unit right after a number (`5 V`, `2 MW`) is not an acronym. Reported once per acronym per requirement. No built-in acronym list. `glossary candidates` lists them with counts |
| `W117` | Requirement lint: a word a glossary `Term` lists under `avoid:` — the message names the preferred term; or the name of a `Term` with `status: deprecated` and a `replacedBy:` (the message names the successor). Fix: use the preferred term |
| `W118` | Requirement lint: a Requirement declares `earsPattern:` (`ubiquitous`, `event`, `state`, `unwanted`, `optional`, `complex`) and an obligation sentence's EARS class differs — `While …, the X shall` (state), `When …, the X shall` (event), `If …, then the X shall` (unwanted), `Where …, the X shall` (optional), two or more of these (complex), `The X shall` (ubiquitous). An unclassified sentence differs from any pattern. `req-lint --ears` lists the class of every sentence |
| `W119` | Requirement lint configuration and waivers: a malformed `[reqLint]` table in `.syscribe.toml` (unknown key, unknown code, `disable` not a code → reason table or with an empty reason); a malformed `lintWaivers:` entry on a Requirement (not a list of mappings, an unknown key, no `code`, a code outside W110–W118, no `reason`); or a stale waiver — one that waives nothing while its rule is enabled. Raised by `validate` whenever the table or a waiver exists, whatever `[reqLint] validate` says. `lintWaivers:` is excluded from the suspect projection (`W090`) |
| `E130` | A malformed glossary `Term` (GH #586): no `name`, an empty definition (body), `synonyms:`/`avoid:` not a list of strings, an `acronym:` that is not one word, a `status:` outside `draft · approved · deprecated`, a `replacedBy:` that names no `Term`; or a `Glossary` sheet whose `terms:` is not a list, or an entry that is not a mapping or has no `name:` (the entry is skipped) |
| `E131` | A word defined twice in the glossary: two `Term`s share a name, synonym or acronym (case-insensitive), or one Term's word is listed under another's `avoid:`; or a `Glossary` entry whose (given or derived) id another element already has (the entry is skipped — give it an explicit `id:`) |
| `E132` | A Requirement's `earsPattern:` is not one of `ubiquitous`, `event`, `state`, `unwanted`, `optional`, `complex` (always checked, with or without `[reqLint]`) |

## Stale results (W091, REQ-TRS-RESJOIN-001)

| Code | Condition |
|---|---|
| `W091` | Stale result: results recorded (`ingest-results --format records`) for a non-draft `TestCase` predate a change to the TestCase or to a requirement it `verifies:` (normative projection hash, as for `W090`; editorial fields and ordinary status changes do not count), or the requirement no longer exists. The verdict is unchanged and `trace` marks it `[stale]`. Re-run the test and re-ingest. Records ingested without hashes are silent. Gate with `--deny W091` |

## Release baselines (E520–E522, W520, ADR-SYS-BASELINE-001)

| Code | Condition |
|---|---|
| `E520` | A `status: released` `Baseline`'s frozen scope has drifted — the recomputed aggregate content hash no longer matches its `seal` |
| `W520` | A `status: approved` `Baseline`'s frozen scope has drifted (the `approved` grade of `E520`; `draft` is silent, `superseded` is skipped) |
| `E521` | A `Baseline`'s `seal.aggregateHash` disagrees with its JSON manifest under `baselines/` — the seal was tampered with or the manifest is stale |
| `E522` | A `Baseline`'s `supersedes:` names a baseline that resolves to no element |

## Native SysML v2 submodel ingestion (W540–W544, ADR-SYS-SYSMLV2-001)

| Code | Condition |
|---|---|
| `W540` | A nested `_index.md` (or other stray `.md`) inside a `sysmlSubmodel:` subtree is ignored — nested files carry no namespace meaning there |
| `W541` | A `.sysml`/`.kerml` file in a `sysmlSubmodel:` subtree could not be read, or failed to parse as SysML v2/KerML; its content is skipped |
| `W542` | An ingested `allocation` usage's `allocate` endpoint chain was truncated to its deepest resolved prefix because a segment is neither declared on nor inherited (via `typedBy:`/`supertype:`) by the element reached so far (REQ-TRS-SYSMLV2-029) |
| `W543` | Advisory: a `.sysml`/`.kerml` file in a `sysmlSubmodel:` subtree contains parsed constructs with no Syscribe mapping (`actor`, package-level `filter`, a KerML declaration, a `metadata` application whose `about` target does not resolve, a package declared with a qualified name, a `@SyscribeFeature` annotation that becomes no `appliesWhen:` (`@SyscribeFeature with no effect`, REQ-TRS-SYSMLV2-118), an `other package member` such as a package-level `connect`/`ref`/`succession`, an unresolved package-level `satisfy`/`include`, a body member with no target such as a `sub-state member`, `case action member`, `constraint body member`, `reference subsetting`, `allocation end name`, a `require constraint` or `frame` in a requirement body, a `calc action member`, a `bind` or `action body metadata` in an action body, a feature `value expression` that is a bare name or has no text form, an `enumeration literal member` such as a literal's typing or doc, …); raised once per file with per-kind counts, and the constructs are not ingested (REQ-TRS-SYSMLV2-030/-097/-098/-100/-110/-112/-116) |
| `W544` | Advisory: an ingested usage's multiplicity has integer bounds with lower greater than upper, a negative bound, or a non-integer numeric literal bound (REQ-TRS-SYSMLV2-066); name or expression bounds are not evaluated |

## Foreign-format stdio plugins, results plugins and generators (E550–E554, W550–W554, ADR-SYS-PLUGIN-002, ADR-SYS-GEN-001)

| Code | Condition |
|---|---|
| `E550` | A `foreignFormat:` plugin's command was not found (the `[plugins.<alias>]` executable cannot be spawned) |
| `E551` | A package declares `foreignFormat: <alias>` but `.syscribe.toml` has no matching `[plugins.<alias>]` entry |
| `E552` | A plugin's `kind` does not match its use: a `foreignFormat:` package names a `[plugins.<alias>]` entry whose `kind` is not `foreign` (the default), `ingest-results --format plugin:<alias>` / `plugins run` names an entry that is not a results plugin (`kind = "results"`), `generate <alias>` names an entry that is not a generator (`kind = "generator"`), or the `kind` is unknown (REQ-TRS-RESPLUG-001, REQ-TRS-PLUGIN-002) |
| `E553` | A results plugin could not be used by `ingest-results --format plugin:<alias>`: no `[plugins.<alias>]` entry, the report cannot be read, the command was not found, failed to start, timed out (`timeout_ms`), exited non-zero, wrote an invalid envelope or no records, or returned records the record validator rejects. Nothing is written (REQ-TRS-RESPLUG-001) |
| `E554` | A generator could not be used by `generate <alias>`: no `[plugins.<alias>]` entry, the command was not found, failed to start, timed out (`timeout_ms`), exited non-zero or wrote an invalid response; a returned path is absolute, has a `.`/`..`/empty segment or a backslash, is repeated, is the manifest, or leads through a symbolic link; a `sources` entry names no element that was sent; the output directory contains the model; a write is refused (`[agents] protected_paths`); or the manifest cannot be read. Nothing is written (REQ-TRS-PLUGIN-002) |
| `W550` | A plugin process failed to spawn, timed out (`timeout_ms`), exited non-zero, or hit an I/O error; the package contributes no elements |
| `W551` | A plugin's stdout is not a valid `{elements, diagnostics}` envelope, or the plugin reported one or more `diagnostics` in its envelope (relayed, previewed in the message) |
| `W552` | A plugin-emitted element was dropped because its frontmatter is not valid (bad qname or does not deserialize); sibling elements are kept |
| `W553` | A plugin-emitted element was dropped because its `type` is not a recognised element type |
| `W554` | Opt-in (`validate = true` on a `kind = "generator"` `[plugins.<alias>]` entry): a generated file named in the output directory's `.syscribe-generated.json` was edited by hand (content hash) or is missing, a source element changed (suspect projection hash) or no longer exists since generation, or the manifest is missing or unreadable. Read from the manifest alone; the generator is not run; not reported by `validate --config` (REQ-TRS-PLUGIN-003) |

## Imported requirements and overlays (E570–E574, W570–W572, ADR-SYS-OVERLAY-001)

| Code | Condition |
|---|---|
| `E570` | A `type: Overlay` file has no `overlays:` field, or its target matches nothing (matched exactly by stable id, or by qualified name for a package; no trailing-segment matching) — including a requirement pruned from the source. The overlay is not merged |
| `E571` | An overlay's target is not a `Requirement` or `Package` base file in an `importedFrom:` package: a native element (edit it directly), another element type, or a `[repos]` peer element (not supported in phase 1). The overlay is not merged |
| `E572` | An overlay sets a source-owned field (`type`, `id`, `name`, `extRef`, `origin`, `sourceStatus`) or `importedFrom`; that field is ignored and the rest of the overlay is merged |
| `E573` | Two or more overlays name the same target; each names the others and neither is merged |
| `E574` | A base file (an element file in an `importedFrom:` package subtree) carries a local field, judged on the keys written in the file — move it into the element's overlay, or run `import-reqif --adopt <package>` |
| `W570` | Stale overlay: the base (`type`, `id`, `name`, `extRef`, body) changed since the overlay's `baseHash` was recorded; review the local fields, then `overlay accept`. Draft-suppressed on the merged status; an overlay with no `baseHash` is silent; gate with `--deny W570` |
| `W571` | An overlay sits inside an `importedFrom:` subtree, where a re-import could overwrite or delete it |
| `W572` | A malformed `importedFrom:` value (empty or not a string — the field is ignored and the subtree is not imported) or `origin:` block (not a map, an unknown key, a non-string value — the block is ignored) |

## Annotated-source ingestion (E560, E561, W560–W563, ADR-SYS-ANNOTATE-001)

| Code | Condition |
|---|---|
| `E560` | A package declares `annotationFormat:` without a non-empty `marker:` regex and a non-empty `include:` glob list (or the `marker:` regex does not compile); no scanning happens |
| `E561` | A marker comment block is not valid YAML |
| `W560` | A marker block is valid YAML but not a legal element (does not deserialize into the frontmatter schema); the block is skipped |
| `W561` | A marker block has no content, no `type:` (or an unrecognised one), or no identity (`id:` or `name:`); the block is skipped |
| `W562` | `annotationFormat:` is set alongside `foreignFormat:`/`sysmlSubmodel:` on the same package; annotation scanning is skipped for that package |
| `W563` | Informational warning: an annotated element's `implementedBy:` was auto-filled from the marker's own source location (set `implementedBy:` explicitly to silence) |
| `W068` | A redefining feature declares a `multiplicity:` that is not contained in the multiplicity of the feature it redefines (a redefinition may only narrow, SysML v2 §7.3) — checked for element-level `redefines:` and inline `features:` entries (with `redefines:`, or redefining an inherited feature by name, REQ-TRS-FMT-004) whose redefined feature (inherited through `supertype:`/`typedBy:`/`subsets:`, or `Owner::feat`) declares a numeric multiplicity (`N`, `N..M`, `N..*`, `*`, `[N]`); skipped when either side is undeclared or uses a named bound |
| `W069` | A redefining `features:` entry (by name, REQ-TRS-FMT-004, or with `redefines:`) states a type that is neither the redefined feature's type nor a specialization of it; drop the type to inherit it, or name a specialization. Not reported when the relation cannot be determined (an unresolved type, or two library types the tool cannot compare) |
| `W684` | A reference value names an element whose type (a definition is its own type, a usage its effective type) is neither the feature's effective type nor a specialization of it; or a usage (an element or a `features:` entry) is typed by something that neither is nor specialises the type of a feature it `subsets:`. Not reported when the relation cannot be determined. Gate with `--deny W684` (REQ-TRS-USAGE-004) |
| `W685` | Opt-in completeness: a usage marked `isComplete: true`, or beneath a package `_index.md` or a usage marked so (the nearest explicit `isComplete:` wins; a usage element owned by a complete usage is complete unless it says `isComplete: false`), leaves a mandatory feature it inherits open. An attribute inherited through `typedBy:`/`subsets:`/`supertype:` whose effective lower bound is at least 1 (default `1..1`; `isDerived: true` excluded) needs a value: from a redefining entry or usage element, a `value:`/`default:` along the redefinition chain, or the type's `default:`; the inline part/item/port entries of the usage are checked the same way, named by path (`'rx.id'`, GH #614). A mandatory reference (`isReference: true`, `type: Reference`) needs as many distinct targets as its lower bound — `value:`, `references:`, a `subsets:` naming a usage outside the owner's features, or a value/default inherited along the chain — listed as `'supply' of 'Pump' (reference: 0 of 1 targets)`. A mandatory part, item or port needs usages whose effective lower bounds add up to its lower bound — a child element or entry that `subsets:` or `redefines:` it or is named after it, or one inherited through the usage's own `subsets:` — listed as `'filter' of 'Pump' (1..2: 0 usages)`; a feature the definition fixes (`n..n`, a type with nothing left to set) needs none, and a usage stating only a type counts for nothing and is named with the `subsets: [<feature>]` line that would make it count (GH #627). One warning per usage; `crosses:` and `isDerived: true` features are exempt; gate with `--deny W685` (REQ-TRS-USAGE-009..012) |
| `W686` | More usages for a feature than its multiplicity allows: the effective lower bounds of the usages that count for a part, item or port feature (a child element or `features:` entry that `subsets:` or `redefines:` it or is named after it; one with no `multiplicity:` of its own takes the feature's, SysML v2 §7.6.3) add up to more than its finite upper bound, or a reference's declarations name more distinct targets than its upper bound. Reported with or without `isComplete`; the message lists the counted usages and suggests `multiplicity: "1"` for those that state none. A usage subsetting another counted usage is not counted again; in the base model a usage gated by `appliesWhen:` is not counted (`--config`/`--all-configs` count each product exactly). Not repeated where `W068` or `E686` already reports the count. Subsetting usages may share values in SysML v2, hence a warning; gate with `--deny W686` (REQ-TRS-USAGE-013, -014, GH #627) |
| `W066` | A `features:` entry's `type:` names something other than a usage kind (`Part`, `Port`, `Attribute`, `Item`, `Action`, …): `type:` is the usage kind only, so write `typedBy: <it>`. The entry is still read as typed by it (REQ-TRS-FMT-005) |
| `W934` | A malformed `[audit]` entry in `.syscribe.toml` (unknown key, a `fail_on` entry that is not a finding code, a `fail_on_asil` level outside A–D); the entry is ignored and the default policy kept (GH #216) |
| `W933` | in an executable state machine, a `guard:` or `when:` that is not in the expression language or uses a bare name that is not a declared variable (GH #277) |
| `W935` | in an executable `ActionDef`, a succession guard or `condition:` that is not in the expression language, or that uses a bare name which is not a parameter, a variable, an `as` binding or a sub-action (GH #276) |
| `W936` | traffic along a composite connection that the other end does not handle (a plain `accept: X` handles X from a part's only in port; with several in ports it must name one with `via:`): an event sent via a port that the connected part never accepts, or accepted but never sent (draft-suppressed; GH #297) |
| `W938` | a sub-action of an `ActionDef` (or of a case, analysis, verification or use case, GH #581) carries a key its kind does not define (it is ignored), or a `SendAction`/`AcceptAction` has a `payload:` that is not a type name; a payload's field values are bound with `parameters: [{name, value}]` (GH #508); `timeout:` on a `SendAction`/`PerformAction` without `operation:` is ignored too (PI-SEQ-365#Q2) |
| `W640` | A `[cyber]` entry in `.syscribe.toml` is malformed (unknown key, bad `method`, unknown impact/feasibility/vector key, non-integer points, non-increasing attack-potential thresholds, bad `CALn`/level/value); that entry is ignored and the default applies |
| `W641` | A `ThreatScenario`/`AttackStep` supplies some but not all five attack-potential factors (`elapsedTime`, `expertise`, `knowledge`, `windowOfOpportunity`, `equipment`); the partial set is ignored |
| `W642` | A `ThreatScenario`/`AttackStep` declares an `attackFeasibility` that differs from the one its attack-potential factors compute to; the declared value is used |
| `E640` | A per-category impact rating (`safetyImpact`, `financialImpact`, `operationalImpact`, `privacyImpact`) on a `DamageScenario` is not one of `severe · major · moderate · negligible` |
| `E641` | An attack-potential factor value is neither a known label of its (configurable) table nor a non-negative integer |
| `E960` | A typed security field has the wrong YAML shape — `securityProperty` / `derivedFromCybersecurityGoal` is neither a string nor a list of strings (a mapping, number, ...); the message names the field (previously a misleading E002 "not valid YAML"). Both fields now accept a string or a list |
| `E961` | A `TARASheet` section-table row (`assetTable`/`damageTable`/`threatTable`/`goalTable`/`controlTable`) is not a mapping or has no `id:` — it is silently dropped from validation and the risk views (mirrors FMEA `E923`) |
| `E962` | A `TARASheet` row has an unknown key or does not deserialize as an element — the field would be silently ignored (mirrors FMEA `E922`) |
| `E963` | `Asset.assetOwner` does not resolve to a model element |
| `E964` | `Asset.relatedSafetyGoal` does not resolve, or resolves to something other than a `SafetyGoal` |
| `E965` | Cycle (including a gate listing itself) in an attack tree's `AttackTreeGate.inputs` — the feasibility roll-up is undefined |
| `E967` | `VulnerabilityReport.threatScenarios` does not resolve to a `ThreatScenario` |
| `E966` | the FMU named by `fmu:` cannot be used (needs the `fmi` feature): the file is missing, remote or not an FMU, does not support Co-Simulation, its `fmiVersion` differs from its modelDescription.xml, or its hash differs from `sha256` (GH #291) |
| `W960` | Non-draft `ThreatScenario` whose risk cannot be determined (no resolvable `damageScenarios`, no linked `damageSeverity`, or no `attackFeasibility`) — `cyber-risk` reports risk=unknown |
| `W961` | Non-draft `DamageScenario` listed in no `ThreatScenario.damageScenarios` (orphan; contributes to no risk) |
| `W962` | Non-draft `DamageScenario` with no `assets` (ISO/SAE 21434 §15.3) |
| `W963` | `ThreatScenario` with `riskTreatment: reduce` that no `CybersecurityGoal.threatScenarios` lists — the reduction is realised by no goal/control |
| `W964` | `ThreatScenario` with `riskTreatment: retain` on a computed high/critical risk and no `residualRisk` rationale |
| `W965` | `ThreatScenario` declares `residualRisk` but no `riskTreatment` |
| `W966` | An attack tree has more than one root node (no single top gate/step) — its feasibility is not computed |
| `W967` | An `AttackStep` has no `attackFeasibility` — the tree cannot be rolled up and `W035` is silently skipped |
| `W968` | An `AttackTreeGate` lists the same input more than once |
| `W969` | Non-draft `SecurityControl` with no `implementsGoals` |
| `W970` | Non-draft `CybersecurityGoal` with no `threatScenarios` |
| `W971` | A `PartDef`/`Part` belongs to more than one `Zone` (`Zone.members` / `inZone`) |
| `W972` | A `Conduit` has `fromZone` and `toZone` naming the same zone |
| `W973` | An `approved` `Zone` or `Conduit` declares no `achievedSL` |
| `W974` | `VulnerabilityReport.cveId` is not of the form `CVE-YYYY-NNNN...` |
| `W975` | `VulnerabilityReport.status` is not in the documented vocabulary (`draft`, `open`, `triaged`, `investigating`, `in_progress`, `mitigated`, `resolved`, `fixed`, `accepted`, `wont_fix`, `closed`, `not_affected`, `false_positive`, `deprecated`) |
| `W976` | `VulnerabilityReport` is `mitigated`/`resolved`/`fixed`/`closed` but names neither `mitigatedBy` nor `fixedIn` |
| `W977` | `VulnerabilityReport` is `accepted`/`wont_fix` with no `rationale:` (frontmatter or a Rationale section) |
| `W978` | `VulnerabilityReport.cvssVector` is not a CVSS vector string, `cvssSeverity` is not `none`/`low`/`medium`/`high`/`critical`, or it disagrees with the bucket of `cvssScore` (0 none, <4 low, <7 medium, <9 high, else critical) |
| `W979` | Unresolved `VulnerabilityReport` (open/triaged/investigating/in_progress) with `cvssScore >= 7.0` and no `threatScenarios` link |
