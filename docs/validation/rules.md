# Rule Reference

`VALIDATION · RULES`

Warnings are advisory by default (exit `0`). Promote them to CI gate failures (exit `2`) with `validate --deny <CODES>` / `--max-warnings <N>` / `--warnings-as-errors`, or with a named, SIL/ASIL-scopable `validate --profile <name>` policy declared in `.syscribe.toml` — see [CI severity gating](../cli/index.md#ci-severity-gating). Errors always exit `1`.

This page groups every finding code by feature area, with context. The same codes, one row each, are the machine-readable catalogue printed by `syscribe spec validation` (source: `prompts/spec/validation.md`, also returned by the MCP `explain_finding` tool). A test (`crates/syscribe/tests/validation_docs_catalogue.rs`) fails the build if a code the tool can emit is missing here or in that catalogue, or if a row's stated severity contradicts its prefix (`E` = error, `W` = warning, `I` = informational).

## Parse-time errors (E000–E027)

| Code | Element | Condition |
|---|---|---|
| <a id="e000"></a>E000 | — | Internal fallback code: a finding raised by a walker post-processing pass (derive, SysML v2 ingestion, `featureTree:` explosion, stdio plugins, annotated source, overlays) whose code the validator's mapping does not recognise. Every code those passes currently emit (`E504`–`E506`, `W540`–`W542`, `E231`–`E233`, `W048`, `E550`/`E551`, `W550`–`W553`, `E560`/`E561`, `W560`–`W563`, `E570`–`E574`, `W570`–`W572`) is mapped, so `E000` indicates an internal defect and should not appear in a healthy model |
| <a id="e001"></a>E001 | Any | File does not begin with `---` (missing frontmatter delimiter) |
| <a id="e002"></a>E002 | Any | Frontmatter is not valid YAML 1.2 (parse error) |
| <a id="e003"></a>E003 | — | **RETIRED.** Never emitted — there is no strict mode. An unrecognised top-level frontmatter key is the warning `W047`. |
| <a id="e004"></a>E004 | TestCase | `id`, `name`, `status`, or `testLevel` absent |
| <a id="e005"></a>E005 | Any | `type:` value is present but is not in the element type inventory (unrecognised type) nor declared in `[types]` of `.syscribe.toml`; the message lists the declared types (ADR-SYS-USERTYPE-001) |
| E004 | Requirement | `name` or `status` absent on native Requirement |
| <a id="e006"></a>E006 | Requirement | `id` present but matches neither the built-in `REQ-*` pattern nor any prefix configured for `Requirement` in `[ids.prefixes]` (see W046) |
| E006 | TestCase | `id` present but matches neither the built-in `TC-*` pattern nor any prefix configured for `TestCase` in `[ids.prefixes]` |
| <a id="e007"></a>E007 | Requirement | `status` is not one of `draft · review · approved · implemented · verified` |
| E007 | TestCase | `status` is not one of `draft · review · approved · active · retired` |
| E007 | FeatureDef | `status` is not one of `proposed · active · deprecated · retired` (absent means `active`; also on a `featureTree:` entry, ADR-SYS-FEATLIFE-001) |
| <a id="e008"></a>E008 | TestCase | `testLevel` is not one of `L1 · L2 · L3 · L4 · L5` |
| <a id="e009"></a>E009 | Any | `silLevel` is not in range 1–4 |
| <a id="e010"></a>E010 | Any | `asilLevel` is not one of `QM · A · B · C · D` (or notation `B(D)`); the message lists the valid values |
| <a id="e011"></a>E011 | TestCase | Body has no ` ```gherkin ` fenced block |
| <a id="e012"></a>E012 | Requirement | Normative text (before first `##`) is empty |
| <a id="e013"></a>E013 | TestCase | both `verifies:` and `verifiesElement:` are absent or empty |
| <a id="e014"></a>E014 | TestCase | `Scenario Outline:` block has no `Examples:` table |
| <a id="e015"></a>E015 | TestCase | First ` ```gherkin ` block has no `Feature:` line |
| <a id="e019"></a>E019 | Any | `dalLevel` is not one of `A · B · C · D · E` (DO-178C) |
| <a id="e020"></a>E020 | Any | `verificationMethod` is not one of `test · inspection · analysis · demonstration` |
| <a id="e021"></a>E021 | Any | `coverageTarget` is not one of `statement · branch · MCDC` |
| <a id="e022"></a>E022 | Any | `requirementKind` is not one of `stakeholder · system · software · hardware · process · regulatory · deliverable` |
| <a id="e023"></a>E023 | Any (stable id) | The numeric suffix is longer than the configured maximum (`[ids] max_digits` in `.syscribe.toml`, default 8; minimum 3 enforced by E006). Applies identically to ids under a configured additional prefix (see W046) |
| <a id="e024"></a>E024 | — | **RETIRED.** Formerly flagged a `name:` field on an id-identified type. `name` is now the single, required label on every element, so this code is **no longer emitted** — a `Requirement` carrying `id` + `name` validates clean. |
| <a id="e025"></a>E025 | Any element | The removed `title:` field is declared on an element (id-identified or name-identified alike) — the `title` field is removed; rename it to `name`. (A `FeatureDef` carries `name` as its label and a mandatory `FEAT-*` `id` — see `E201` — the `id` and label axes are independent.) |
| <a id="e026"></a>E026 | Locale variant | A §3.10 locale documentation variant (a file with `locale:` and `qualifiedName:`) names a `qualifiedName:` that resolves to no element — its documentation cannot be attached, so the file is kept as its own element (§3.10) |
| <a id="e027"></a>E027 | `about:` comment | A §3.10 `about:` comment names an entry that resolves to no element (by qualified name or stable id) — the comment cannot be attached to it; the other entries still attach, and when none resolves the file is kept as its own element (§3.10) |

## Parse-time and source-drift warnings (W001–W010, I010, I012)

| Code | Condition |
|---|---|
| <a id="w001"></a>W001 | Requirement normative text contains no `shall` |
| <a id="w004"></a>W004 | A local `sourceFile:` path does not exist on disk. For a `TestCase`, emitted only when `status: active` (a planned TestCase reports `I010`; a `retired` one is silent); remote URIs are not checked unless `validate --fetch-remote` runs a configured download hook |
| <a id="w006"></a>W006 | Both `silLevel` (IEC 61508) and `asilLevel` (ISO 26262) are set on the same element — incompatible standards; use only one |
| <a id="w007"></a>W007 | Type definition (e.g. `PartDef`) is never referenced as a supertype or type (an operation's parameter type, `returnType` or `errors` entry counts as a reference) |
| <a id="w008"></a>W008 | Element has no `type:` field — will be ignored by most commands |
| <a id="w009"></a>W009 | A TestCase `testFunctions[].function` is not found in its `sourceFile` (live source-drift; a planned/draft TestCase reports the informational `I010` instead) |
| <a id="w010"></a>W010 | An `active` TestCase's `testFunctions[].function` last failed, was ignored/skipped, was flaky (passed only after a retry), or was absent in the ingested test results (`ingest-results` sidecar or `validate --results`). Inert unless results have been ingested; gate with `--deny W010`. (The product-line unbound-required-parameter warning is `W017`.) |
| <a id="i010"></a>I010 | Informational: a **planned** `TestCase` (`status: draft`/`review`/`approved`) has a `sourceFile:` or `testFunctions[].function` that is not present yet — the planned-verification counterpart of `W004`/`W009`. Never affects the exit status unless selected with `--deny I010` |
| <a id="i750"></a>I750 | Informational (`validate --config`): an element is variant-retained — the staged Configuration's projection keeps it because its `appliesWhen:` depends on a feature still open at that stage; also listed by `residual` (§9.8). Never affects the exit status |
| <a id="i012"></a>I012 | Info | a reservation made by `next-id --reserve` (GH #432) is older than `[ids] reservation_ttl` (default 24 h) and no element has its id; the next `next-id` frees it, or `next-id --release <id>`. Reported on the reservation store file |
| <a id="i011"></a>I011 | Info | plant fields (`fmu:`, `plants:`, `plantStep:`, `plantConnections:`) are present but this build has no FMI support, so they are not checked (rebuild with `cargo build --features fmi`) |
| <a id="i910"></a>I910 | Info | (`validate --hints` only) a `PlanningItem` has `claimedBy` without `claimedAt` — `claim` always writes both, so the claim was hand-edited; use `claim <id> --by <agent>` / `release <id>` |
| <a id="i911"></a>I911 | Info | (`validate --hints` only) the same `evidence:` entry (same `ref:` or `path:`) is listed more than once |
| <a id="i912"></a>I912 | Info | (`validate --hints` only) `status` is outside the type's vocabulary; names the nearest valid value and the `set <id> status=<value>` command that applies it |
| <a id="i913"></a>I913 | Info | (`validate --hints` only) a `PlanningItem` body has a *Questions* heading while `questions:` is empty — record each with `set <id> question.add text=…`. |
| <a id="i914"></a>I914 | Info | (`validate --hints` only) a `PlanningItem` body has an *Acceptance criteria* or *Definition of done* heading, or a task-list line (`- [ ]`), while `acceptance:` is empty — record each with `set <id> acceptance.add text=…` (GH #624). |

## Cross-reference errors (E101–E106, E110–E128)

| Code | Condition |
|---|---|
| <a id="e101"></a>E101 | Duplicate `id` across two elements |
| <a id="e102"></a>E102 | `verifies:` entry does not resolve |
| <a id="e103"></a>E103 | `derivedFrom:` entry does not resolve |
| <a id="e104"></a>E104 | `verifies:` resolves to an element that is not a native Requirement. Widened (`Resolver::is_verify_target`) to also accept an element of a fixed requirement/architecture-shaped kind — `PartDef`/`Part`, `AttributeDef`/`Attribute`, `PortDef`/`Port`, `ConnectionDef`/`Connection`, `InterfaceDef`/`Interface`, `ItemDef`/`Item`, `Allocation`, `RequirementDef`/`Requirement` — **only** when it was actually synthesized by native SysML v2 submodel ingestion, a stdio foreign-format plugin, or annotated-source ingestion, never a hand-authored element of the same kind. A user link type that `extends = "verifies"` may list `E104` in `relax` to waive it for its own entries |
| <a id="e105"></a>E105 | `derivedFrom:` target is not a native Requirement |
| <a id="e106"></a>E106 | `testFunctions[].scenario` name not found in Gherkin blocks |
| <a id="e110"></a>E110 | `supertype:` entry does not resolve |
| <a id="e111"></a>E111 | `typedBy:` entry does not resolve — on the element, or on an inline `features:` entry (the message names the feature) |
| <a id="e112"></a>E112 | `subsets:`, `references:` or `crosses:` entry does not resolve |
| <a id="e113"></a>E113 | `redefines:` entry does not resolve, or names no feature the owner inherits through `supertype:`/`typedBy:`/`subsets:` (never the redefining feature itself or another feature of its owner; GH #598). The message lists the features it may name, closest to the written name first, at most eight |
| <a id="e114"></a>E114 | `satisfies:` entry does not resolve |
| <a id="e115"></a>E115 | A behavior-field reference does not resolve: sub-action or parameter `typedBy`, `payload`, `includes`, `extends[].target`, `subject`, `result`, `returnType` |
| <a id="e116"></a>E116 | A succession, binding or flow endpoint (`after`/`before`/`left`/`right`/`from`/`to`) names no sub-action, control node or parameter of the element (first segment of a feature chain is checked; `start`, `done` and a child element of the action or case are valid endpoints) |
| <a id="e117"></a>E117 | A behavior field is outside its closed vocabulary: sub-action or control-node `kind`, `loopKind` (`while`/`until`/`for`/`loop`), parameter `direction`; or a `loopKind: loop` sub-action carries a `condition:` (GH #580) |
| <a id="e118"></a>E118 | `multiplicity:` is malformed (not `N`, `N..M`, `N..*`, `*` or names) or its lower bound exceeds its upper bound — on an element or an inline `features:` entry |
| <a id="e119"></a>E119 | `visibility:` is not `public`, `protected` or `private` |
| <a id="e120"></a>E120 | `supertype:` is declared on a usage (`Part`, `Port`, `Attribute`, …) — type it with `typedBy:` and specialize with `subsets:` |
| <a id="e121"></a>E121 | `isVariant: true` on an element that is neither a member of an `isVariation: true` element nor names one in `variantOf:`. Checked on every origin: Markdown, stdio plugin, annotated source and `.sysml` submodel (GH #599, `ADR-SYS-USAGE-001` owner decision 6) |
| <a id="e122"></a>E122 | An `EnumerationDef` has no `values:`, or specializes another `EnumerationDef`. Checked on every origin, like `E121` |
| <a id="e123"></a>E123 | A usage is typed by a definition of the wrong kind (`Part` by a `PortDef`, `Port` by a `PartDef`, an `Attribute` by an `ItemDef`, …; an `Attribute` with `isReference: true`, a kindless `ref`, may be typed by any definition; the message names the fix, see §8.3.0a), or `conjugates:` is not a `PortDef` naming a `PortDef` |
| <a id="e124"></a>E124 | A value `Enum::literal` names a literal the `EnumerationDef` does not declare |
| <a id="e125"></a>E125 | An `InterfaceDef` or `ConnectionDef` declares `ends:` with fewer than two entries |
| <a id="e126"></a>E126 | An `imports:` target, `aliases:` `for:` target or `dependsOn:` entry does not resolve (a library package or a name in a loaded peer repo is accepted) |
| <a id="e127"></a>E127 | A `connections:` endpoint feature chain whose first segment is not a member of the element it is looked up in (the chain is followed through `typedBy:`/`supertype:`, into a `[repos]` peer element's members when the type resolves only in a peer — REQ-TRS-REPO-002; an untyped, library or unresolved type ends the walk). Never `E512`, even with `[repos]` configured |
| <a id="e128"></a>E128 | A send/accept `via:`/`to:` chain (a `SendAction`/`AcceptAction` sub-action, or a state transition's `accept: {via:}`) whose first segment names no port, part, element or inline feature anywhere in the model; `flowConnections:` `from`/`to` and `successionConnections:` `after`/`before` endpoints on a structural element are walked like `connections:` endpoints (`E127`/`W056`) |
| <a id="e129"></a>E129 | A `TestCase`'s `verifiesElement:` entry resolves to something other than a `PartDef`, `InterfaceDef`, `ActionDef` or `StateDef` (an unresolved entry is `E102`; REQ-TRS-TCELEM-001) |

`E110`–`E114` (REQ-TRS-XREF-007) use the §11.5 resolution order: id / qualified name / name,
then the referencing element's enclosing-package scope chain, a `./` sibling, `imports:` and
`aliases:` of the element or any enclosing package, and an inline (non-file) feature of a
resolvable owner — `Owner::feature`, or a bare `feature` of the element's owner, including one
inherited through `supertype:`/`typedBy:`. Standard-library references are never flagged: the
built-in `ScalarValues`/`Base` packages (an unknown member is `W043`), the curated ISQ/SI names,
any reference into a SysML v2 library package (`ISQ::…`, `Parts::Part::…`, `Links::…`) whose
top-level name the model does not declare itself, and the bare library root types (`Link`,
`Part`, `Real`, …). SysML v2-, plugin- and annotation-synthesized elements resolve like any
other — including an ingested SysML v2 `allocation` usage's `typedBy:`, now that ingestion maps
`allocation def` to `AllocationDef` (GH #142; the former exemption is gone). With `[repos]` configured an unresolved reference is `E512` instead (never both). Like
`E102`–`E106`, they take the model-root-name hint and are suppressed under `--config`.

## Coverage warnings (W002–W005)

| Code | Condition |
|---|---|
| <a id="w002"></a>W002 | **Leaf** Requirement (no `derivedChildren`) at `approved` or `implemented` has no active TestCase in `verifiedBy`. A parent is verified by decomposition and is exempt (its integration-level check is `W305`) |
| <a id="w003"></a>W003 | Requirement at `verified` has no active TestCase covering it |
| <a id="w005"></a>W005 | Requirement has no upstream link (`derivedFrom`, `derivedFromSafetyGoal` or `derivedFromCybersecurityGoal`) and no `derivedChildren` — possible orphan |

## Cycle detection errors (E016–E018, E107)

| Code | Condition |
|---|---|
| <a id="e016"></a>E016 | Cycle detected in `supertype:` graph |
| <a id="e017"></a>E017 | Cycle detected in `derivedFrom:` graph (a `Configuration`'s inheritance cycle is `E236` instead) |
| <a id="e018"></a>E018 | Cycle detected in `subsets:` graph |
| <a id="e107"></a>E107 | Cycle detected in `typedBy:` graph — **including a self-reference** (a usage typed by itself). Structural cycle error, not a name-resolution error, so it is **not** suppressed under `--config`. |

## PLE errors (E200–E209)

> The parameter-binding rules below (`E203`–`E206`, `E222`, `W017`) are enforced by **both** `validate` and `feature-check`, so a product line checked holistically also gets range/binding enforcement (GH #14).

| Code | Condition |
|---|---|
| <a id="e200"></a>E200 | Configuration `id` does not match `CONF-*` pattern |
| <a id="e201"></a>E201 | Configuration missing `id`, `name`, `status`, or `featureModel`; **or** a `FeatureDef` missing its mandatory `FEAT-*` `id` |
| <a id="e203"></a>E203 | `parameterBindings` binds a parameter of a feature that is not selected. A staged Configuration may bind one of a feature that is still `undecided` — no Configuration of its chain names it and a later stage can still select it (GH #592, `REQ-TRS-GENVAR-005`); `E203` stays for a deselected feature and every unstaged Configuration |
| <a id="e204"></a>E204 | `parameterBindings` binds a fixed parameter (`isFixed`/`value`/`derivedFrom`) |
| <a id="e205"></a>E205 | A bound parameter value is outside the parameter's `range:` |
| <a id="e206"></a>E206 | A bound parameter value is not in the parameter's `enumValues:` |
| <a id="e215"></a>E215 | A `Configuration`'s `derivedFrom:` base (§9.8 inheritance) is not `approved` or `released` |
| <a id="e209"></a>E209 | `appliesWhen:` is malformed, or an operand does not resolve to a FeatureDef. `appliesWhen:` accepts a bare QName, a list (AND), or a boolean expression (`and`/`or`/`not`/parentheses); every operand is checked. The message names the form the field accepts and, when one is close, the feature it most likely meant (GH #325). The `appliesWhen:` of an inline `features:` entry (nested ones included) or connection entry is checked the same way, the message naming the entry by its path (`outer.inner`, `connections[0]`); `E228` does not apply to entries (§9.10, GH #601). Also on a `subStates:` or `transitions:` entry of a state machine, naming the sub-state by its path or the transition by its endpoints and position (REQ-TRS-SMVAR-002) |
| <a id="e222"></a>E222 | A `parameterBindings` key does not resolve to a declared `FeatureDef` parameter (bad path — including the legacy all-`::` member form `Features::Feature::param`, which must be the dotted `Features::Feature.param` — unknown feature, or undeclared parameter). The message names the form the field accepts and, when one is close, the feature it most likely meant (GH #325). |
| <a id="e230"></a>E230 | A `FeatureDef` or parameter declares a `bindingTime:`/`latestBindingTime:` value, or a design element a `realisedAt:` value, that is not a stage of the effective vocabulary — `compile`/`load`/`runtime` plus any declared in `[bindingTimes]` (§9.7) |
| <a id="e231"></a>E231 | (single-file feature model, REQ-TRS-FM-005) A `type: FeatureModel` sheet's `featureTree:` entry is not a mapping, has no `name:`, or its dot-separated path has an empty segment (leading, trailing, or doubled `.`) — the entry is dropped |
| <a id="e232"></a>E232 | (single-file feature model) Two `featureTree:` entries — within one sheet or across sheets in the same model — resolve to the same qualified name |
| <a id="e233"></a>E233 | (single-file feature model) A `crossTreeConstraints:` entry is malformed (not a mapping, no `feature:`, or a reference with an empty path segment), or its `feature:` does not resolve to a `FeatureDef` synthesized from that same sheet's own `featureTree:` |
| <a id="e240"></a>E240 | A `{{Feature.param}}` placeholder is used but the model has no `FeatureDef` or no `Configuration` |
| <a id="e241"></a>E241 | A placeholder names no `FeatureDef`, the feature declares no such parameter, or a feature-shaped `{{…}}` does not parse as `{{<feature>.<param>}}` (e.g. `{{Features::Mppt.GlobalScan.scanPeriodS}}`). The message names the form the field accepts and, when one is close, the feature it most likely meant (GH #325). |
| <a id="e242"></a>E242 | A placeholder's element is active in a `Configuration` that does not select the parameter's feature (gate it with `appliesWhen`). For a value bound to a parameter (below), the entry's own `appliesWhen:` and its enclosing entries' count too; a staged `Configuration` that leaves the feature undecided is named as such, with its stage and the window in which a later stage can still deselect it (GH #612) |
| <a id="e243"></a>E243 | A placeholder has no binding, fixed value or default in a configuration where the element is active, and the element is approved/implemented/verified — not where the parameter is still open at a staged `Configuration`'s stage (its window reaches a later stage or contains `runtime`; GH #612, as `W017`); a required parameter whose window closed without a value still is |
| <a id="e247"></a>E247 | A placeholder in a typed field (`failureRate`, `diagnosticCoverage`, `latentDiagnosticCoverage`, `silLevel`, `asilLevel`, `calLevel`) resolves, in a configuration where the element is active, to a value the field does not accept; or a value bound to a parameter is outside the parameter's `range:`/`enumValues:` in a configuration where it is active |
| <a id="e252"></a>E252 | A stored `Configuration` makes two entries of an **alternative group** active — same-name entries of one `features:` list (each nesting level on its own) of which at least one carries `appliesWhen:`. The message names the Configuration, the attribute path and both conditions; readers would take the first. Also raised by `validate --config` for that Configuration; an entry a staged Configuration leaves undecided is not a clash (GH #601, `ADR-SYS-VARVAL-001`) |
| <a id="e254"></a>E254 | A value bound to a feature parameter (`value: "{{Features::F.p}}"` on a `features:` entry, an `Attribute`'s `value:`, an `AttributeDef`'s `default:`) has a `unit:` that differs from the parameter's `unit:` (`SI::` ignored). Omit `unit:` to take the parameter's; when the parameter declares no unit, the entry's `unit:` is accepted (GH #601) |
| <a id="e248"></a>E248 | A `derivedFrom: <expression>` parameter whose expression does not parse, or fails (a circular reference across features, a dimension or domain error, a derived `buildVar` that cannot be computed) for a `Configuration` that selects its feature and gives every input a value (§9.7; `validate`, `feature-check`, `build-config`) |
| <a id="e249"></a>E249 | A derived parameter value outside its `range:`, or not a whole number for an `Integer` parameter, in a `Configuration` that selects its feature (§9.7; `validate`, `feature-check`) |
| <a id="e256"></a>E256 | (`validate`) A parameter entry's `drives:` is not a string or a list of strings, an entry is not a dotted `<FeatureDef>.<param>` reference (the `FeatureDef` by qualified name or `FEAT-*` id), or it names no declared parameter of a `FeatureDef` of the same model. A `drives:` stays within one model: a lower tier's parameter is set with `parameterBindings:`, and the message says so (`ADR-SYS-HPLE-002`, `REQ-TRS-HPLE-008`) |
| <a id="e257"></a>E257 | (`validate`) A `drives:` edge conflicts: a driven parameter with more than one distinct driver (`drives:` and `bindTo:` counted together; a `bindTo:` and a `drives:` stating the same edge count once), a driven parameter that is fixed (`isFixed: true`, `value:`) or derived (`derivedFrom:`), a parameter that drives itself, or a cycle of `drives:` edges (the message names every parameter on it) |
| <a id="e250"></a>E250 | A `parameterConstraints` expression has no truth value although every parameter it reads has one (an unsupported construct, a type or domain error) — a gate that cannot pass or fail is an error, never silent (`validate`, `feature-check`) |
| <a id="e234"></a>E234 | (Configuration inheritance, §9.8) A `Configuration`'s `derivedFrom:` base does not resolve to any element of the model (the base must be local) |
| <a id="e235"></a>E235 | (Configuration inheritance) A `Configuration`'s `derivedFrom:` base is not a `Configuration` |
| <a id="e236"></a>E236 | (Configuration inheritance) A `Configuration` is on a `derivedFrom:` cycle — reported on each member; none inherits |
| <a id="e237"></a>E237 | (Configuration inheritance) A `Configuration`'s `derivedFrom:` names more than one base |
| <a id="e245"></a>E245 | (Configuration inheritance) A `Configuration`'s `overrides:` is not a list of strings, or, in a model with a feature model, an entry names no `FeatureDef` or declared parameter. A key reached only through `subConfigurations:` is not part of the `derivedFrom:` chain and cannot be listed (GH #626) |
| <a id="e238"></a>E238 | (`validate`) a `Configuration` names an **abstract** feature in `features:`, selected or not. An abstract feature is not a choice: it follows from the concrete features, so remove the entry (the configurator's Save omits abstract features) |
| <a id="e239"></a>E239 | A `Configuration`'s `features:` key does not resolve to a `FeatureDef` (it would select nothing). The message names the form the field accepts and, when one is close, the feature it most likely meant (GH #325). |

## PLE warnings (W015–W017)

The variability dimension is **opt-in**: it is dormant — and these checks do not fire — unless the model has at least one `FeatureDef` and something linking to it (a `Configuration`, or any element/`TestCase` with `appliesWhen:`).

| Code | Condition |
|---|---|
| <a id="w015"></a>W015 | A requirement is **active** in a `Configuration` (its `appliesWhen:` holds for that configuration's selections) but no non-draft `TestCase` that runs in that `Configuration` verifies it. Draft requirements and draft tests are suppressed. Gate it in CI with `--deny W015`. Reported **once per requirement**, listing every configuration where it is uncovered. For a parent requirement the message adds whether its leaves below are all verified there (it is then covered through its children only and still needs a direct test), not (some live leaf has no covering test there), or whether no live leaf is active there at all.  |
| <a id="w016"></a>W016 | A `Configuration` parsed **zero** feature selections while a feature model exists — e.g. it used a legacy/unrecognized `selections:` key instead of the `features:` map (§9.8). Without this warning the block is silently ignored and every cell in `matrix` comes back N/A. Not emitted when no `FeatureDef` is present. |
| <a id="w017"></a>W017 | A selected feature declares a required parameter (`isRequired: true`, not fixed, no `default:`) that the `Configuration` does not bind. (`W010` is test-result ingestion.) **Suppressed** for a parameter whose `bindingTime: runtime` — the running system supplies its value. |
| <a id="w245"></a>W245 | As `E243`, for a draft or review element |
| <a id="w246"></a>W246 | A placeholder's parameter is bound by the running system (its window contains `runtime`) and a `Configuration` that activates the placeholder gives it no initial value where only `runtime` is left: unstaged, its window starts at `runtime`; staged, no stage before `runtime` follows its own. Silent where a `runtime`-stage Configuration binds it, and for a Configuration a staged one derives from (GH #612). Names the Configurations |
| <a id="w252"></a>W252 | Two or more entries of one `features:` list share a `name:` and none carries `appliesWhen:` — a plain duplicate; readers take the first. Rename one, or make them alternatives with exclusive `appliesWhen:` conditions (then `E252`/`W253` check them). A feature of the same name inherited through `supertype:`/`typedBy:` is a redefinition, not a duplicate (GH #601) |
| <a id="w248"></a>W248 | A feature parameter used in a state-machine expression has no `value:` or `default:`, so `validate` checks those expressions in the base model with a stand-in of the parameter's type; one finding per parameter, on its FeatureDef, naming the machines, and the TestCases whose executable scenario steps use it (GH #609) (not for a `runtime`, derived or driven parameter, nor in the `--config` lens, where `W017` covers it). `validate --config` checks them at the bound value |
| <a id="w255"></a>W255 | Opt-in (`[variability] interaction_coverage = <t>`, t = 1–3): the complete Configurations that are neither `draft` nor `retired` leave valid t-tuples of feature decisions (combinations of `t` features each selected or not that some valid product contains) uncovered. One finding per model, with the counts and the first 5 uncovered tuples. `syscribe sample --t <t>` proposes valid Configurations that cover them; proposals written by `sample --write` are `draft` and count once approved. Gate with `--deny W255` (`ADR-SYS-SAMPLE-001`) |
| <a id="w256"></a>W256 | A parameter entry uses the deprecated `bindTo:`. It still takes effect; the message gives the `drives:` entry to write on the driver instead (`drives: [<feature>.<param>]` on the named parameter), since every variability link points from the user to the used (`ADR-SYS-HPLE-002`). Gate with `--deny W256` |
| <a id="w027"></a>W027 | A `Configuration` binds a parameter whose `bindingTime: runtime` (resolved by the running system, not at configuration time). Gate with `--deny W027`. |

A `TestCase` *runs in* a `Configuration` iff its `appliesWhen:` is satisfied by that configuration's `features:` selections; a `TestCase` with no `appliesWhen:` runs in every configuration. The same relationship powers `syscribe matrix`.

## Configuration validity (`validate` and `feature-check`)

Every `Configuration` is a bill-of-features and is checked against the constraints of its feature model by both `validate` and `feature-check` (`ADR-SYS-CFGVAL-001`). The check evaluates the Configuration's effective selection (inherited, own and derived abstract values) directly, without the solver. It is three-valued: a `draft` Configuration leaves every feature it does not name open, and a staged Configuration leaves open the features whose binding window reaches a later stage and that no Configuration of its chain decided (the same open set `--config` projection uses). An open feature is unknown, and a constraint is reported only when no value of its open features satisfies it. Every other absent feature counts as not selected. A Configuration with `W016` (no selection) gets none of these. A violation a Configuration inherits through `derivedFrom:` is reported on it too, naming the ancestor (`inherited from …`). `validate --config <C>` reports `C`'s findings and `validate --all-configs` counts them in `C`'s row. `E518` names the code it finds on a `subConfigurations:` target. The codes do not block a guarded write; the write's validation delta lists them.

| Code | Condition |
|---|---|
| <a id="e216"></a>E216 | A **mandatory** feature (`mandatory: true`, or legacy `groupKind: mandatory`) is set to `false` (own or inherited) although its parent is selected, or a mandatory top-level feature is set to `false`. An unnamed mandatory feature follows its parent in the effective selection and is not reported (`ADR-SYS-CFGVAL-002`) |
| <a id="e217"></a>E217 | A selected **`alternative`** group has a number of selected children outside its cardinality (default exactly one). `cardinality:` is a multiplicity: `lo..hi`, `lo..*`, or an exact `"2"` meaning `2..2`; open children count toward the lower bound |
| <a id="e218"></a>E218 | A selected **`or`** group has a number of selected children outside its cardinality (default `1..*`; `cardinality:` as for `E217`) |
| <a id="e244"></a>E244 | A feature is selected but its **parent** feature is explicitly deselected (`false`). A parent the Configuration does not name is implied by the selected child (selecting a feature selects its ancestors) and counts as selected for every check here |
| <a id="e219"></a>E219 | A selected feature's `requires:` target is not selected. A target in a lower tier consolidated through `subConfigurations:` is met when at least one `Configuration` of the subtree selects it; the message names the lower-tier `Configuration`s judged and their repository (§14.7, `REQ-TRS-HPLE-006`) |
| <a id="e220"></a>E220 | A selected feature's `excludes:` target is also selected. A target in a consolidated lower tier is violated when any `Configuration` of the subtree selects it; the message names those `Configuration`s and their repository (§14.7, `REQ-TRS-HPLE-006`) |

## Feature lifecycle (ADR-SYS-FEATLIFE-001)

A `FeatureDef` or `featureTree:` entry may carry `status: proposed · active · deprecated · retired` (absent means `active`; another value is `E007`) and, when `deprecated` or `retired`, `replacedBy:` naming its successor(s). The Configuration checks read each Configuration's **effective** selection (named, inherited, implied ancestors and mandatory members); a `retired` Configuration is checked for none of them. Every SAT analysis (`feature-check --deep`, `--count`, `--enumerate`, `configure`, the browser configurator) deselects a retired feature.

| Code | Condition |
|---|---|
| <a id="e246"></a>E246 | (`validate`) a `Configuration` that is not `retired` (drafts included) selects a `retired` feature; the message says when the selection is implied and by which descendant, and names the replacement |
| <a id="e258"></a>E258 | (`validate`) a `replacedBy:` that is malformed, names no `FeatureDef`, the feature itself or a `retired` feature, or sits on a `proposed`/`active` feature |
| <a id="w236"></a>W236 | (`validate`) a `review`, `approved` or `released` `Configuration` selects a **deprecated** feature; the message names the replacement (the end of the `replacedBy:` chain). Gate with `--deny W236` |
| <a id="w237"></a>W237 | (`validate`) an `approved` or `released` `Configuration` selects a **proposed** feature |
| <a id="w241"></a>W241 | What a retirement makes dead, naming the retired feature. `validate`: a non-retired feature below a retired one or whose `requires:` names one, and a non-draft element whose own `appliesWhen:` is false once every retired feature is deselected. `feature-check --deep`: every feature or element in no product with the retirements but in some without them, in place of `E224`/`W021`. Retire the dependant too, or change the constraint |

## Feature-model check (`feature-check` command)

These holistic feature-model rules are **not** run by `validate` — they are emitted only by the explicit `syscribe feature-check` command (exit `0` if no errors, `1` otherwise; dormant with a notice when no `FeatureDef` is present).

| Code | Condition |
|---|---|
| <a id="e212"></a>E212 | A `FeatureDef.requires:`/`excludes:` entry does not resolve to a `FeatureDef`. On a `featureTree:` entry a dotted tree path (`Group.Leaf`) is accepted, as in `crossTreeConstraints:`. A `FeatureDef` of a lower tier the model consolidates through `subConfigurations:` (peer-native qualified name, `FEAT-*` id or `repoImports:` mount path) resolves (`REQ-TRS-HPLE-006`). The message names the form the field accepts and, when one is close, the feature it most likely meant (GH #325). |
| <a id="e207"></a>E207 | Circular `derivedFrom:` dependency among parameters of the same `FeatureDef` |
| <a id="e202"></a>E202 | A driven parameter's value — taken from the parameter whose `drives:` names it, or from the deprecated `bindTo:` — falls outside the driven parameter's narrowing `range:` (`ADR-SYS-HPLE-002`) |
| <a id="e210"></a>E210 | **Retired** — never emitted. Was the §9.9 two-level completeness check (a selected system feature satisfied by no component `Configuration`); two-level feature models are retired (`ADR-SYS-HPLE-002`). The number is not reused. |
| <a id="e211"></a>E211 | **Retired** — never emitted. Was the §9.9 rule "at most one component `Configuration` per package satisfies a system feature" (`ADR-SYS-HPLE-002`). The number is not reused. |
| <a id="e214"></a>E214 | **Retired** — never emitted. Was an unresolved `contributesTo:` target (§9.9); `contributesTo:` is now `W047` (`ADR-SYS-HPLE-002`). The number is not reused. |
| <a id="w013"></a>W013 | **Retired** — never emitted. Was the §9.9 hint "component feature with no `contributesTo:`" (`ADR-SYS-HPLE-002`). The number is not reused. |
| <a id="e229"></a>E229 | A dependent's `bindingTime:` window closes **before** the window of a value it depends on opens — a parameter against the sibling in its `derivedFrom:` expression or its driver (the parameter whose `drives:` names it, or a deprecated `bindTo:` target), a feature against a feature it `requires:` (§9.7). Checked only when both ends declare a window. Emitted by `validate` and `feature-check` (once per command). |
| <a id="e213"></a>E213 | A `parameterConstraints` expression references an unresolved parameter path, **or** uses the legacy `::`-member form (`Features::F::param`) instead of the canonical dotted `Features::F.param` — the constraint is flagged, never silently dropped |
| <a id="e221"></a>E221 | A `parameterConstraints` expression evaluates to **false** for a `Configuration` whose `appliesWhen:` holds (numeric comparison/arithmetic over dotted parameter references; default severity). Reported by `validate` as well as `feature-check`, so `bind` refuses a value that introduces it; still-open parameters are not a violation |
| <a id="w011"></a>W011 | An `optional` `FeatureDef` is selected in zero `Configuration` files (possible dead feature); not raised for a `retired` feature |
| <a id="w012"></a>W012 | An `optional` `FeatureDef` (not `mandatory: true`) is selected in every `Configuration` (consider `mandatory: true`) |
| <a id="w014"></a>W014 | A `parameterConstraints` `appliesWhen:` references a feature selected in no `Configuration` |
| <a id="w238"></a>W238 | **Retired** (0.50.0) — no longer emitted: an abstract feature's value in a configuration is derived from the concrete selection, so an `appliesWhen:` that names one is meaningful |
| <a id="w239"></a>W239 | (`feature-check`) an **abstract** feature with no children: it groups nothing. Drop `isAbstract:` or add the features it groups |
| <a id="w234"></a>W234 | (Configuration inheritance) An **undeclared override**: an own `features:` or `parameterBindings:` entry gives a key a different value (numbers compared by value) than the nearest `derivedFrom:` ancestor that authors it, and the Configuration's own `overrides:` does not list the key. The message names the ancestor, its value and the entry to add. Restating the inherited value, or setting a key no ancestor authors (a feature the base only implied or left undecided), is not an override. Raised for every status; gate with `--deny W234` for the pure::variants/Gears rule (no override at all). An override of a **staged** ancestor's decision is `E754` instead (GH #626) |
| <a id="w235"></a>W235 | (Configuration inheritance) A **stale** `overrides:` entry: the Configuration does not set the key, sets it to the value the nearest ancestor authoring it gave, no `derivedFrom:` ancestor authors it, or the Configuration has no `derivedFrom:`. Remove the entry (GH #626) |
| <a id="w240"></a>W240 | (`feature-check`) the model has more features than the deep-analysis limit (5000), so the **abstract** features' derived values are not computed and an `appliesWhen:` on one reads false |
| <a id="w024"></a>W024 | An **orphan** `FeatureDef` — referenced by no element's `appliesWhen:` and selected `true` by no `Configuration` (it gates nothing and ships in nothing). Not raised for a `retired` feature. Gate with `feature-check --deny W024` |
| <a id="w025"></a>W025 | A `parameterConstraints` violation (as `E221`) where the constraint declares `severity: warning`. Reported by `validate` and `feature-check`; gate with `--deny W025` |

### Deep analysis (`feature-check --deep`)

`--deep` adds SAT-backed analysis over a propositional encoding of the feature model (Boolean layer only; deterministic; engine is batsat (pure-Rust CDCL, no external process) — see [`ADR-FM-002`](https://github.com/sjames/syscribe/tree/main/qual/ADRs) in the tool-qualification model under `qual/`). It guards against blow-up by skipping (with a notice) above a feature-count limit.

| Code | Condition |
|---|---|
| <a id="e223"></a>E223 | The feature model is **void** — no valid configuration exists. Reported once with a sound conflict-set explanation; void dominates (no per-feature dead spam) |
| <a id="e224"></a>E224 | A **dead feature** — selectable in no valid configuration — with an explanation of the cause. A `retired` feature is not reported; one dead only because of a retirement is `W241` |
| <a id="e225"></a>E225 | An authored `Configuration` is **not a valid model** of the feature model's structural constraints (mandatory/group/cardinality/parent selection), found by the solver. The Configuration is listed as invalid, but the finding is raised only where none of `E216`/`E217`/`E218`/`E244` is (in practice, a clash among abstract features' derived values). `requires`/`excludes` violations remain `E219`/`E220`. A staged Configuration with open features is judged by `E758` instead; a `draft` one is invalid only when no value of the features it does not name fits. With `subConfigurations:`, the selections of each Configuration's consolidated lower tiers are fixed facts, so a cross-tier `requires:`/`excludes:` it breaks is also `E225`; the lower trees are not explored (`E223`/`E224`/`W018` cover the model's own features, `REQ-TRS-HPLE-006`) |
| <a id="w018"></a>W018 | A **false-optional** feature — declared `optional` but forced selected whenever its parent is |
| <a id="w253"></a>W253 | An **alternative group** (same-name `features:` entries, at least one gated by `appliesWhen:`) has, in some valid product the solver finds, two active entries — or none while its element is active. The message gives a witness selection. Unlike `E252`, which checks the stored Configurations, this covers every product the feature model allows (GH #601) |

Core features (present in every valid configuration) are reported informationally in the `--json` `coreFeatures` list and the text summary. Not implemented: configuration counting and numeric/parameter (SMT) reasoning.

## Configuration projection (the `--config` lens, ADR-PROJ-001)

`validate --config <C>` projects the 150% model onto a configuration (or ad-hoc feature set) and re-validates that variant; `feature-check --deep` proves variability integrity across all variants; `validate --all-configs` gates every stored configuration.

| Code | Condition |
|---|---|
| <a id="e226"></a>E226 | (`--config`) an **active** element's **structural** reference (typedBy/supertype/subsets/redefines/allocation) escapes the variant — the target is inactive in this configuration |
| <a id="w019"></a>W019 | (`--config`) an **active** element's **traceability** reference (verifies/derivedFrom/breakdownAdr/…) escapes the variant; a `satisfies:` of a requirement the variant does not have is not an escape |
| <a id="e227"></a>E227 | (`feature-check --deep`) a **structural** edge is provably violable: a valid configuration activates the source without its target (`appliesWhen(X) ⇒ appliesWhen(Y)` fails); includes a witness |
| <a id="w020"></a>W020 | (`feature-check --deep`) a **traceability** edge is provably violable across some valid configuration |
| <a id="w021"></a>W021 | (`feature-check --deep`) a **dead element** — its `appliesWhen` is unsatisfiable under the feature model (active in no valid configuration); dead only because of a retired feature: `W241` |
| <a id="w022"></a>W022 | (`feature-check --deep`) a requirement **active in some configuration but covered in none** (family-wide coverage gap) |

On a model that declares no `FeatureDef`, `--config` must name a stored `Configuration` (e.g. a MagicGrid parametric variant — the lens is then the identity); anything else is a usage error rather than a silent whole-model fallback. Cross-reference-resolution codes (`E102`–`E106`, `E110`–`E114`) are suppressed under `--config` because escaping refs (`E226`/`W019`) are authoritative there.

## Transitive package `appliesWhen` (§9.10, REQ-TRS-VAR-006)

A `Package` may declare `appliesWhen:` to gate its whole subtree; an element's **effective condition** is its own `appliesWhen:`, else the nearest ancestor package's. To keep that unambiguous, at most one node per root-to-leaf path may declare it. Checked by `validate` (dormant without a `FeatureDef`).

| Code | Condition |
|---|---|
| <a id="e228"></a>E228 | Invalid `appliesWhen:` placement: nested under a package that already declares one; or on a `FeatureDef`/`Configuration`, a package whose subtree contains one, or the model-root package |
| <a id="w026"></a>W026 | A `Package` declares `appliesWhen:` but gates no projectable element (empty subtree); gate with `--deny W026` |

## ADR errors (E300–E304)

| Code | Condition |
|---|---|
| <a id="e300"></a>E300 | ADR `id` does not match `ADR-*` pattern |
| <a id="e301"></a>E301 | ADR missing `id`, `name`, or `status` |
| <a id="e302"></a>E302 | `reqDomain` value is not `system · hardware · software` |
| <a id="e303"></a>E303 | `domain` value is not `system · hardware · software` |
| <a id="e304"></a>E304 | ADR `status` is not `proposed · accepted · deprecated · superseded` |
| <a id="e320"></a>E320 | `ADR.supersedes:` names an element that does not resolve or is not an `ADR` |
| <a id="e321"></a>E321 | An `ADR` is on a `supersedes:` cycle (a self-reference included) |
| <a id="e330"></a>E330 | `amendments:` on an `ADR` or `Requirement` is malformed — not a list of mappings, an entry missing `date`/`by`/`reason`/`kind`, an unknown key, a `date` that is not an ISO date (`YYYY-MM-DD`), a `kind` other than `clarification`/`scope-change` — or an entry's `ref` resolves to nothing (not a question `PI-X#Qn` that exists, an element id or qualified name, or a commit of the model's repository). Fix: correct the entry, or add it with `syscribe set <id> amendment.add kind=clarification\|scope-change reason="…" [ref=…] --by <you>`, which checks it first (GH #454) |
| <a id="e332"></a>E332 | `linkProvenance:` (or an anchor's `elementLinkProvenance:`, GH #575) is malformed (§3.20, `ADR-SYS-LINKPROV-001`): not a map from a link target to a mapping, an entry with no `method:`, a `method`/`verdict` outside its vocabulary, an unknown key, a date that is not ISO (`YYYY-MM-DD`), a `confidence` outside 0..1, or `reviewedAt:` without `reviewedBy:`. A malformed entry is ignored, so its link is unattributed |

## Traceability warnings (W300–W307)

| Code | Condition |
|---|---|
| <a id="w300"></a>W300 | Leaf Requirement at `approved` or `implemented` has no satisfying element (not raised for `requirementKind` `process`/`regulatory`/`deliverable`) |
| <a id="w301"></a>W301 | **Retired** (GH #121) — no longer emitted; a leaf may be jointly satisfied by several elements |
| <a id="w302"></a>W302 | Leaf Requirement at `implemented` or `verified` still has `reqDomain: system` (not raised for non-allocatable kinds) |
| <a id="w303"></a>W303 | `breakdownAdr:` references a `proposed` ADR but Requirement is `approved` or higher |
| <a id="w304"></a>W304 | `isDeploymentPackage: true` combined with `domain: hardware` |
| <a id="w305"></a>W305 | Parent Requirement (has `derivedFrom` children) at `approved`, `implemented`, or `verified` has no active TestCase at `testLevel: L3`, `L4`, or `L5` — leaf-level tests on derived requirements are not sufficient to verify emergent composed behaviour |
| <a id="w313"></a>W313 | An `accepted` `ADR` supersedes an ADR whose status is not `superseded` |
| <a id="w314"></a>W314 | A non-draft element's `breakdownAdr:` resolves to a `superseded` ADR (cite its successor) |
| <a id="w324"></a>W324 | Opt-in, `[traceability] require_amendments = true` (GH #454): an `accepted` `ADR`, or a `Requirement` at `approved`/`implemented`/`verified`, whose normative content (body plus normative frontmatter — the suspect projection, without `status`, `amendments` or editorial fields) changed since the commit that set that status, with no `amendments:` entry dated on or after the latest change. The status commit is the oldest of the newest unbroken run of commits of the file at such a status (`git log --follow`, at most `[agents] audit_limit`, default 200); an uncommitted edit counts: plain `validate` reads no clock, so it is recorded only by an `amendments:` entry the working tree adds to the newest committed version, while `validate --as-of <date>` dates it that day and asks for an entry dated on or after it (ADR-SYS-RECUR-001; commits are dated in UTC by their author timestamp). No git, or the status set only in the working tree: nothing is reported. Fix: `syscribe set <id> amendment.add kind=clarification\|scope-change reason="…" [ref=…] --by <you>`; to replace a decision instead, write a new ADR with `supersedes:` |
| <a id="w325"></a>W325 | A `kind: scope-change` amendment has no owner reference: no `ref`, or its `ref` is not an answered question (`PI-X#Qn` with `status: answered`), a `ReviewRecord`, or a commit made by a person (one with a `Syscribe-As: human` trailer, or with no `Syscribe-Actor` trailer and an author matching none of `[agents] actors`). Fix: get the owner's decision recorded — answer the question, or file the ReviewRecord — and set `ref:` to it (GH #454) |
| <a id="w326"></a>W326 | Opt-in, `[traceCode] validate = true` (GH #451): a code unit under the `[traceCode]` roots (a cargo crate, a build directory or a file, per the `units` rules) that no `implementedBy:` or `sourceFile:` names — not the unit itself, a file inside it, or a directory containing it — and that is not in the trace-code baseline: code added without a design element or TestCase. Fix: add the design element (`implementedBy:`) or TestCase (`sourceFile:`) that names it; or, for accepted backlog, run `syscribe trace-code --write-baseline` and replace its `TODO` with the reason. Gate with `--deny W326`; `syscribe trace-code` lists the same set (exit 2) |
| <a id="w327"></a>W327 | Opt-in, `[traceCode] validate = true` (GH #451): a trace-code baseline entry that no longer describes untraced code — the unit is now traced, its path no longer exists, or it is no longer a code unit under the `[traceCode]` rules. The baseline only shrinks, so a fixed entry must be removed. Fix: `syscribe trace-code --write-baseline` drops every stale entry and keeps the other reasons. Gate with `--deny W327` |
| <a id="w328"></a>W328 | A malformed `[traceCode]` entry in `.syscribe.toml` (GH #451): the value is not a table, an unknown key (known: `roots`, `units`, `exclude`, `build_files`, `baseline`, `validate`, snake_case or camelCase), `roots` missing/empty, naming no directory, or naming one that resolves outside the repository root (GH #589 — its files are not listed; for code in another git repository set `repo_root` to a common parent, or use a submodule), a `units` entry with an unknown `kind` (known: `cargo-crate`, `build-dir`, `file`) or key, a non-boolean `validate`, or an unreadable baseline file. The entry is ignored (`validate` keeps going; `syscribe trace-code` refuses to run, exit 1). Fix the entry; `syscribe help trace-code` shows the shape |
| <a id="w329"></a>W329 | A model uses a model-format capability (`syscribe capabilities`, `modelFormat`: e.g. `planningPriority` for `PlanningItem.priority`, `unitTable` for `[units]`, `parameterDerivedFrom` for a parameter's `derivedFrom:`) that its `.syscribe.toml` does not list in `[syscribe] requires` and whose `since` is above the declared `minVersion` (GH #496, #629). The message names the capability, its `since` and what it covers; add the name to `[syscribe] requires` (a syscribe without it then refuses the model, exit 1). Raised on the element, or on `.syscribe.toml` for a config key. Nothing when the model declares neither `minVersion` nor `requires`; gate with `--deny W329`. An older syscribe refuses a model whose `minVersion` it does not meet, and one that lacks a required capability |
| <a id="w330"></a>W330 | A `linkProvenance:` entry (or an anchor's `elementLinkProvenance:` entry for one of its elements) names a target the element does not link to: the link was removed, or the key is not written as on the link. Remove or correct the entry; gate with `--deny W330` |
| <a id="w331"></a>W331 | A recorded review of a trace link does not count: `reviewedBy:` matches `[agents] actors`, or names the actor that asserted the link, or it is recorded in the own source of an element without a file of its own (a comment block, plugin output), whose reviews live on its anchor's `elementLinkProvenance:` (GH #575). A person reviews it with `link-review accept <src> <tgt> --by <name> --as-human`; gate with `--deny W331` |
| <a id="w332"></a>W332 | An external check rejected a trace link (`linkProvenance.<target>.check.verdict: rejected`) and no person has reviewed it. Correct or remove the link, or review it with `link-review accept`; gate with `--deny W332` |
| <a id="w333"></a>W333 | Opt-in, `[references] knockout = true` (GH #585, `ADR-SYS-KNOCKOUT-001`): a design value cited as `{{Elem.attr}}` by a non-draft `Requirement` or `TestCase`, or a feature parameter bound by a non-draft `Configuration`, that no in-process check notices when it changes: graded `unnoticed` or `mentioned-only` by the constraint, budget and `parameterConstraints:` checks of a knockout screen, raised by a fresh `knockout --record` entry when one is better (with `knockout_ring = "near"` also `loose`). Reported on the holder's file (a parameter: on the Configuration's), with the lens, the mentions and any unwired literal copies in machines, scenario steps or linked constraints. Add a check that reads the value, or record a screen that includes the scenarios (`knockout --config <C> --record`); see `syscribe help knockout`. |
| <a id="w312"></a>W312 | Results-gated: `approved`/`implemented` Requirement has an active verifying TestCase that FAILED in the ingested results |
| <a id="w306"></a>W306 | **Unsatisfied safety mechanism** — a high-integrity Requirement (`silLevel >= 4` or `asilLevel: D`) that is **not** a fully integrated safety mechanism: `status: draft`, **or** (for a **leaf**) no element satisfies it, **or** (with a feature model) active in no `Configuration`. The "unsatisfied" sub-condition applies to leaves only — a **parent** (has `derivedChildren`) is satisfied transitively and can't be satisfied directly (`E312`), so it is never flagged unsatisfied. Message names the triggering sub-condition(s). Gate with `--deny W306`. (Threshold/sub-condition tuning rides with severity profiles, #18.) |
| <a id="w307"></a>W307 | A non-`draft` `UseCaseDef` carries no `refines:` link to a requirement (absent or empty). Advisory and draft-suppressed; gate with `--deny W307` and promote it to a gate failure via the `[profiles.magicgrid]` profile. See the [MagicGrid](#magicgrid-overlay-e316-w307-mg010mg070) section. |

## §12 Traceability errors (E310–E316, E319)

| Code | Condition |
|---|---|
| <a id="e310"></a>E310 | Requirement has `derivedFrom:` but no `breakdownAdr:` |
| <a id="e311"></a>E311 | `breakdownAdr:` does not resolve, or does not resolve to an ADR |
| <a id="e312"></a>E312 | Parent requirement (has `derivedChildren`) appears in a `satisfies:` list |
| <a id="e313"></a>E313 | `satisfies` domain mismatch: element domain ≠ requirement `reqDomain` |
| <a id="e314"></a>E314 | `isDeploymentPackage: true` element has no allocation to a hardware element — any §12.9 form counts: an `Allocation` element (top-level or per `features:` entry), `allocatedTo:` on the element, or a legacy authored `allocatedFrom:` on the hardware target |
| <a id="e315"></a>E315 | Cross-domain `supertype:` or `typedBy:` reference — use Allocation instead |
| <a id="e316"></a>E316 | A `refines:` operand on a `UseCaseDef`/`UseCase` — or on a behavioral definition `ActionDef`/`Action`/`StateDef`/`State` — does not resolve, or resolves to an element that is not a `Requirement`/`RequirementDef`. **Base-format check** — runs regardless of the MagicGrid profile. The `refinedBy` reverse index includes refining behavioral elements alongside refining use cases. |
| <a id="e319"></a>E319 | Results-gated: `verified` Requirement has an active verifying TestCase that FAILED in the ingested results |

## §12.8 Implementation trace (W023, W089)

The optional `implementedBy:` field on a `Part`, `PartDef`, `Interface`, or `InterfaceDef` records the source artifact(s) that realise an architecture element — the downstream leg of the V-model (`Requirement ─satisfies→ Architecture ─implementedBy→ Code ─verifies→ Test`). For interface-typed elements this typically points to a header file, IDL file, or protocol spec document.

| Code | Condition |
|---|---|
| <a id="w023"></a>W023 | A non-`draft` `Part`/`PartDef`/`Interface`/`InterfaceDef` has an `implementedBy:` path that does not exist on disk (for `path#symbol`, the path part) |
| <a id="w089"></a>W089 | A non-`draft` `Part`/`PartDef`/`Interface`/`InterfaceDef` has an `implementedBy:` entry `path#symbol` whose file exists but does not define the symbol, by the `[matchers]` patterns `W009` uses (GH #564) |

- **Opt-in** — the check runs only when `implementedBy:` is present; elements without it are never flagged.
- **Draft-suppressed** — elements with `status: draft` are skipped (the implementation may not exist yet).
- **Path resolution** is identical to `sourceFile` (`classify_source`): model-/repo-relative, `model:`/`repo:` prefixes, absolute, and `file://` paths are checked on disk; remote URIs (`scheme://`) and package-registry references (`crates.io:tokio@1.38.0`, `npm:lodash@4.17.21`, `github:org/repo@v1` — the forms `sbom` turns into purls) are accepted as external pointers and not verified locally. `implementedBy:` accepts a single string or a list; each entry is checked independently.
- **Gateable** — `validate --deny W023` exits non-zero when any W023 is present.
- **Code symbols (W089)** — an entry may name one definition in the file as `path#symbol` (`repo:src/frame.rs#parse_frame`). The symbol's last segment (split on `::`, `.`, `#`, `/`) must be captured by one of the `[matchers]` function patterns for the file's extension — the same patterns as `W009`, overridable per extension in `.syscribe.toml`. There is no generic text fallback: a file whose extension no matcher covers is not judged. Silent on `draft` elements, for remote URIs and package references, and when the file is missing (`W023`). Gate with `--deny W089`. A baselined symbol is also drift-checked (`W090`, see *Suspect links*).

## §3 External references (W028)

The optional common field `extRef:` (string or list) marks an element as the representation of an artifact in another tool — a requirement in DOORS Next, an element in a SysML tool, a ticket. Look up the element(s) carrying a reference with `syscribe -m <root> extref <ref>`.

| Code | Condition |
|---|---|
| <a id="w028"></a>W028 | The same `extRef` value is declared by two or more elements (one finding per duplicated value) |

- **Opt-in** — the check runs only when some element declares `extRef:`.
- **Allowed but flagged** — duplicates are permitted (`extref` returns all matches), but usually signal a stray copy or bad merge.
- **Not a cross-reference** — `extRef` is an external pointer; it is never a target for `supertype:`/`verifies:`/`derivedFrom:` etc.
- **Gateable** — `validate --deny W028` exits non-zero when any W028 is present.

## Diagram errors (E400–E405)

| Code | Condition |
|---|---|
| <a id="e400"></a>E400 | `diagramKind: Mermaid` but body has no ` ```mermaid ` block |
| <a id="e401"></a>E401 | `diagramKind: PlantUML` but body has no ` ```plantuml ` block |
| <a id="e402"></a>E402 | `svgFile:`/companion SVG path does not exist on disk (`svgMode: companion`, or `svgFile:` set without `svgMode`) |
| <a id="e403"></a>E403 | `pumlMode:` declares an unrecognised value (only `companion` is supported) |
| <a id="e404"></a>E404 | `pumlMode: companion` is set but the element has no `diagramKind:` to derive the PlantUML companion from |
| <a id="e405"></a>E405 | `shapes:`, `edges:` or `layout:` is present but malformed — not a map, an entry missing `ref`/`source`/`target`, an unknown `kind:`, a `parent:` naming no shape, or a `layout:` entry without numeric `x`/`y`; the entry is skipped instead of the diagram rendering empty. Only diagram kinds with an IR are checked — a `Mermaid`/`PlantUML` body has none (REQ-TRS-VIS-002) |

## Diagram warnings (W400–W421, W080)

| Code | Condition |
|---|---|
| <a id="w400"></a>W400 | Diagram has no `diagramKind` — rendering mode ambiguous |
| <a id="w401"></a>W401 | `subject:` does not resolve to a known element |
| <a id="w402"></a>W402 | Shape `ref:` does not resolve (and is not a sub-feature of a known element) |
| <a id="w403"></a>W403 | Edge `source` or `target` is not a defined shape id in this diagram |
| <a id="w404"></a>W404 | An operation parameter's `typedBy` or an operation's `returnType` does not resolve to a known element. Built-in and curated library types (`ScalarValues::*`, `Base::*`, `ISQ::*`, `SI::*`) are recognised and never flagged |
| <a id="w405"></a>W405 | The body is inconsistent with `svgMode`: `svgMode: companion` but the body has no `<img` tag pointing at the SVG, or `svgMode: inline` but the body has no fenced ` ```svg ` block |
| <a id="w406"></a>W406 | Frontmatter `shapes`/`edges` id has no matching `id="..."` attribute in the inline SVG block — checked only when the diagram's SVG is inline (not for `pumlMode: companion`, `svgMode: companion`/`svgFile:`, a manifest diagram (any `shapes:`, list or mapping form) that has no inline SVG block, Mermaid/PlantUML kinds, or a `layout:` diagram with no ` ```svg ` block) |
| <a id="w407"></a>W407 | Inline SVG element `id` has no matching entry in frontmatter `shapes`/`edges` (SVG-internal ids used via `url(#...)` are excluded; same inline-SVG scope as W406) |
| <a id="w408"></a>W408 | Mermaid `%% ref:` annotation does not resolve to a known element |
| <a id="w409"></a>W409 | Mermaid diagram has no `%% ref:` annotations — add at least one to link nodes to model elements |
| <a id="w410"></a>W410 | Mermaid `%% link:` annotation does not resolve to a known element |
| <a id="w411"></a>W411 | Shape `link:` value does not resolve to a known element |
| <a id="w412"></a>W412 | SVG `href="..."` attribute does not resolve to any model element file |
| <a id="w413"></a>W413 | `pumlMode: companion` element's body contains no image reference at all (no `![…](…)` and no `<img`) — so its rendered PlantUML companion is never shown (REQ-TRS-PUML-030) |
| <a id="w414"></a>W414 | `pumlMode: companion` element's `.puml` companion file has not been generated yet — run `plantuml` (REQ-TRS-PUML-031) |
| <a id="w415"></a>W415 | The `[plantuml] style_file` path configured in `.syscribe.toml` does not exist on disk (REQ-TRS-PUML-042) |
| <a id="w416"></a>W416 | A `layout:` key names no shape or edge of the diagram (stale pin) — the entry is ignored; delete it or rename it to the shape it was meant to pin (REQ-TRS-VIS-002) |
| <a id="w417"></a>W417 | `include:`/`exclude:` on a manifest diagram (ignored), or an entry that names no member of the subject — entries name a member by qualified name or by name relative to the subject; a derived diagram is one with a `subject:` and no `shapes:` (REQ-TRS-VIS-003) |
| <a id="w418"></a>W418 | A derived diagram's `subject:` type is not valid for its `diagramKind:` (§8.16.8 valid subject types — a BDD needs a `Package`/`PartDef`/`ItemDef`, an IBD a `PartDef`/`Part`, a StateMachine a `StateDef`/`State`, an Action an `ActionDef`/`Action`, a Sequence an `ActionDef`/`Action`/`UseCaseDef`, a Requirement a `Package`/`RequirementDef`/`Requirement`, an Allocation a `Package`/`AllocationDef`/`Allocation`, a FaultTree a `FaultTree`/`SafetyGoal` that a fault tree names as `topEvent`, an AttackTree an `AttackTree`/`ThreatScenario` that an attack tree names as `threatRef`, a SafetyCase a `SafetyGoal`/`Argument`/`Package` covering at least one goal, a Traceability a `SafetyGoal`/`HazardousEvent`/`Requirement`/`Package` reaching a goal or hazard, a ZoneConduit a `Package`/`Zone`/`Conduit` reaching a zone, a ThreatGraph a `Package`/`TARASheet`/`ThreatScenario`/`DamageScenario`/`Asset`/`CybersecurityGoal`/`SecurityControl` reaching a chain, a Deployment a `Package` covering a deployment node or a `PartDef`/`Part` with a `deploymentKind`, a Component a `PartDef`/`Part` or a `Package` with a `PartDef` that has a port typed by a `PortDef`/`InterfaceDef`, a Class a `Package` or a `PartDef`/`ItemDef`/`AttributeDef`/`EnumerationDef`/`PortDef`/`InterfaceDef`); the diagram is drawn empty (REQ-TRS-VIS-003) |
| <a id="w419"></a>W419 | A `flowKind:` or `side:` names no flow kind (`power`, `signal`, `command`, `data`, `protection`, `mechanical`) or side, or a `[diagram]` entry in `.syscribe.toml` is malformed; the value is ignored (REQ-TRS-VIS-028) |
| <a id="w420"></a>W420 | `groupBy:` on a derived diagram names no grouping (the groupings are `domain` and `stereotype`; on a `Component` diagram `domain` and `package`), or is set on a diagram kind other than `IBD` or `Component`, on a manifest diagram or on an element that is not a `Diagram`; the field is ignored (REQ-TRS-VIS-029) |
| <a id="w421"></a>W421 | the mapping form of `include:` is malformed or not on a derived IBD (an unknown key, a `kinds` entry that is no flow kind, a `domains` entry that is no domain, a `features` entry that is no feature), a `style:` names no `[diagram.style.<name>]` or is set on an element that is not a `Diagram`, or a `layout:` hint is malformed (`flow` other than left-to-right/top-to-bottom, `layers` not a list or an entry matching no part); ignored (REQ-TRS-VIS-031) |
| <a id="w422"></a>W422 | A derived `Component` diagram has a socket (a port that requires an interface: conjugated by `isConjugated`, a `~` type or a conjugate `PortDef`, or unconjugated with `direction: in`) that no connection reaches and whose interface no lollipop on the diagram provides; the message names the port and the interface (REQ-TRS-VIS-033, GH #367). Connect the socket to a provider, add the providing part to the diagram's subject, or check the port's conjugation |
| <a id="w080"></a>W080 | A manifest `Sequence` diagram's subject `ActionDef` has a `SendAction`/`AcceptAction` in its sub-action tree not referenced by any `edges:` entry (draft-suppressed; `--deny W080`; never raised on a derived Sequence diagram — `subject:` and neither `shapes:` nor `edges:` — which generates every message itself, REQ-TRS-VIS-021) |

## State machine warnings (W070–W079, W929, §22.1)

SysMLv2-faithful state-machine checks on `StateDef`/`State`. All draft-suppressed and gateable with `--deny W07x` / `--deny W929`.

| Code | Condition |
|---|---|
| <a id="w070"></a>W070 | Dead state — a substate has no incoming transition and is not `isInitial: true` (single-region machines). |
| <a id="w071"></a>W071 | Trap state — a substate has no outgoing transition and is not `isFinal: true`. |
| <a id="w072"></a>W072 | Non-determinism — two+ transitions from one source with the same `accept` payload, none guarded. A transition with its own `appliesWhen:` takes no part without a Configuration; under `--config` it counts like any other (REQ-TRS-SMVAR-002) |
| <a id="w073"></a>W073 | Missing initial — a single-region `StateDef` with substates has no `isInitial: true` substate. |
| <a id="w074"></a>W074 | Multiple initial — more than one substate is `isInitial: true`. Without a Configuration, initial substates that each carry `appliesWhen:` count as one; under `--config` each one the product has counts (REQ-TRS-SMVAR-002) |
| <a id="w075"></a>W075 | A transition uses the deprecated keys `from:`/`to:`/`trigger:` instead of the canonical `source:`/`target:`/`accept:` (§8.8.3). Legacy keys are still accepted as aliases. |
| <a id="w076"></a>W076 | Unresolved endpoint — a transition `source`/`target` names no state anywhere in the machine and resolves to no model element. Under `--config` also a transition whose source or target sub-state the product leaves out (`appliesWhen:` on the sub-state and not on the transition): a transition is never removed on account of another entry (REQ-TRS-SMVAR-001) |
| <a id="w077"></a>W077 | Cross-region transition — a transition connects substates in two different regions of an `isParallel` state (illegal in SysMLv2). |
| <a id="w078"></a>W078 | Parallel arity — an `isParallel: true` state declares fewer than two regions. |
| <a id="w079"></a>W079 | Unresolved behavior — a state `entryAction`/`doAction`/`exitAction` or a transition `effect` references an action that resolves to no model element. |
| <a id="w929"></a>W929 | Incomplete transition — a top-level transition (the machine's own `transitions:`) has no `source:` (nor `from:`), or any transition has no `target:` (nor `to:`), §8.8.3. Such a transition yields no edge, so it was previously ignored silently by every check above (GH #136). A nested transition's `source` is implicit and never reported. |

The checks apply **recursively** over the state hierarchy: each level's substates are checked by `W070`–`W074` (composite substates as nodes), inline-`subStates:` substates are recursed into, and parallel (`isParallel`) levels are checked per region plus `W077`/`W078`. `W076` covers transition endpoints that resolve to no state.

## Budget expression validation (E866–E868, W060, §22.2)

For a `CalculationDef` with `bodyLanguage: budget`, the `body:` is a restricted arithmetic expression (`+ - * /`, parentheses, number literals, and `feature_ref` operands resolving to inline attribute `value:`/`default:`). An optional `evaluate:` names a `ConstraintDef` bounding the result.

| Code | Condition |
|---|---|
| <a id="e866"></a>E866 | `evaluate:` does not resolve to a `ConstraintDef`. |
| <a id="e867"></a>E867 | The budget `body:` expression has a syntax error. |
| <a id="e868"></a>E868 | A `feature_ref` operand resolves to no numeric attribute in scope. |
| <a id="w060"></a>W060 | The budget value violates the `evaluate:` constraint (best-effort, for `<lhs> <op> <number>` bounds; draft-suppressed; `--deny W060`). |

## Trade studies (E869–E877, W061–W064, §15)

A `TradeStudy` (`TRD-*`) is a weighted-criteria evaluation; the tool computes normalised/weighted scores and rankings (never written to disk). Codes drafted as `E400`–`E408`/`W400`–`W403` were reassigned (they collide with the Diagram codes).

| Code | Condition |
|---|---|
| <a id="e869"></a>E869 | Missing `id`, `name`, `status`, `criteria`, `alternatives`, or `scores`. |
| <a id="e870"></a>E870 | `id` does not match the `TRD-*` pattern (`^TRD(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `TRD-001` is invalid). |
| <a id="e871"></a>E871 | A `criteria:` entry is missing `name`, `weight`, or `direction`. |
| <a id="e872"></a>E872 | A `criteria[].weight` is not in [0.0, 1.0], or all weights are zero. |
| <a id="e873"></a>E873 | A `criteria[].direction` is not `maximize` or `minimize`. |
| <a id="e874"></a>E874 | `alternatives:` is empty. |
| <a id="e875"></a>E875 | An `alternatives:` entry is missing `name`. |
| <a id="e876"></a>E876 | A `scores:` entry references an unknown alternative or criterion. |
| <a id="e877"></a>E877 | A `scores[].score` is not a number. |
| <a id="w061"></a>W061 | A `status: complete` study has no `decision:` ADR. |
| <a id="w062"></a>W062 | `objective:` is present but unresolved (draft-suppressed). |
| <a id="w063"></a>W063 | The score matrix is incomplete (draft-suppressed). |
| <a id="w064"></a>W064 | An `alternatives[].element` is present but unresolved (draft-suppressed). |

## Behavioural model trace (E990–E992, W990–W993, §12.11)

Dormant unless some part declares `models:`, except `E992`, which checks every `role:`. See spec §12.11 and `docs/model-guide/behaviour-models.md`.

| Code | Severity | Condition |
|---|---|---|
| <a id="e990"></a>E990 | Error | a `models:` target does not resolve, or is not an architecture element (a `PartDef`/`Part` with a `domain:`); or a part usage carries `models:` without a part type (GH #330, §12.11) |
| <a id="e991"></a>E991 | Error | a `portMap:` key is not a port of the executable part, an executable port corresponds to no port of the elements it models, or the counterpart has an incompatible direction or a different `PortDef` type or conjugation (GH #330, #331, §12.11) |
| <a id="w990"></a>W990 | Warning | a port of an element named by `models:` has no counterpart in any part that models it and is not named in `abstracts:` (GH #330, §12.11) |
| <a id="w991"></a>W991 | Warning | an executable composite's connection has no counterpart architecture connection, or an architecture connection between two elements the composite models has no executable counterpart; HW/SW boundary connections and environment parts are skipped, and an architecture element used directly is its own counterpart (GH #330, #332, §12.11) |
| <a id="w992"></a>W992 | Warning | a TestCase verifies a requirement whose architecture satisfiers no part of its `subject:` models (or every such part names the requirement in `abstracts:`): its scenarios cannot be evidence for it; a part that is not the product (`role: environment` or `role: external`) is never evidence (GH #330, #332, §12.11) |
| <a id="e992"></a>E992 | Error | a `role:` on a composite's `features:` entry that is not a known role (`environment`, `external`), or that is on a port or on an entry not typed by a `PartDef`/`Part` (GH #332, §12.11) |
| <a id="w993"></a>W993 | Warning | a part usage marked `role: environment` carries its own `models:` or `portMap:`; it is ignored, since an environment part is not the product (GH #332, §12.11) |

## Executable evidence (W994–W995, §12.12)

Scenario-level `@verifies` claims, checked against the TestCase's `verifies:`. `requirement-coverage` and `exec-coverage` report the evidence itself.

| Code | Severity | Condition |
|---|---|---|
| <a id="w994"></a>W994 | Warning | a scenario's `@verifies` tag or `# verifies:` step comment names a reference that is not a requirement in its TestCase's `verifies:`; the claim is ignored (GH #344, §12.12) |
| <a id="w995"></a>W995 | Warning | every scenario of a TestCase is tagged `@verifies` and none claims one of its `verifies:` requirements: no scenario is evidence for it (GH #344, §12.12) |


## Fault-injection campaigns and residual risk (E942–E944, W940–W946, §12.14)

Decisions on the defeats of recorded `inject` campaigns (GH #341). See [Safety analysis](../model-guide/safety-analysis.md#residual-risk-decisions-residualrisk).

| Code | Severity | Condition |
|---|---|---|
| <a id="e942"></a>E942 | Error | a malformed `ResidualRisk`: `id` (RISK-*), `name`, `status` or a non-empty `faultSet` missing; `status` not proposed, accepted, mitigated or rejected; `accepted` without `approvedBy`, `mitigated` without `mitigatedBy`; `reviewDate`/`expires` not a YYYY-MM-DD date; `approvedBy` not a username or not in the `[users]` roster; `campaignHash` not at least 12 hex digits (GH #341, §12.14) |
| <a id="e943"></a>E943 | Error | a `ResidualRisk` `faultSet`, `goal` or `mitigatedBy` entry that resolves to no element (GH #341, §12.14) |
| <a id="e944"></a>E944 | Error | a `ResidualRisk` reference of the wrong kind: a `faultSet` entry that is not an FMEA row or fault-tree event, a `goal` that is not a SafetyGoal, a `mitigatedBy` that is not a Requirement or SafetyMechanism (GH #341, §12.14) |
| <a id="w940"></a>W940 | Warning | a fault set defeats an invariant in the latest campaign recorded with `inject --record` and no `ResidualRisk` (proposed, accepted or mitigated) names exactly that set; sets whose faults are all in environment parts are skipped; reported on the composite (GH #341, §12.14) |
| <a id="w941"></a>W941 | Warning | a `ResidualRisk` the latest recorded campaign contradicts: proposed or accepted, but the design now survives its fault set; or mitigated, but the set still defeats an invariant (GH #341, §12.14) |
| <a id="w942"></a>W942 | Warning | a `ResidualRisk`'s `campaignHash` matches the current hash of no composite whose recorded campaign ran its fault set: the decision was taken on a different design (GH #341, §12.14) |
| <a id="w943"></a>W943 | Warning | under `validate --as-of <date>` only: a proposed or accepted `ResidualRisk` whose `expires` date has passed as of that date (GH #341, §12.14; ADR-SYS-RECUR-001). Plain `validate` never raises it |
| <a id="w944"></a>W944 | Warning | the latest recorded campaign of a subject ran on a composite hash the composite (as projected for the record's configuration) no longer has, or the composite can no longer be built to check: its verdicts may not hold; run the recorded `inject … --record` command again (GH #341, §12.14) |
| <a id="w945"></a>W945 | Warning | the campaign record file `.syscribe/campaigns.json` exists but cannot be read or parsed: no campaign is judged, and `inject --record` refuses to overwrite it (GH #341, §12.14) |
| <a id="w946"></a>W946 | Warning | a proposed, accepted or mitigated decision names a fault set the latest record for its configuration did not run (a narrower re-record dropped it): the decision is no longer checked; re-run the recorded command (GH #341, §12.14) |

## System context (W996, §12.13)

Opt-in: only a part that holds a `role: external` usage is checked.

| Code | Severity | Condition |
|---|---|---|
| <a id="w996"></a>W996 | Warning | in a context composite (a part holding a `role: external` usage), a port of a product part (inline or a child `Part` file; ports along its `typedBy:`/`supertype:` chain, child `Port` files included) that no connection, flow or binding of the composite reaches (GH #337, §12.13) |

## IEC 62443 Zone/Conduit (E950–E956, E925, E926, W950–W953, §13)

| Code | Condition |
|---|---|
| <a id="e950"></a>E950 | `Zone` missing `id`/`name`/`status`/`targetSL`. |
| <a id="e951"></a>E951 | `Zone.id` not a `ZN-*` id. |
| <a id="e952"></a>E952 | `Conduit` missing `id`/`name`/`status`/`fromZone`/`toZone`. |
| <a id="e953"></a>E953 | `Conduit.id` not a `CD-*` id. |
| <a id="e954"></a>E954 | `Conduit.fromZone`/`toZone` unresolved or not a `Zone`. |
| <a id="e955"></a>E955 | `Zone.members:` entry unresolved or not a `PartDef`/`Part`. |
| <a id="e956"></a>E956 | `PartDef`/`Part.inZone:` unresolved or not a `Zone`. |
| <a id="e925"></a>E925 | `targetSL:`/`achievedSL:` on a `Zone`, `Conduit`, `PartDef` or `Part` is outside the Security Level range `1`–`4` (GH #136 — e.g. `achievedSL: 7` was accepted). |
| <a id="e926"></a>E926 | `Zone`/`Conduit` `status:` is not one of `draft · review · approved · deprecated`. |
| <a id="w950"></a>W950 | `Zone.achievedSL < targetSL` (SL gap). |
| <a id="w951"></a>W951 | `Conduit.achievedSL` below a connected zone's `targetSL` (opt-in). |
| <a id="w952"></a>W952 | A part declares `targetSL` but belongs to no zone (opt-in). |
| <a id="w953"></a>W953 | An `approved` `Zone` (`targetSL >= 2`) referenced by no `Conduit`. |

## Documentation linting (W099–W103, `lint-docs`)

The `lint-docs` command scans external `.md` and `.svg` docs for references to model elements that no longer resolve. Any W099–W102 finding makes it exit `1` (CI-gateable as-is); `--deny W103` also makes the advisory W103 fail the run. A nonexistent path is a usage error (exit `1`).

| Code | Condition |
|---|---|
| <a id="w099"></a>W099 | An unresolvable stable-ID token (`REQ-*`/`TC-*`/…) in prose. |
| <a id="w100"></a>W100 | A qualified name (`A::B::C`) inside a ` ```mermaid ` block that does not resolve (prose qnames are not checked). |
| <a id="w101"></a>W101 | An SVG `sysml:ref="…"` that does not resolve — neither itself nor any `::`-ancestor, the same feature rule as W402 (so a port/sub-state/action-step ref of a resolvable element is valid; SVGs with no `sysml:ref` are opaque). |
| <a id="w102"></a>W102 | A local image/diagram embed path (`![](…)`, `<img src>`) that does not exist (remote URIs accepted). |
| <a id="w103"></a>W103 | Advisory: a package `_index.md` body enumerates three or more of the package's own direct members by stable id. Membership is generated (`show <package>`); describe purpose instead. Does not affect the exit status unless `--deny W103`. |
| <a id="w104"></a>W104 | An active, non-abstract `PartDef`/`InterfaceDef`/`ActionDef`/`StateDef` has no active `TestCase` naming it in `verifiesElement:` and satisfies no requirement with an active verifying `TestCase`; suppress with a non-empty `testExempt:` rationale (REQ-TRS-TCELEM-001) |

## Review records (E700–E705, W700, W704, §19)

A `ReviewRecord` (`RR-*`) is a baselined, thin traceability anchor for a formal review; the discussion lives in the external tool named by `recordedAt:`.

| Code | Condition |
|---|---|
| <a id="e700"></a>E700 | Missing `id`, `name`, `status`, `reviewType`, or `reviews` (≥1). |
| <a id="e701"></a>E701 | `id` does not match the `RR-*` pattern (`^RR(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `RR-001` is invalid). |
| <a id="e702"></a>E702 | `status` not in `open \| closed \| waived`. |
| <a id="e703"></a>E703 | `reviewType` not in the allowed enum. |
| <a id="e704"></a>E704 | A `reviews:` entry does not resolve. |
| <a id="e705"></a>E705 | An `items[].disposition` is not `open \| closed \| not_applicable`. |
| <a id="w700"></a>W700 | A `status: closed` review has an `items[]` with `disposition: open`. |
| <a id="w704"></a>W704 | A non-`draft` native Requirement appears in no `ReviewRecord.reviews:` list (dormant unless ReviewRecords exist; `--deny W704`). |

## Agent policy (W760–W762, ADR-SYS-AGENTPOLICY-001)

| Code | Meaning |
|---|---|
| <a id="w760"></a>W760 | An agent-made commit changed a protected path (`[agents] protected_paths`). Found by `validate` from recent git history; the writers refuse the same change up front. With `[agents] sidecar_writers` set, a file under `.syscribe/` other than `scripts/` is treated as `sidecar_audit` says: `exempt` (default) never reports it, because git cannot tell a listed command's write from a hand edit; `command` reports it unless the commit's `Syscribe-Command` names a listed writer (`--commit` writes that trailer). |
| <a id="w761"></a>W761 | An agent-made commit set a status listed in `[agents] human_only_status` for its type. |
| <a id="w762"></a>W762 | A malformed `[agents]` entry in `.syscribe.toml` (unknown key, wrong type — e.g. a non-boolean `human_only_answers`, a `sidecar_audit` that is not `exempt`/`command`, or a `claim_ttl` that is not a duration such as `24h`); ignored (`sidecar_audit` falls back to `exempt`, `claim_ttl` to `24h`), the rest of the policy still applies. |

## Native PlanningItem (E706–E717, E719–E729, E734–E737, W308–W311, W315, W317–W323, W334, W335, §23, ADR-SYS-PLANITEM-001, ADR-SYS-PLANITEM-002, ADR-SYS-PLANITEM-003)

A `PlanningItem` (`PI-*`) is the model's native representation of planning/tracking work — a strict single-parent tree (`parent:`), with a top-level item required to set `achieves:` (the `Requirement`(s) — or goal, ADR, argument, plan or baseline — it exists to realise) and, optionally, `blockedBy:` (what it's waiting on) and `evidence:` (proof of completion).

| Code | Condition |
|---|---|
| <a id="e706"></a>E706 | `id` does not match the `PI-*` pattern. |
| <a id="e707"></a>E707 | Missing `id`, `name`, or `status`. |
| <a id="e708"></a>E708 | `status` not in `todo \| in_progress \| blocked \| done`. |
| <a id="e709"></a>E709 | `itemType` (if present) not in `bug \| task \| feature`. |
| <a id="e729"></a>E729 | `priority` (if present) not in `urgent \| high \| medium \| low` (GitHub's default Priority field, lowercased; GH #622, `ADR-SYS-PLANITEM-002`). The message names the nearest value (`normal` → `medium`, `P0` → `urgent`). Absent ranks as `medium`; `next` orders by the effective priority, inherited from the open work waiting on the item. On a software `PartDef`/`Part` the key is the integer scheduling priority ([`E691`](#e691)); elsewhere it is `W047`. |
| <a id="e710"></a>E710 | `parent:` reference does not resolve. (under `--config` a target that exists but is gated out of the Configuration is not dangling) |
| <a id="e711"></a>E711 | `parent:` resolves to something that is not a `PlanningItem`. |
| <a id="e712"></a>E712 | A `parent:` chain forms a cycle. |
| <a id="e713"></a>E713 | A top-level item (no `parent:`) has no `achieves:` entry. |
| <a id="e714"></a>E714 | An `achieves:` entry does not resolve. (under `--config` a target that exists but is gated out of the Configuration is not dangling) |
| <a id="e715"></a>E715 | An `achieves:` entry does not resolve to a native `Requirement`, `SafetyGoal`, `CybersecurityGoal`, `ADR`, `Argument`, `TestPlan` or `Baseline`. |
| <a id="e716"></a>E716 | An `evidence[].ref` does not resolve (and is not waived by that entry's own `rationale:`). |
| <a id="e717"></a>E717 | An `evidence[].path` does not exist on disk (and is not waived). |
| <a id="e719"></a>E719 | A leaf item (empty computed `children`) at `status: done` has no non-waived, resolving `evidence:` entry — graded harder than the analogous `W300` (a warning), since claiming done with no proof is a correctness defect. A waived entry (one with a `rationale:`) never counts, even when its target resolves; the message says whether the item has no entry, only waived entries (named), or no unwaived entry that resolves (GH #593). |
| <a id="e720"></a>E720 | A `blockedBy:` entry does not resolve to any model element. (under `--config` a target that exists but is gated out of the Configuration is not dangling) An entry citing a question (`PI-X#Q1`, GH #595) resolves when `PI-X` is a PlanningItem with that question; otherwise the message says why. |
| <a id="e721"></a>E721 | A `blockedBy:` chain forms a cycle (directly or through other `PlanningItem`s). |
| <a id="w308"></a>W308 | A non-empty `blockedBy:` while `status` is not `blocked` — likely stale (the blocker was resolved and `status:` was never updated). A `blockedBy:` entry citing a question (`PI-X#Q1`, GH #595) is not counted: while `open` it is the intended wait (`next` skips the item until the question is answered or deferred), and once `answered` or `deferred` it is met silently, like a `done` PlanningItem blocker — the entry stays as the record of why the item waited. |
| <a id="e722"></a>E722 | `assignedTo:` names a username not present in the declared `[users]` roster (checked only when that roster is non-empty). |
| <a id="e723"></a>E723 | `assignedTo:` is not a valid Unix-style username (`^[a-z_][a-z0-9_-]{0,31}$`) — checked unconditionally, regardless of `[users]`. |
| <a id="w309"></a>W309 | A `[users]` key in `.syscribe.toml` is not a valid username — the entry is ignored (excluded from the roster `E722` checks against). |
| <a id="w310"></a>W310 | A `done` `PlanningItem`'s `achieves:` Requirement hasn't met the verification bar `validate` already applies to it directly on its own file — an active `TestCase` for a leaf Requirement, an active integration-level (`L3`/`L4`/`L5`) `TestCase` for a parent one (mirrors `W002`/`W305` exactly, just scoped to the specific `PlanningItem` about to claim `done` — a distinct finding, not a duplicate, since it lands on the `PlanningItem`'s own file). Never fires for `todo`/`in_progress`/`blocked`, and never re-flags an `E714`/`E715` target. |
| <a id="w311"></a>W311 | Two `PlanningItem`s that are both "active" (`status: in_progress`, or explicitly claimed via `claimedBy:` and the claim not older than `[agents] claim_ttl`, default 24h) share an `achieves:` Requirement, or an `evidence[].path` resolving to the same repo-relative path — very likely two agents about to (or already) step on the same work. Fires once per overlapping pair, per overlap kind, attached to the lexically-first item's file (by stable id). |
| <a id="e724"></a>E724 | `questions:` is not a list of mappings, or an entry lacks `id`/`text` or has an `id` that is not `Q<n>`, or its `answerBy` is not `human · any` (an unrecognised value counts as `human` until fixed). |
| <a id="e725"></a>E725 | Two `questions:` entries on one item share an `id`. |
| <a id="e726"></a>E726 | A question's `status` is absent or outside `open · answered · deferred`. |
| <a id="e727"></a>E727 | A question is `answered` but has no non-empty `answer`. |
| <a id="w317"></a>W317 | An item at `status: done` has an `open` question — answer or defer it. |
| <a id="w318"></a>W318 | A `questions:` field on an element that is not a `PlanningItem` — ignored there; move it to the PlanningItem that owns the decision. |
| <a id="w323"></a>W323 | A question reserved to a person (`answerBy: human`, or the `[agents] human_only_answers` default) carries an answer an agent wrote — `answeredBy` matches `[agents] actors`, or the commit that last changed the answer is agent-made. Unattributable answers (uncommitted, no git) raise nothing. Fix: a person confirms the answer with `set <PI> question.answer <Qn> text=… --as-human`, or the question says `answerBy: any`. |
| <a id="w319"></a>W319 | Opt-in, `[planning] require_testcase_evidence = true` (GH #456): a `status: active` TestCase that no `PlanningItem`'s `evidence: - ref:` names, by id or qualified name. Record it with `syscribe set <PI-id> evidence.add ref=<TC-id>`, or accept the existing gap with a finding baseline (`validate --write-baseline` / `--baseline-file`). `coverage --json` reports the same set as `testCasesWithoutPlanningEvidence`. |
| <a id="e728"></a>E728 | A non-waived `evidence: - commit:` entry is malformed (not 7–40 hexadecimal characters, or unquoted so YAML read it as a number — quote it), or — resolved against the git repository containing the model — unknown, an ambiguous abbreviation, or not a commit (GH #455). The message says which. With `repo: <dir>` (GH #588) the hash is resolved in that git repository (relative to the repository root) and the message names it; the `repo:` is itself `E728` when malformed (empty, absolute, `..`), not a directory, or not a git repository of its own — never a fall-back to the enclosing repository — and when it sits on an entry with no `commit:`. A `repo:` that does not exist (not checked out) is [`W334`](#w334) instead. Skipped when git is unavailable or the model is in no repository (a malformed hash or `repo:` is still reported). |
| <a id="w320"></a>W320 | Opt-in, `[planning] check_commit_paths = true` (GH #455): a resolving commit evidence entry touches none of the paths its item names (`evidence: - path:` entries; for each `evidence: - ref:` that element's file, `implementedBy:` and `sourceFile:`). An item naming no local path is not judged. |
| <a id="w321"></a>W321 | Opt-in, `[planning] require_commit_evidence = true` (GH #455): a leaf item at `status: done` names no resolving, non-waived commit as evidence. Add it with `syscribe set <PI-id> evidence.add commit=<sha>`. |
| <a id="w334"></a>W334 | A non-waived `evidence: - commit:` entry's `repo: <dir>` names a directory that does not exist — the repository is not checked out, normal in a partial checkout (GH #588). The message names the path. The commit cannot be checked, so it counts as evidence for `E719`/`W321` like an unchecked one. Everything else stays [`E728`](#e728): a bad hash, a malformed `repo:` (including `..`), one that exists but is not a directory or not its own git repository, `repo:` without `commit:`. Check the repository out, correct the path, or waive the entry with a `rationale:`; gate with `--deny W334` where every repository must be present. |
| <a id="e734"></a>E734 | `acceptance:` is not a list of mappings, or an entry has no non-empty `id` or `text`, or its `id` is not `A<n>` (GH #624, `ADR-SYS-PLANITEM-003`). Fix with `acceptance: [{id: A1, text: "…"}]` or `set <PI> acceptance.add text=…`. A guarded write that introduces it is refused. |
| <a id="e735"></a>E735 | Two `acceptance:` entries of one item share an `id` (an id is local to its item and never reused). A guarded write that introduces it is refused. |
| <a id="e736"></a>E736 | An `evidence:` entry's `criterion:` is not an `A<n>` string or a non-empty list of them, or names an id the item's `acceptance:` does not define (the message lists the defined ids). An entry with no `criterion:` raises nothing. A guarded write that introduces it is refused. |
| <a id="e737"></a>E737 | A `done` item that declares `acceptance:` (leaf or composite, nothing rolled up) has a criterion no evidence meets. A criterion is met by an entry naming it that is not waived and resolves as for [`E719`](#e719) — a `ref:` to a PlanningItem only once that item is `done` — or by a waived entry (shown as waived). One finding per item names each unmet criterion with its text and the `set <PI> evidence.add … criterion=<id>` command. `E719` is unchanged. `done` reports it as its `acceptance` check; `[agents] require_before_done = ["evidence"]` refuses `done` on it. |
| <a id="w335"></a>W335 | An `acceptance:` field on an element that is not a `PlanningItem` — ignored there; move the criteria to the PlanningItem that delivers the work (a product obligation belongs in a `Requirement`). |
| <a id="w322"></a>W322 | A malformed `[planning]` entry in `.syscribe.toml` (not a table, an unknown key, or a value that is not `true`/`false`); the entry is ignored and that gate stays off. |
| <a id="w315"></a>W315 | A `done` `PlanningItem` achieves a non-Requirement work product (`SafetyGoal`, `CybersecurityGoal`, `ADR`, `Argument`, `TestPlan`, `Baseline`) whose status is still `draft`/`review`/`proposed` |

`blockedBy:` is resolved permissively, like `evidence.ref:` — any model element, not restricted to `PlanningItem` — since an undecided `ADR` or any other unmet dependency is an equally legitimate blocker. It is graded the opposite way from `evidence:`: `status: blocked` with an **empty** `blockedBy:` raises nothing (being blocked needs no proof), while `status: done` on a leaf with no evidence does (`E719`).

`assignedTo:` is a plain username, not a cross-reference. Format (`E723`) is always checked; roster membership (`E722`) only when `[users]` (`<username> = "<display name>"` in `.syscribe.toml`) is non-empty — a value already flagged `E723` is not also reported as undeclared. `syscribe show <PI-id>` prints the declared display name alongside the username when the roster is configured.

`claimedBy:`/`claimedAt:` (issue #115) are advisory ownership markers, not validated fields in
their own right — `syscribe claim <PI-id> --by <agent-id>` sets both (refusing on an already-
`done` item, or one already claimed by a *different* claimant), `syscribe release <PI-id>`
clears both regardless of `status:`. Both are visible in `show <PI-id>` and
`list PlanningItem --json`. `W311` is the validator-side counterpart: it fires whether or not
anything was ever actually claimed, since `status: in_progress` alone already signals active work.

No dedicated CLI subcommand or MCP tool — queried via the generic `list`/`show`/`ls`/`find`/`refs` commands; written via the generic MCP element tools. See `examples/planning-item/` for a worked example.

## User-defined element types (E770, E771, W770–W772, §12.10a, ADR-SYS-USERTYPE-001)

A project declares its own element types in `[types.<Name>]` tables of the model-root `.syscribe.toml`: identity (`idPrefix`), lifecycle (`statuses`), typed fields under `custom_fields:`, admitted `links` and `traceLinks`. **Active only when `[types]` is declared.** See the [User Types guide](../model-guide/user-types.md); `syscribe -m <root> types` lists the vocabulary.

| Code | Condition |
|---|---|
| <a id="w770"></a>W770 | A `[types.<Name>]` declaration is malformed — name not UpperCamel or reusing a built-in type, link type or another declared name; `idPrefix` malformed or already taken; bad `statuses`, `links`, `traceLinks` (only `satisfies`, `refines`, `allocatedTo`, `dependsOn`), `sysmlKind`, `home`, `renamedFrom`, `renamed`, or a field's `type`/`values`/`unit`/`range`/`pattern`/`default`. The whole declaration is ignored (its elements then raise `E005`). An unknown key is also `W770` (key ignored). |
| <a id="e770"></a>E770 | A `custom_fields:` value is not of the declared field type (string, integer, number in a convertible unit, boolean, `YYYY-MM-DD` date, RFC 3339 date-time, enum value, username), is out of `range`, does not match `pattern`, or is a list on a non-list field. |
| <a id="e771"></a>E771 | A `links:` key the declaration's `links` does not admit, or a built-in relationship field its `traceLinks` does not admit. |
| <a id="w771"></a>W771 | An undeclared `custom_fields:` key (unless `openFields = true`; `mg_*` exempt), or a top-level field that is neither common nor admitted. Replaces `W047` on these elements. |
| <a id="w772"></a>W772 | A former type, field or status name (`renamedFrom`, `renamed`); accepted, rewritten by `types migrate`. |

Built-in codes widened for declared types: `E005` lists the declared types; `E004` (absent `id`/`name` on an id-identified type, absent `required` field without `default`); `E006`/`E101` (id grammar and uniqueness for `idPrefix` and its `[ids.prefixes]` extras); `E007` (status outside `statuses`); `W046` (a declared id-identified type is a valid `[ids.prefixes]` key); `E318`, `[linkTypes]` `sourceTypes`/`targetTypes` (declared names accepted).

## Recurring checks and expiry dates (E780–E782, W780–W783, I780, I781, ADR-SYS-RECUR-001)

`recurs:` makes a TestCase, PlanningItem, ReviewRecord or an element of a `[types]` type declared `recurs = true` fall due again; `completions:` logs its occurrences; `expires = true` on a declared date field, `calibrationDue` and `ResidualRisk.expires` are expiry dates. Shape codes are raised by every `validate`; the agenda codes only under `validate --as-of <date>` — plain `validate` reads no clock — never on a `draft` element. See the [Recurrence guide](../model-guide/recurrence.md) and `syscribe help due`.

| Code | Condition |
|---|---|
| <a id="e780"></a>E780 | `recurs:` malformed: not a single-unit ISO 8601 period nor a recognised word, a map without `every:` or with an unknown key, an `on:` that does not fit the unit, a bad `since:`/`until:`; or a malformed `[due]` entry in `.syscribe.toml`. |
| <a id="e781"></a>E781 | A `completions:` entry malformed: no/bad `date:`, `outcome:` not `done`/`skipped`/`failed`, `by:` not a username (or not on the `[users]` roster), bad `evidence:`, unknown key. |
| <a id="e782"></a>E782 | A ReviewRecord's `repeats:` does not resolve to another ReviewRecord, or its chain cycles or ends without `recurs:`. |
| <a id="w780"></a>W780 | `--as-of`: a recurring element is overdue (past due plus `grace:`) or never done with no `since:`. |
| <a id="w781"></a>W781 | `--as-of`: an expiry date has passed on an element in an active status. |
| <a id="w782"></a>W782 | `--as-of`: the done date of a recurring element cannot be determined. |
| <a id="w783"></a>W783 | `--as-of`: a TestEnvironment's `calibrationDue` has passed while `calibrationStatus: valid`. |
| <a id="i780"></a>I780 | `--as-of`: a recurring element is due, or due soon (within `lead:`, else `[due] within`). |
| <a id="i781"></a>I781 | `--as-of`: an expiry date falls within its lead. |

## User-defined link types (E630–E636, W630, W631, §12.10, ADR-SYS-LINKTYPE-001)

A project declares its own relationship types in `[linkTypes.<name>]` tables of the model-root `.syscribe.toml`, and elements author instances under a `links:` map (`<type>: <ref | [refs]>`, resolved like `satisfies:`). **Active only when `[linkTypes]` or `links:` is used** — a model with neither is unaffected. See the [Link Types guide](../model-guide/link-types.md).

| Code | Condition |
|---|---|
| <a id="e630"></a>E630 | A `links:` key is not a declared (valid) link type. The message lists the declared types (or says none are declared and how to declare one) — run `syscribe -m <root> link-types`. |
| <a id="e631"></a>E631 | `links:` is not a mapping, or a key's value is neither a string nor a list of strings. |
| <a id="e632"></a>E632 | A `links:` reference does not resolve to any element (by stable id or qualified name). |
| <a id="e633"></a>E633 | The link type declares `sourceTypes` and the element holding the link is not one of them. |
| <a id="e634"></a>E634 | The link type declares `targetTypes` and a resolved target is not one of them (the target is named). |
| <a id="e635"></a>E635 | More targets than the link type's `cardinality` upper bound. |
| <a id="e636"></a>E636 | A cycle (including a self-link) formed solely by links of an `acyclic = true` type — once per cycle, naming its members. |
| <a id="w630"></a>W630 | A `[linkTypes.<name>]` entry is malformed — bad or colliding name/`inverse`, unparseable `cardinality`, non-zero lower bound without `sourceTypes`, unknown element type in `sourceTypes`/`targetTypes`, unsupported `extends`, `relax`/`coverage` without `extends`, or a `relax` code not relaxable for the base. The whole entry is ignored (its uses then raise `E630`). An unknown key inside an entry is also `W630` (the key is ignored). |
| <a id="w631"></a>W631 | A non-`draft` element whose `type:` is in the link type's `sourceTypes` holds fewer targets than the `cardinality` lower bound (opt-in; `--deny W631`). |
| <a id="w632"></a>W632 | A malformed `[traceability]` entry in `.syscribe.toml` (unknown key; `require_breakdown_adr`/`require_amendments`/`require_reviewed_links` that is not `true`/`false`; `unattributed_links` that is not `"counted"`/`"uncounted"`, or `"uncounted"` without `require_reviewed_links`); the entry is ignored and the default kept (`E310` stays in force, `W324` stays off) |

A type with `extends = "satisfies" | "verifies" | "derivedFrom" | "refines"` is also checked by every rule of its base link, minus the codes it lists in `relax` — `satisfies` → `E312`, `E313`; `verifies` → `E104`; `derivedFrom` → `E105`, `E310`, `W303`; `refines` → `E316`. Relaxation never applies to the built-in field itself. Custom links participate in suspect-link detection (`W090`) unless the type sets `suspect = false`.

## Multi-repository composition (E510–E515, W510–W512, W514, §14)

A model composes peer repositories declared in the `[repos]` table of the model-root `.syscribe.toml` and imports their namespaces via `repoImports:` on a Package `_index.md`. Cross-repo `verifies:`/`derivedFrom:`/`satisfies:`/`allocatedTo:` (and structural `supertype:`/`typedBy:`/`subsets:`/`redefines:`) references resolve against the local model first, then each loaded repo in declaration order (by global stable ID, peer qualified name, or a `repoImports:` mount path `<package>::<as>::X`). **Active only when `[repos]` is configured** — single-repo models are unaffected.

| Code | Condition |
|---|---|
| <a id="e510"></a>E510 | Circular repo import — a repo transitively imports back into this model. |
| <a id="e511"></a>E511 | `repos.<alias>.path` is absent on disk and no `ref:` is configured. |
| <a id="e512"></a>E512 | A cross-repo `verifies`/`derivedFrom`/`satisfies`/`allocatedTo`/`supertype`/`typedBy`/`subsets`/`references`/`crosses`/`redefines` reference resolves in neither the local model nor any loaded repo (reported instead of the field's own unresolved-reference code). |
| <a id="e513"></a>E513 | `repoImports[].repo` names an alias not present in `[repos]`. |
| <a id="e514"></a>E514 | `repoImports[].qname` does not resolve to any element in the named repo. |
| <a id="e515"></a>E515 | Two repos export the same stable ID — the local model and a peer, or two different peer repos (the id namespace is global across the composition). |
| <a id="w510"></a>W510 | A repo in `[repos]` has no `ref:` — composition is not pinned to a reproducible snapshot (opt-in; `--deny W510`). |
| <a id="w511"></a>W511 | A peer repo's git `HEAD` has drifted from its configured `ref:` — checkout is not at the pinned snapshot. Never raised when drift cannot be determined (no git, not a work tree, ref unresolved). Opt-in; `--deny W511` for a CI reproducibility gate. |
| <a id="w512"></a>W512 | A peer repo's `path` is a **git submodule** of the composing model's repo, and its `ref:` resolves to a different commit than the gitlink the parent repo records — `.syscribe.toml` disagrees with `.gitmodules`. Independent of `W511` (gitlink pin vs ref, not checkout vs ref). Never raised when `path` is not a submodule. Opt-in; `--deny W512`. |
| <a id="w514"></a>W514 | A cross-repo reference given by trailing `::` segments ends the qualified name of more than one peer element (lists the candidates as `<alias>:<peer qname>`). It still counts as resolved (no `E512`) but is checked against none of them; write a mount path, the peer-native qualified name or a stable id (GH #541, REQ-TRS-REPO-006). |

## Foreign-format ingestion via stdio-subprocess plugins, and generators (E550–E554, W550–W554, E108, ADR-SYS-PLUGIN-002, ADR-SYS-GEN-001)

> **Reserved, never emitted:** `E530`–`E532` and `W530`–`W534` are reserved for the parked sandboxed-WASM plugin design (`ADR-SYS-PLUGIN-001`, never merged). No shipped code emits them; they stay unassigned so a future finding cannot be misattributed to that mechanism. Stdio plugins use their own range below.

A package `_index.md` may declare `foreignFormat: <alias>`, handing its subtree to an external
process named by the `[plugins.<alias>]` table of the model-root `.syscribe.toml`. Syscribe spawns
it, sends one JSON request on stdin, and reads one JSON `{elements, diagnostics}` envelope from
stdout; the elements are merged into the graph as ordinary `RawElement`s. **Active only when a
package declares `foreignFormat:`** — a model with none is unaffected.

| Code | Condition |
|---|---|
| <a id="e108"></a>E108 | Two elements — any origin (hand-authored, FMEA/TARA row explosion, SysML v2 ingestion, stdio plugin, or annotated source) — share a qualified name; the message names both files. |
| <a id="e550"></a>E550 | `[plugins.<alias>].command` cannot be resolved — not found on `PATH`, or (given as a path) does not exist / is not executable. |
| <a id="e551"></a>E551 | A package declares `foreignFormat: <alias>` with no matching `[plugins.<alias>]` entry in `.syscribe.toml`. |
| <a id="e552"></a>E552 | A plugin's `kind` does not match its use: a `foreignFormat:` package names a `[plugins.<alias>]` entry whose `kind` is not `foreign` (the default), `ingest-results --format plugin:<alias>` / `plugins run` names an entry that is not a results plugin (`kind = "results"`), `generate <alias>` names an entry that is not a generator (`kind = "generator"`), or the `kind` is unknown (REQ-TRS-RESPLUG-001, REQ-TRS-PLUGIN-002) |
| <a id="e553"></a>E553 | A results plugin could not be used by `ingest-results --format plugin:<alias>`: no `[plugins.<alias>]` entry, the report cannot be read, the command was not found, failed to start, timed out (`timeout_ms`), exited non-zero, wrote an invalid envelope or no records, or returned records the record validator rejects. Nothing is written (REQ-TRS-RESPLUG-001) |
| <a id="e554"></a>E554 | A generator could not be used by `generate <alias>`: no `[plugins.<alias>]` entry, the command was not found, failed to start, timed out (`timeout_ms`), exited non-zero or wrote an invalid response; a returned path is absolute, has a `.`/`..`/empty segment or a backslash, is repeated, is the manifest, or leads through a symbolic link; a `sources` entry names no element that was sent; the output directory contains the model; a write is refused (`[agents] protected_paths`); or the manifest cannot be read. Nothing is written (REQ-TRS-PLUGIN-002) |
| <a id="w550"></a>W550 | Plugin process execution failed — spawn error, non-zero exit, I/O error, or killed after exceeding `timeout_ms`. That package contributes zero elements this run. |
| <a id="w551"></a>W551 | The plugin's stdout was not a well-formed envelope JSON object, or the plugin self-reported its own parse diagnostics (folded into this one finding). |
| <a id="w552"></a>W552 | One element's frontmatter did not deserialize cleanly — that element dropped, siblings kept. |
| <a id="w553"></a>W553 | One element's `type:` is not a recognised element type — that element dropped. |
| <a id="w554"></a>W554 | Opt-in (`validate = true` on a `kind = "generator"` entry): a generated file named in `<out>/.syscribe-generated.json` was edited by hand or is missing, a source element changed (suspect projection hash) or no longer exists since generation, or the manifest is missing or unreadable. Read from the manifest alone — the generator is not run; `generate <alias> --check` also compares fresh output. Not reported by `validate --config` (REQ-TRS-PLUGIN-003) |

A plugin failure never aborts the rest of `validate` — it downgrades only that package's
contribution, the same graceful-degradation posture multi-repo composition's `RefState::Unknown`
and native SysMLv2 ingestion's `W541` already established. Gate CI on any of these with `validate
--deny W550`, etc. `E108` is origin-agnostic — the sibling of `E101` (duplicate id) for qualified
names — and fires regardless of which pass produced the collision.

Cross-references between a plugin-synthesized element and the native model resolve in both
directions with no special handling: a plugin-emitted element's `satisfies:`/`derivedFrom:`/
`allocatedTo:`/`typedBy:`/`supertype:` pointing at a native id/qname, or a native element's own
field pointing back into a plugin-emitted qname, both resolve like any other reference. The one
exception is `verifies:` (`E104`, above) — a plugin-synthesized element only qualifies as a legal
target when it is one of the fixed requirement/architecture-shaped kinds.

A stdio plugin is a plain OS subprocess with **no sandbox**: configuring `[plugins.<alias>].command`
means trusting that command, the same trust level already accepted for `[plantuml] jar`/`plantuml`
on `PATH` and the `[remote]` `sh -c` hook. See `docs/model-guide/stdio-plugins.md` and
`ADR-SYS-PLUGIN-002` for the full wire protocol and trust-model rationale.

## Annotated-source ingestion (E560, E561, W560–W563, ADR-SYS-ANNOTATE-001)

A package `_index.md` may declare `annotationFormat: <label>` with inline `marker:` (a regex),
`include:` and `exclude:` (globs); Syscribe scans the matched source files for comment blocks
starting with the marker and parses each block with the ordinary frontmatter schema. **Active
only when a package declares `annotationFormat:`**. See the
[annotated-source guide](../model-guide/annotated-source.md).

| Code | Condition |
|---|---|
| <a id="e560"></a>E560 | A package declares `annotationFormat:` without a non-empty `marker:` regex and a non-empty `include:` glob list, or the `marker:` regex does not compile; no scanning happens |
| <a id="e561"></a>E561 | A marker comment block is not valid YAML |
| <a id="w560"></a>W560 | A marker block is valid YAML but not a legal element (it does not deserialize into the frontmatter schema); the block is skipped |
| <a id="w561"></a>W561 | A marker block has no content, no `type:` (or an unrecognised one), or no identity (`id:` or `name:`); the block is skipped |
| <a id="w562"></a>W562 | `annotationFormat:` is set alongside `foreignFormat:`/`sysmlSubmodel:` on the same package; annotation scanning is skipped for that package |
| <a id="w563"></a>W563 | An annotated element's `implementedBy:` was auto-filled from the marker's own source location (advisory; set `implementedBy:` explicitly to silence) |

Annotation-synthesized elements take part in `E108` and in the `E104` widening above, exactly
like plugin-synthesized ones.

## Imported requirements and overlays (E570–E574, W570–W572, ADR-SYS-OVERLAY-001)

A package `_index.md` may declare `importedFrom: <label>`: every element file in its subtree is then a
read-only *base file* holding only source-owned fields (`type`, `id`, `name`, body, `extRef`,
`sourceStatus`, `origin`). Local fields live in a separate `type: Overlay` file (`overlays: <id | package
qname>`, `baseHash:`, local fields, body = local notes) that the walker merges into the base at load
time, add-only. When no overlay sets `status`, the merged element is `draft`. Findings about an imported
element are reported on its overlay, except source-content codes (`E001`, `E002`, `E006`, `E012`, `E023`,
`W042`, `E101`, `E108`, `W572`), which stay on the base with the hint "fix in <label> and re-import".
`W324` is judged on the overlay's own history and local fields. **Active only when a package declares
`importedFrom:` or a `type: Overlay` file exists.**

| Code | Condition |
|---|---|
| <a id="e570"></a>E570 | A `type: Overlay` file has no `overlays:` field, or its target matches nothing (matched exactly by stable id, or by qualified name for a package; no trailing-segment matching) — including a requirement pruned from the source. The overlay is not merged |
| <a id="e571"></a>E571 | An overlay's target is not a `Requirement` or `Package` base file in an `importedFrom:` package: a native element (edit it directly), another element type, or a `[repos]` peer element (not supported in phase 1). The overlay is not merged |
| <a id="e572"></a>E572 | An overlay sets a source-owned field (`type`, `id`, `name`, `extRef`, `origin`, `sourceStatus`) or `importedFrom`; that field is ignored and the rest of the overlay is merged |
| <a id="e573"></a>E573 | Two or more overlays name the same target; each names the others and neither is merged |
| <a id="e574"></a>E574 | A base file (an element file in an `importedFrom:` package subtree) carries a local field, judged on the keys written in the file — move it into the element's overlay, or run `import-reqif --adopt <package>` |
| <a id="w570"></a>W570 | Stale overlay: the base (`type`, `id`, `name`, `extRef`, body) changed since the overlay's `baseHash` was recorded; review the local fields, then `overlay accept`. Draft-suppressed on the merged status; an overlay with no `baseHash` is silent; gate with `--deny W570` |
| <a id="w571"></a>W571 | An overlay sits inside an `importedFrom:` subtree, where a re-import could overwrite or delete it |
| <a id="w572"></a>W572 | A malformed `importedFrom:` value (empty or not a string — the field is ignored and the subtree is not imported) or `origin:` block (not a map, an unknown key, a non-string value — the block is ignored) |

## Native SysML v2 submodel ingestion (W540–W544, ADR-SYS-SYSMLV2-001)

A package marked `sysmlSubmodel: true` is populated from the `.sysml`/`.kerml` files in its
subtree. See the [SysML v2 submodel guide](../model-guide/sysmlv2-submodel.md).

| Code | Condition |
|---|---|
| <a id="w540"></a>W540 | A nested `_index.md` (or other stray `.md`) inside a `sysmlSubmodel:` subtree is ignored — nested files carry no namespace meaning there |
| <a id="w541"></a>W541 | A `.sysml`/`.kerml` file in a `sysmlSubmodel:` subtree could not be read, or failed to parse as SysML v2/KerML; its content is skipped |
| <a id="w542"></a>W542 | An ingested `allocation` usage's `allocate` endpoint chain was truncated to its deepest resolved prefix because a segment is neither declared on nor inherited (via `typedBy:`/`supertype:`) by the element reached so far (REQ-TRS-SYSMLV2-029) |
| <a id="w543"></a>W543 | Advisory: a `.sysml`/`.kerml` file in a `sysmlSubmodel:` subtree contains parsed constructs with no Syscribe mapping (`actor`, package-level `filter`, a KerML declaration, a `metadata` application whose `about` target does not resolve, a package declared with a qualified name, a `@SyscribeFeature` annotation that becomes no `appliesWhen:` (`@SyscribeFeature with no effect`, REQ-TRS-SYSMLV2-118), an `other package member` such as a package-level `connect`/`ref`/`succession`, an unresolved package-level `satisfy`/`include`, a body member with no target such as a `sub-state member`, `case action member`, `constraint body member`, `reference subsetting`, `allocation end name`, a `require constraint` or `frame` in a requirement body, a `calc action member`, a `bind` or `action body metadata` in an action body, a feature `value expression` that is a bare name or has no text form, an `enumeration literal member` such as a literal's typing or doc, …); raised once per file with per-kind counts, and the constructs are not ingested (REQ-TRS-SYSMLV2-030/-097/-098/-100/-110/-112/-116) |
| <a id="w544"></a>W544 | Advisory: an ingested usage's multiplicity has integer bounds with lower greater than upper, a negative bound, or a non-integer numeric literal bound (REQ-TRS-SYSMLV2-066); name or expression bounds are not evaluated |

## Binding times (E750–E766, W750–W758, I750, ADR-SYS-BT-001)

The stage vocabulary behind `bindingTime:` is the built-in `compile < load < runtime`, refinable with `[bindingTimes.<name>]` tables in the model-root `.syscribe.toml` (keys `description`, `binder`, `after`, `before`; at least one of `after`/`before`). List it with `binding-times [--json]`.

| Code | Condition |
|---|---|
| <a id="e750"></a>E750 | `latestBindingTime:` is earlier than `bindingTime:` on a `FeatureDef` or one of its parameters — the binding window closes before it opens (§9.7) |
| <a id="e751"></a>E751 | A `Configuration`'s `bindingStage:` is not a stage of the effective binding-time vocabulary — `compile`/`load`/`runtime` plus any declared in `[bindingTimes]`; the Configuration is then checked as unstaged (§9.8) |
| <a id="e752"></a>E752 | A staged `Configuration` selects a feature (a `features:` entry of its own) or binds a parameter (a `parameterBindings:` entry) whose binding window does not contain its `bindingStage:` (§9.8) |
| <a id="e753"></a>E753 | A staged `Configuration` is `derivedFrom:` a staged base whose `bindingStage:` is **later** than its own (§9.8) |
| <a id="e754"></a>E754 | A `Configuration`, **staged or not**, sets a `<feature>.<param>` binding to a different value, or flips a feature selection, that the nearest `derivedFrom:` ancestor authoring it decided when that ancestor is **staged** — a staged decision is closed for every descendant (dropping `bindingStage:` does not reopen it), and listing the key in `overrides:` does not either (§9.8, GH #626) |
| <a id="e755"></a>E755 | A `parameterNarrowing:` entry is malformed, names no declared `FeatureDef` parameter, mismatches the parameter's kind (range vs `enumValues`), or **widens** the parameter's declared `range:`/`enumValues:` or an ancestor Configuration's narrowing (§9.8) |
| <a id="e756"></a>E756 | A `parameterBindings:` value lies outside what the parameter was narrowed to along the `derivedFrom:` chain (§9.8); `E205`/`E206` judge a value against the declaration, this against the narrowing |
| <a id="e757"></a>E757 | A required parameter (no default, not fixed) of a selected feature is unbound in a staged `Configuration`'s chain and its binding window closed **before** that Configuration's `bindingStage:` — no later stage can bind it; reported in place of `W017` (§9.8) |
| <a id="e758"></a>E758 | A staged `Configuration` closes the last valid completion: the choices made up to its `bindingStage:` (its effective selection restricted to features whose window opens no later) leave no valid configuration. Reported by `feature-check --deep` on the earliest Configuration of a `derivedFrom:` chain to do so; a staged Configuration with open features is judged by this instead of `E225` (§9.8) |
| <a id="e759"></a>E759 | A parameter's `fallback:` — the safe value for a missing or invalid late binding — lies outside the parameter's own `range:` or `enumValues:` (§9.7). Reported once each by `validate` and `feature-check` |
| <a id="e760"></a>E760 | `params check`: the values file has a key the contract does not — an unknown top-level key, feature toggle, feature or parameter (§9.8) |
| <a id="e761"></a>E761 | `params check`: the values file is not valid YAML, is not a mapping where one is expected, or a value has the wrong type for the parameter (§9.8) |
| <a id="e762"></a>E762 | `params check`: a required parameter of the contract is missing from the values file or is still an open `null` placeholder (§9.8) |
| <a id="e763"></a>E763 | `params check`: the values file's feature toggles, with what the Configuration has closed, break a feature rule (mandatory member, parent, group cardinality, `requires:`, `excludes:`), judged on the one effective selection with the evaluation `validate` uses; the message names the features and the code `validate` gives the rule (`E216`–`E220`, `E244`) (§9.8, REQ-TRS-BT-040) |
| <a id="e764"></a>E764 | `params check`: the values file's parameter values, with what the Configuration has closed, break a `parameterConstraints:` entry (derived parameters computed from the file's values); an entry that reads a value the file does not set is listed as undetermined instead (§9.8, REQ-TRS-BT-040) |
| <a id="e765"></a>E765 | A design element's effective `realisedAt:` (its own, else that of its `typedBy:` definition, else of the nearest `supertype:` that states one), or a build variable's build stage (`[variability] build_stage`, default `compile`), is **earlier** than the opening of the binding window of a feature or parameter it consumes in every product — a top-level conjunct of its effective `appliesWhen:` or of an entry's gate, a `{{Feature.param}}` placeholder (followed through `drives:`/`bindTo:` and `derivedFrom:`), a parameter whose `consumedBy:` names it or a path its `implementedBy:` covers, or a build variable's own feature or parameter: no product can decide the item while the realisation can still accept it. A declaration check, like `E229`; `realisedAt: runtime` never conflicts (§9.10a, ADR-SYS-BT-003) |
| <a id="e766"></a>E766 | A staged `Configuration` leaves a feature or parameter a present realisation consumes undecided at the realisation's stage — an open feature that leaves its gate undecided, or a parameter with a window reaching past the stage that no Configuration of the chain at that stage or earlier binds. Reported once, on the earliest `Configuration` of the `derivedFrom:` chain at or past the stage; not waivable. `build-config --config` refuses on it for a build variable (§9.10a, ADR-SYS-BT-003) |
| <a id="w752"></a>W752 | `validate --config` / `residual`: an element references a variant-retained one yet applies only where it does not (their `appliesWhen:` conditions can never hold together), so it relies on the absence of an element the staged projection keeps because its condition is still open (§9.8) |
| <a id="w753"></a>W753 | A non-draft requirement with a SIL/ASIL/CAL level is influenced — through its `appliesWhen:` or a `{{Feature.param}}` placeholder — by a feature or parameter bound at `load` or later, and no non-draft verifying `TestCase` lists it in `coversVariability:`. Opt-in (draft-suppressed, silent without binding windows); gate with `--deny W753` (§9.8) |
| <a id="w754"></a>W754 | A `TestCase`'s `coversVariability:` entry names no feature or parameter of the feature model (§9.8) |
| <a id="w755"></a>W755 | `params check`: as `E764`, for a `parameterConstraints:` entry with `severity: warning`; gate with `--deny W755` (§9.8, REQ-TRS-BT-040) |
| <a id="w756"></a>W756 | Opt-in (`[variability] residual_constraints = true`): a staged, non-draft `Configuration` leaves a constraint its open choices can break — a feature rule, or a `parameterConstraints:` entry breakable within the effective ranges of its open parameters or undecidable (`unknown`); the running system must enforce it. `residual --config` lists each with an example; gate with `--deny W756` (§9.8, REQ-TRS-BT-041) |
| <a id="w757"></a>W757 | A malformed `[variability]` entry in `.syscribe.toml` (unknown key, non-boolean `residual_constraints`, a `build_stage` naming no stage — the build stage stays `compile` —, an `interaction_coverage` that is not 1, 2 or 3, not a table); the entry is ignored (§9.8) |
| <a id="w758"></a>W758 | As `E765`, where the item's binding window contains the consumer's stage but reaches past it — a product that decides it later cannot reach the realisation. Dormant unless both the consumer and the item state a stage; draft-suppressed; gate with `--deny W758` (§9.10a, ADR-SYS-BT-003) |
| <a id="w750"></a>W750 | A `[bindingTimes.<name>]` entry is malformed — a name that is not a basic name or that redeclares a built-in stage, an unknown key, a non-string value, neither `after:` nor `before:`, a neighbour that is not a declared stage (or is itself ignored), a cyclic order, `after:` not earlier than `before:`, or the same position as another stage (see below). The entry is ignored whole; the rest of the vocabulary stays in force. |
| <a id="w751"></a>W751 | `params check`: the values file was generated from a different model state (its `projection-hash` header differs from the contract's), or carries none — regenerate it with `params export`; gate with `--deny W751` (§9.8) |

## Suspect links (W090, ADR-SYS-SUSLINK-001)

A trace-link source may store `traceBaselines:` — target id → content hash of the target's
normative projection (body + normative frontmatter, editorial fields excluded). **Opt-in:**
un-baselined links stay silent in `validate` and are listed only by `suspect list`. An element
with no `.md` of its own (a `foreignFormat:` plugin's, an `annotationFormat:` package's or a
`sysmlSubmodel: true` package's) keeps its baselines on the anchor `_index.md`, under
`elementBaselines: {<element qname>: {<target>: blake3:…}}` (GH #573). See
[Suspect links](../design/suspect-links.md).

| Code | Condition |
|---|---|
| <a id="w090"></a>W090 | Suspect link: a trace-link target's normative content changed since the source's `traceBaselines:` entry for it was captured (for an element with no file of its own, its anchor's `elementBaselines:` entry) — or the source text of a baselined `implementedBy: path#symbol` code symbol changed (GH #564). Review, then re-baseline with `suspect accept <src> <tgt>`. Gate with `--deny W090` |
| <a id="w097"></a>W097 | An anchor's `elementBaselines:` or `elementLinkProvenance:` entry is keyed by a qualified name that is not an element without a file of its own under that anchor — the element was renamed or removed, so the entry is never read (GH #573, #575). Remove the entry and baseline the element's links again with `suspect accept` (record their provenance again with `link-review`) under its current name. Gate with `--deny W097` |

## Item and question references (W092–W094, GH #453)

A Requirement body's top-level numbered items are citable: by position (`REQ-X#5`, legacy
`REQ-X item 5`) or, better, by a stable anchor written after the number
(`1. {#grant-keys} …` → `REQ-X#grant-keys`). PlanningItem questions are cited as
`PI-Y#Q31`. `validate` checks these references in every element body (outside fenced code);
`lint-docs` checks them in external Markdown. See
[Requirements — item anchors](../model-guide/requirements.md#item-anchors-and-references).

| Code | Condition |
|---|---|
| <a id="w092"></a>`W092` | Dangling item or question reference (missing anchor, item number out of range, missing question), or a duplicate / malformed `{#slug}` anchor in one Requirement. Fix the reference (`check-ref REQ-X#slug`) or the anchor A citation of a `[repos]` peer element's item or question is checked against the peer element, the finding on the local file (GH #546). |
| <a id="w093"></a>`W093` | An element past draft cites a question that is still `open`. Answer the question, or move the element back to `draft` |
| <a id="w094"></a>`W094` | An `answered` question is cited with "to confirm"-style wording in the same sentence (phrases configurable via `[references] open_markers`); also a malformed `[references]` table (including `copied_values` not `true`/`false`). Rewrite the sentence to state the answer. Advisory in `lint-docs` |

## Requirement quality lint and glossary (W110–W119, E130–E132, GH #586, ADR-SYS-REQLINT-001)

`syscribe req-lint` checks the obligation sentences of native Requirements for the wording ISO/IEC/IEEE 29148
asks a reviewer to question; a project glossary of `Term`s keeps defined words quiet. `validate` raises
W110–W118 only with `[reqLint] validate = true`, for statuses past `draft`. See
[Requirement lint and glossary](../model-guide/requirement-lint.md).

| Code | Condition |
|---|---|
| <a id="w110"></a>`W110` | A vague term (`clear`, `sufficient`, `fast`, `optimal`, …) in an obligation sentence of a Requirement. Not inside a glossary `Term`. Fix: state the observable property, define a Term, or waive it with a reason |
| <a id="w111"></a>`W111` | An escape or open-ended clause (`if possible`, `as appropriate`, `etc.`, `and/or`, …) in an obligation sentence |
| <a id="w112"></a>`W112` | A placeholder (`TBD`, `TBC`, `TBS`, `TBR`, `to be confirmed`) anywhere in the normative text |
| <a id="w113"></a>`W113` | `must`/`should` as the modal of an obligation — use `shall` (LSP quick fix) |
| <a id="w114"></a>`W114` | Opt-in: two or more `shall` in one sentence (one after `otherwise`/`else` is not counted) |
| <a id="w115"></a>`W115` | A bound (`at most`, `within`, `≤`, …) whose number has no unit |
| <a id="w116"></a>`W116` | Opt-in: an acronym that is not a glossary Term and is not expanded in the requirement |
| <a id="w117"></a>`W117` | A word a Term lists under `avoid:`, or a deprecated Term with a successor; the message names the preferred term |
| <a id="w118"></a>`W118` | An obligation sentence whose EARS class differs from the requirement's `earsPattern:` |
| <a id="w119"></a>`W119` | A malformed `[reqLint]` table or `lintWaivers:` entry, or a stale waiver that waives nothing |
| <a id="e130"></a>`E130` | A malformed `Term` (no name, empty definition, bad synonyms/avoid/acronym/status/replacedBy) or `Glossary` entry |
| <a id="e131"></a>`E131` | A word defined twice: two Terms share a name, synonym or acronym, or one Term's word is another's `avoid:`; a Glossary entry whose id is taken |
| <a id="e132"></a>`E132` | A malformed `earsPattern:` (not ubiquitous, event, state, unwanted, optional or complex) |

## Value references (E331, W095, W096, W098, GH #452; W333, GH #585)

An element body may state a design value by reference, `{{Elem.attr}}`, instead of copying the
number; `show` and `export-html` render the value and its unit. See
[Value references](../model-guide/value-references.md).

| Code | Condition |
|---|---|
| <a id="e331"></a>`E331` | A value reference does not resolve: unknown element, a basic name several elements share (lists their qualified names), unknown attribute (the message lists the attributes with a value), or an attribute with no single scalar value; in a state machine or a scenario step also a reference that cannot be read as an expression (a unit written after a value that carries one, GH #590; an attribute bound to a feature parameter reads as its placeholder instead, GH #601). Fix the element (id or full qualified name) or the attribute name |
| <a id="w095"></a>`W095` | Opt-in (`[references] copied_values = true`): a numeric literal in prose or a scenario equals the current value of an attribute of an element the holder links to. Whole tokens only; values below 10 and years ignored. Replace it with the suggested `{{Elem.attr}}`. Advisory in `lint-docs` |
| <a id="w096"></a>`W096` | A non-draft element states a previous value (from the git history of the attribute's file, capped by `[agents] audit_limit`) of an attribute of an element it links to: a stale copy. Update it or replace it with `{{Elem.attr}}` |
| <a id="w098"></a>`W098` | `lint-docs`: a value reference in an external document (`.tex`, `.typ`, `.adoc`, `.html`, `.txt`, read by `lint-docs` with the delimiters `[documents.delimiters]` gives the file type) does not resolve: unknown element, unknown attribute or feature parameter, or an attribute with no single value. A feature parameter that only lacks a value outside a Configuration is not reported. `render <file>` refuses the same reference as `E331` (GH #530, REQ-TRS-DOCREF-002) |

## Stale results (W091, REQ-TRS-RESJOIN-001)

A result recorded with `ingest-results --format records` is joined to its `TestCase` and stores a hash of that
TestCase and of each requirement it verifies, taken with the suspect-link projection (editorial fields excluded).
`validate` recomputes them. **Opt-in by data:** records ingested without hashes stay silent.

| Code | Condition |
|---|---|
| <a id="w091"></a>`W091` | Stale result: results recorded (`ingest-results --format records`) for a non-draft `TestCase` predate a change to the TestCase or to a requirement it `verifies:` (normative projection hash, as for `W090`; editorial fields and ordinary status changes do not count), or the requirement no longer exists. The verdict is unchanged and `trace` marks it `[stale]`. Re-run the test and re-ingest. Records ingested without hashes are silent. Gate with `--deny W091` |

## Release baselines (E520–E522, W520, ADR-SYS-BASELINE-001)

A `Baseline` (`BL-*`) seals a frozen scope of the model with an aggregate content hash and a
JSON manifest (`syscribe baseline create`). Whenever a `Baseline` exists, `validate` recomputes
the aggregate and grades drift by the baseline's `status:` — `released` is an error, `approved`
a warning, `draft` silent, `superseded` not checked.

| Code | Condition |
|---|---|
| <a id="e520"></a>E520 | A `status: released` `Baseline`'s frozen scope has drifted — the recomputed aggregate content hash no longer matches its `seal` |
| <a id="w520"></a>W520 | A `status: approved` `Baseline`'s frozen scope has drifted (the `approved` grade of `E520`) |
| <a id="e521"></a>E521 | A `Baseline`'s `seal.aggregateHash` disagrees with its JSON manifest — the seal was tampered with or the manifest is stale |
| <a id="e522"></a>E522 | A `Baseline`'s `supersedes:` names a baseline that resolves to no element |

## Hierarchical product-line composition (E516–E518, REQ-TRS-HPLE-001, ADR-SYS-HPLE-001)

A `Configuration` may declare `subConfigurations:` naming one or more other `Configuration` elements it consolidates — reachable locally or, in the common case, via a peer repo mounted through `[repos]` (§14). Each entry resolves like any other cross-reference: the local model first, then each loaded repo in declaration order. **Dormant unless some `Configuration` declares `subConfigurations:`** — a model with none anywhere is unaffected.

| Code | Condition |
|---|---|
| <a id="e516"></a>E516 | A `subConfigurations:` entry does not resolve to any element, locally or in a loaded peer repo (dangling). |
| <a id="e517"></a>E517 | A `subConfigurations:` entry resolves to a real element that is not a `Configuration`. |
| <a id="e518"></a>E518 | A `subConfigurations:` entry resolves to a `Configuration` that is not itself internally valid — a validation error already on it, such as `E216`–`E220`/`E244`, named in the message (local target) or found by validating it independently (peer target), the feature model it belongs to is void, or it is not a valid model of that feature model (`feature-check --deep`'s `E225`). Also raised, naming the exceeded bound, if a consolidation chain recurses past a fixed depth (`HPLE_MAX_DEPTH`) — a defense against a circular `subConfigurations` chain across repos (a genuine cycle here almost always also trips `E510`, since it requires the underlying `[repos]` tables to point at each other too). |

For a peer entry, `E518` genuinely walks and parses that repo's model (not just the existence-only qname/id index `[repos]` otherwise uses) and validates it independently, so "internally valid" means what it says — a peer `Configuration` with its own validation errors, or that fails its own SAT check, is caught, not just confirmed to exist by name.

### Cross-tier `parameterBindings:` (E519, E523, REQ-TRS-HPLE-002/003)

A `Configuration.parameterBindings:` dotted key resolves through `subConfigurations:` at any depth, using the parameter's ordinary, already-mounted qname — a local target's `FeatureDef`s are already visible (same model, one shared feature model per repo, so `E203`/`E204`/`W017` already apply unchanged); a peer target's are genuinely loaded and parsed (mirroring `E518`'s peer walk). The usual per-parameter checks (`E204` fixed, `E205` range, `E206` enum, `W027` runtime `bindingTime:`) apply identically whether the target is local or transitively resolved; **`E203`** (feature not selected) stays scoped to a `Configuration`'s own local selection — a transitively-reached parameter's selection state is checked against its own owning tier instead, via `E519` below.

| Code | Condition |
|---|---|
| <a id="e519"></a>E519 | A transitively-resolved `parameterBindings:` entry targets a `FeatureDef` that the peer `Configuration` owning it does not itself select — the cross-tier extension of `E203`. |
| <a id="e523"></a>E523 | A transitively-resolved `parameterBindings:` entry double-binds a parameter some nearer tier on the path down to it — local or peer, the owning tier itself or an intermediate consolidator — already supplies via its own `parameterBindings:`. A parameter may legally be closed by exactly one tier along the chain from where it's declared open up to wherever it's finally supplied; only supplying it twice is illegal. |

Dormant under the same condition as `E516`–`E518` (some `Configuration` declares `subConfigurations:`), and further gated to bindings that actually resolve transitively — a purely local hierarchy never triggers `E519`/`E523` (its `FeatureDef`s stay governed by ordinary `E203`).

### Cross-tier feature constraints and the lower-tier interface (E524, E525, REQ-TRS-HPLE-006/009)

An upper tier's `requires:`/`excludes:`/`crossTreeConstraints:` may name a `FeatureDef` of a lower tier it consolidates through `subConfigurations:` (peer-native qualified name, `FEAT-*` id or `repoImports:` mount path); it is judged against the selections of the consolidated `Configuration`s (`E219`/`E220`, `feature-check --deep` `E225`). Only the consolidating repository reports these findings. A lower tier may publish an interface with `exports:` on a `Package`/`LibraryPackage` `_index.md` (the nearest enclosing package declaring one governs its subtree; a model with none exposes everything) (`ADR-SYS-HPLE-002`).

| Code | Condition |
|---|---|
| <a id="e524"></a>E524 | (consolidating repository) A `requires:`/`excludes:`/`crossTreeConstraints:` entry names a lower-tier `FeatureDef`, or a `parameterBindings:` key names a lower-tier parameter, that the lower tier's governing `exports:` does not list. The message lists what that `exports:` offers. References within one model, `drives:` and `subConfigurations:` entries are never checked against `exports:` |
| <a id="e525"></a>E525 | (the declaring model) A package's `exports:` is not a list of strings, or an entry is not a `FeatureDef` (qualified name or `FEAT-*` id) or a dotted `<FeatureDef>.<param>` that resolves, or it resolves outside the declaring package's subtree |

### Open-parameter completeness across a consolidated subtree (W513, REQ-TRS-HPLE-004)

For a `Configuration` with `subConfigurations:`, the transitive closure of every `isRequired: true`, no-`default:` parameter — of every `FeatureDef` actually selected anywhere in the subtree, at any depth — that remains unbound after applying every `parameterBindings:` entry from that `Configuration` down through every tier already resolved beneath it.

| Code | Condition |
|---|---|
| <a id="w513"></a>W513 | A parameter is selected, required, has no default, is not `bindingTime: runtime` (REQ-TRS-PARAM-004's carve-out, mirroring `W017`), and no tier along the path — this `Configuration` itself, an intermediate consolidator, or the owning tier — supplies it. |

**Opt-in and `--deny`-gateable, never a hard error** — following the same posture as `W510`/`W511`/`W512`/`W023`/`W090`. An open required parameter at an intermediate tier is not a defect on its own; it is the mechanism by which staged, multi-party configuration across independently-developed product lines works. Only the repo actually positioned as the point of final assembly can correctly decide, via its own CI's `--deny W513`, that "still open" now means "genuinely incomplete." Dormant for a purely local `subConfigurations:` chain (one shared feature model per repo has no "some tier's job to eventually decide" concept — an unbound required local parameter there is already `W017`, unconditionally).

## Build-system integration (E050, W050, §9.10a)

A `FeatureDef` or `Configuration` may declare `buildExports:` mapping selected features to build-system variables, with `buildOverrides:` resolving conflicts. **Opt-in** — the pass runs only when at least one element declares `buildExports:` or `buildOverrides:`.

| Code | Condition |
|---|---|
| <a id="e050"></a>E050 | Two selected features export the same `buildExports` variable name and the conflict is not resolved by `buildOverrides:` |
| <a id="e251"></a>E251 | A `CalculationDef` with `buildVar:` cannot be evaluated for the Configuration `build-config` was asked for (unresolved input, cycle, domain error, a fractional result for an `integral: true` calculation, a missing parameter value) |
| <a id="w050"></a>W050 | A selected feature contributes no build variable (no `buildExports:` and no parameter with `buildVar:`). Catalogued but **not currently emitted**: the resolver computes it, but no command surfaces it, so `--deny W050` cannot gate it |

## Allocation errors (E500–E503)

| Code | Condition |
|---|---|
| <a id="e500"></a>E500 | Feature with `type: Allocation` has `allocatedFrom:` that does not resolve |
| <a id="e501"></a>E501 | Feature with `type: Allocation` has `allocatedTo:` that does not resolve |
| <a id="e502"></a>E502 | `allocatedFrom:` entry (on any element) does not resolve to a known element |
| <a id="e503"></a>E503 | `allocatedTo:` entry (on any element) does not resolve to a known element |

## Declarative derive errors (E504–E506) table views (E507) and documents (E508)

Emitted by the `derive:` evaluator (`crates/syscribe-model/src/derive.rs`, REQ-TRS-DERIVE-004/005).

| Code | Condition |
|---|---|
| <a id="e504"></a>E504 | Cyclic dependency between `derive:` fields — a field reads itself directly (`a: self.a + 1`), through other entries of its block, or through other elements (`elements["Q"].f`, `children`/`parent` aggregates). Reported once on every participating element, naming the cycle ("derive: cyclic dependency X.a → Y.b → X.a"); the cyclic fields are not evaluated. Previously reserved and unimplemented (GH #141) |
| <a id="e505"></a>E505 | A `derive:` formula does not parse ("derive formula parse error for field '…'"), the `derive:` value is not a mapping, or a formula value is not a string; the field is left unevaluated |
| <a id="e506"></a>E506 | A `derive:` formula's `elements["QName"]` names no element ("derive: element '…' not found in model"); the field evaluates to null. The model-root-name hint applies |
| <a id="e507"></a>E507 | A `View`/`ViewDef` table declaration is malformed (GH #531, REQ-TRS-VIEWTAB-003): `columns:` is missing, empty or not a list; a column is neither a field name nor a map with exactly one of `field:`/`tagPrefix:`, or has an unknown key or `align`; `rows:`, `where:`, `caption:`, `label:` or `nest:` is not a non-empty string; `sort:` is not a field name or a list of them; a `marks:` entry lacks `when:`/`symbol:`; a `where:`/`when:` clause is not `<field> == <value>`, `<field> != <value>` or `<field>`; or `nest:` is combined with `rows:`. `view render` refuses the view |
| <a id="e508"></a>E508 | A `Document` declaration is malformed (GH #532, REQ-TRS-DOCGEN-002): `template:` is missing; `template:`, `rendered:`, `version:`, `audience:` or `config:` is not a non-empty string; `artefacts:` is not a path or a list of paths; or `config:` does not resolve to a `Configuration`. `doc build` refuses the document |

Derived fields evaluate in dependency order, so a field always sees the computed value of every derived field it reads. `derive:` is a recognised frontmatter field and never raises `W047` (GH #141).

The derive pass previously emitted `E501`/`E502` and reserved `E500`, colliding with the Allocation codes; since GH #127 the two families are disjoint.

## Structural warnings (W500–W505, W930)

| Code | Condition |
|---|---|
| <a id="w500"></a>W500 | `viewpoint:` on View does not resolve to a ViewpointDef |
| <a id="w501"></a>W501 | `exhibitsStates:` entry does not resolve to any known element |
| <a id="w502"></a>W502 | `expose:` entry on View does not resolve to any known element, or is a wildcard (`X::*`) over a view, which has no members — a leading `::` names a target from the model root (GH #534) |
| <a id="w504"></a>W504 | A `View`/`ViewDef` table declaration names a field no row can have (GH #531, REQ-TRS-VIEWTAB-003): a column, a `sort:` key, `nest:`, or a field of a `where:`/`marks:` condition that is not a frontmatter field, `custom.<key>`, a computed field (`ref`, `qname`, `summary`, `body`, `verifiedBy`, `satisfiedBy`, `derivedChildren`, `openQuestions`) or, with `rows:`, a key of the list's entries; also a `rows:` list that none of the exposed elements carries |
| <a id="w505"></a>W505 | A non-draft `Document` names a `template:` that does not exist on disk (GH #532, REQ-TRS-DOCGEN-002); paths resolve like a TestCase's `sourceFile` (`repo:`, `model:`, bare = model root) |
| <a id="w930"></a>W930 | A `features:` entry on a **non-`Allocation`** element declares an allocation (a feature-level `type: Allocation`, or an `allocatedFrom:`/`allocatedTo:` key). §12.9 recognises the features form only on a standalone `type: Allocation` element, so the entry contributes **no** allocation edge (not in `matrix --allocations`, `E314`, `W034`, the derived `allocatedFrom`); use `allocatedTo:` on the source or move it to an `Allocation` element (GH #142). Its endpoints are still resolution-checked (`E500`/`E501`) |
| <a id="w503"></a>W503 | The **same** allocation edge `source → target` is declared by **more than one** form — an `allocatedTo:` on the source, a standalone `Allocation` element, or a legacy authored `allocatedFrom:` on the target — redundant; use one form (§12.9, `REQ-TRS-ALLOC-001`) |

## Documentation warnings (W600–W601)

| Code | Condition |
|---|---|
| <a id="w600"></a>W600 | PartDef or Part has an empty documentation body |
| <a id="w601"></a>W601 | ActionDef or Action has an empty documentation body |

## Safety / ASPICE warnings (W701–W703, W807, W029)

These warnings apply to requirements carrying safety integrity level fields (`asilLevel`, `silLevel`, `dalLevel`).

| Code | Condition |
|---|---|
| <a id="w701"></a>W701 | Requirement with `asilLevel: B`, `C`, or `D` has no `verificationMethod` — add `test`, `inspection`, `analysis`, or `demonstration` |
| <a id="w702"></a>W702 | Requirement with `asilLevel: D` has no active TestCase at `testLevel: L5` (HIL) — ISO 26262-6 §9 requires hardware-in-the-loop testing for ASIL D |
| <a id="w703"></a>W703 | Both `asilLevel` (ISO 26262) and `dalLevel` (DO-178C) are set on the same element — these are different standards; pick one or document the mapping |
| <a id="w807"></a>W807 | `Requirement` with `derivedFromCybersecurityGoal` has no `verificationMethod` — security-derived requirements must specify how they will be tested or inspected |
| <a id="w029"></a>W029 | Non-draft requirement with an integrity level (`silLevel`/`asilLevel`) declares a `wcet:` claim but no **active measuring** TestCase verifies it (testLevel `L5`, or tagged `timing`/`wcet`). The timing-evidence analog of `W702`. Gate with `--deny W029`. Query timing claims with `list --has-wcet`. |

## Tier 2 safety element errors (E800–E830)

Tier 2 element types support ISO 26262 HARA and ISO/SAE 21434 TARA workflows. Each type carries a stable opaque ID and required fields validated at parse time.

### HazardousEvent (E800–E804, E833–E836)

| Code | Condition |
|---|---|
| <a id="e800"></a>E800 | `id`, `name`, or `status` is absent |
| <a id="e801"></a>E801 | `severity` is not one of `S0 · S1 · S2 · S3` (ISO 26262 HARA) |
| <a id="e802"></a>E802 | `exposure` is not one of `E0 · E1 · E2 · E3 · E4` (ISO 26262 HARA) |
| <a id="e803"></a>E803 | `controllability` is not one of `C0 · C1 · C2 · C3` (ISO 26262 HARA) |
| <a id="e804"></a>E804 | `id` does not match `HE-*` pattern (`^HE(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `HE-001` is invalid) |
| <a id="e833"></a>E833 | `consequence` is not one of `Ca · Cb · Cc · Cd` (IEC 61508 risk graph) |
| <a id="e834"></a>E834 | `freqExposure` is not one of `Fa · Fb` (IEC 61508 risk graph) |
| <a id="e835"></a>E835 | `avoidance` is not one of `Pa · Pb` (IEC 61508 risk graph) |
| <a id="e836"></a>E836 | `demandRate` is not one of `W1 · W2 · W3` (IEC 61508 risk graph) |

### SafetyGoal (E805–E806, E837, W801, W806)

| Code | Condition |
|---|---|
| <a id="e805"></a>E805 | `id`, `name`, or `status` is absent |
| <a id="e806"></a>E806 | `id` does not match `SG-*` pattern (`^SG(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `SG-001` is invalid) |
| <a id="e837"></a>E837 | `plLevel` is not one of `a · b · c · d · e` (ISO 13849-1) |
| <a id="w801"></a>W801 | SafetyGoal has no integrity level — set `asilLevel` (ISO 26262), `silLevel` (IEC 61508), or `plLevel` (ISO 13849-1) |
| <a id="w806"></a>W806 | SafetyGoal has no `hazardousEvents` — it is not grounded in any hazard analysis |

### DamageScenario (E807–E810)

| Code | Condition |
|---|---|
| <a id="e807"></a>E807 | `id`, `name`, or `status` is absent |
| <a id="e808"></a>E808 | `id` does not match `DS-*` pattern (`^DS(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `DS-001` is invalid) |
| <a id="e809"></a>E809 | `damageSeverity` is not one of `severe · major · moderate · negligible` |
| <a id="e810"></a>E810 | `impactCategories` entry is not one of `safety · financial · operational · privacy` |
| <a id="e844"></a>E844 | `hazardRef` does not resolve, or resolves to an element that is not a `HazardousEvent`/`SafetyGoal` (safety↔security co-engineering) |

### ThreatScenario (E811–E814, E845)

| Code | Condition |
|---|---|
| <a id="e811"></a>E811 | `id`, `name`, or `status` is absent |
| <a id="e812"></a>E812 | `id` does not match `TS-*` pattern (`^TS(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `TS-001` is invalid) |
| <a id="e813"></a>E813 | `attackFeasibility` is not one of `high · medium · low · very_low` |
| <a id="e814"></a>E814 | `attackVector` is not one of `network · adjacent · local · physical` |
| <a id="e845"></a>E845 | `riskTreatment` is not one of `avoid · reduce · share · retain` |
| E844 | `hazardRef` does not resolve, or resolves to an element that is not a `HazardousEvent`/`SafetyGoal` (safety↔security co-engineering) |

### CybersecurityGoal (E815–E818)

| Code | Condition |
|---|---|
| <a id="e815"></a>E815 | `id`, `name`, or `status` is absent |
| <a id="e816"></a>E816 | `id` does not match `CSG-*` pattern (`^CSG(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `CSG-001` is invalid) |
| <a id="e817"></a>E817 | `securityProperty` is not one of `confidentiality · integrity · availability · authenticity` |
| <a id="e818"></a>E818 | `calLevel` is not one of `CAL1 · CAL2 · CAL3 · CAL4` |

### SecurityControl (E819–E821)

| Code | Condition |
|---|---|
| <a id="e819"></a>E819 | `id`, `name`, or `status` is absent |
| <a id="e820"></a>E820 | `id` does not match `SC-*` pattern (`^SC(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `SC-001` is invalid) |
| <a id="e821"></a>E821 | `controlType` is not one of `prevention · detection · response · recovery` |

### VulnerabilityReport (E822–E824, W803)

| Code | Condition |
|---|---|
| <a id="e822"></a>E822 | `id`, `name`, or `status` is absent |
| <a id="e823"></a>E823 | `id` does not match `VR-*` pattern (`^VR(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `VR-001` is invalid) |
| <a id="e824"></a>E824 | `cvssScore` is outside range 0.0–10.0 |

## Tier 2 cross-reference errors (E825–E832)

| Code | Condition |
|---|---|
| <a id="e825"></a>E825 | `SafetyGoal.hazardousEvents` entry does not resolve to a HazardousEvent |
| <a id="e826"></a>E826 | `ThreatScenario.damageScenarios` entry does not resolve to a DamageScenario |
| <a id="e827"></a>E827 | `CybersecurityGoal.threatScenarios` entry does not resolve to a ThreatScenario |
| <a id="e828"></a>E828 | `SecurityControl.implementsGoals` entry does not resolve to a CybersecurityGoal |
| <a id="e829"></a>E829 | `VulnerabilityReport.mitigatedBy` entry does not resolve to a SecurityControl |
| <a id="e830"></a>E830 | `VulnerabilityReport.affectedElements` entry does not resolve to any known element |
| <a id="e831"></a>E831 | `derivedFromCybersecurityGoal` does not resolve, or does not resolve to a `CybersecurityGoal` |
| <a id="e832"></a>E832 | `derivedFromSafetyGoal` does not resolve, or does not resolve to a `SafetyGoal` |

## Tier 2 coverage and traceability warnings (W800–W808)

| Code | Condition |
|---|---|
| <a id="w800"></a>W800 | HazardousEvent is not referenced by any `SafetyGoal.hazardousEvents` (skipped when S/E/C derive QM) |
| <a id="w802"></a>W802 | CybersecurityGoal is not implemented by any `SecurityControl.implementsGoals` |
| <a id="w803"></a>W803 | VulnerabilityReport has `status: open` — ensure it is being tracked and mitigated |
| <a id="w804"></a>W804 | CybersecurityGoal has no `Requirement` with `derivedFromCybersecurityGoal` pointing to it |
| <a id="w805"></a>W805 | SafetyGoal has no `Requirement` with `derivedFromSafetyGoal` pointing to it |
| W806 | SafetyGoal has no `hazardousEvents` — not grounded in any hazard analysis |
| W807 | `Requirement` with `derivedFromCybersecurityGoal` has no `verificationMethod` |

## Asset identification — ISO/SAE 21434 §15.3 (E861–E864, W810)

An `Asset` (`ASSET-*`) is a model element worth protecting; `DamageScenario.assets:` links a damage scenario to the assets it endangers. See `docs/model-guide/safety-analysis.md`.

| Code | Severity | Condition |
|---|---|---|
| <a id="e861"></a>E861 | Error | `Asset` is missing `id`, `name`, or `status` |
| <a id="e862"></a>E862 | Error | `Asset.id` does not match the `ASSET-*` pattern (`^ASSET(-[A-Z0-9]{2,12})+-[0-9]{3,}$`) |
| <a id="e863"></a>E863 | Error | `Asset.cybersecurityProperties` entry is not one of `confidentiality · integrity · availability · authenticity` |
| <a id="e864"></a>E864 | Error | a `DamageScenario.assets` entry does not resolve to an `Asset` element (REQ-TRS-TYPE-017) |
| <a id="w810"></a>W810 | Warning | An `Asset` is not referenced by any `DamageScenario.assets` (asset-identification gap; REQ-TRS-TYPE-017) |

## Security test methods — ISO/SAE 21434 §13 (W809)

| Code | Severity | Condition |
|---|---|---|
| <a id="w809"></a>W809 | Warning | A `TestCase.securityTestMethod` is not a recognised ISO/SAE 21434 §13 test method (REQ-TRS-SEC-008) |

## Safety↔security co-engineering (E844, W030)

ISO 26262 ⇄ ISO/SAE 21434 cross-domain checks. A `DamageScenario`/`ThreatScenario` may declare `hazardRef:` (string or list) pointing to the `HazardousEvent`/`SafetyGoal` it endangers. See `docs/model-guide/safety-analysis.md` and `syscribe -m <root> co-analysis`.

| Code | Severity | Condition |
|---|---|---|
| E844 | Error | A `hazardRef` value on a `DamageScenario`/`ThreatScenario` does not resolve, or resolves to an element that is not a `HazardousEvent`/`SafetyGoal` |
| <a id="w030"></a>W030 | Warning | A `DamageScenario` whose `impactCategories` includes `safety` has no `hazardRef` (the cross-domain gap). Opt-in (safety-tagged only); gate with `--deny W030` |

## Cybersecurity risk determination (E845, W031, W032)

ISO/SAE 21434 §15.8 / §15.9 risk determination and treatment. Per `ThreatScenario`, risk is computed from severity and feasibility:

- **severity rank** — `negligible`=0, `moderate`=1, `major`=2, `severe`=3 — the **max** `damageSeverity` over the threat's resolved `damageScenarios`.
- **feasibility rank** — `very_low`=0, `low`=1, `medium`=2, `high`=3 (from `attackFeasibility`).
- if either rank is **unknown**, the risk is **unknown** (the threat is listed but never gated).
- else `score = severity + feasibility` (0..6) → **level**: `0–1` low, `2–3` medium, `4` high, `5–6` critical.

`ThreatScenario` carries `riskTreatment:` (`avoid`/`reduce`/`share`/`retain`; invalid → E845) and a free-text `residualRisk:`. See `docs/model-guide/safety-analysis.md` and `syscribe -m <root> cyber-risk`.

| Code | Severity | Condition |
|---|---|---|
| E845 | Error | `ThreatScenario.riskTreatment` is not one of `avoid · reduce · share · retain` |
| <a id="w031"></a>W031 | Warning | A `ThreatScenario` whose computed risk is `high`/`critical` has no `riskTreatment` and is not addressed by any `CybersecurityGoal` (no `CybersecurityGoal.threatScenarios` lists it). Gate with `--deny W031`; promotable via `[profiles]` |
| <a id="w032"></a>W032 | Warning | A `CybersecurityGoal`'s `calLevel` rank is below the expected minimum CAL for the max risk over its listed threats (low→CAL1, medium→CAL2, high→CAL3, critical→CAL4). Fires only when at least one linked threat has a computable risk. Gate with `--deny W032` |

## Quantitative HW safety metrics and safety targets (E846, W033, E985, E986, W988, W989)

ISO 26262-5 §8–9 hardware architectural metrics, rolled up per `SafetyGoal` from its
contributing `FaultTreeEvent`s — the events under the `FaultTree`(s) whose `topEvent`
resolves to the goal. Each event may carry `diagnosticCoverage:` (DC, 0.0–1.0) and
`latentDiagnosticCoverage:` (DCl, 0.0–1.0). Over the events that declare a `failureRate`
(λ, /h):

```
Σλ      = Σ λ_i
λ_RF    = Σ λ_i · (1 − DC_i)              DC_i defaults to 0 when absent
SPFM    = 1 − λ_RF / Σλ                    (Σλ = 0 → undefined / n/a)
λ_MPFL  = Σ λ_i · DC_i · (1 − DCl_i)       over events that DECLARE DCl
LFM     = 1 − λ_MPFL / (Σλ − λ_RF)         (n/a unless ≥1 event sets DCl)
PMHF    = λ_RF + λ_MPFL                     (/h)
```

**Opt-in.** A goal's metrics are computed and gated **only** if at least one contributing
event declares `diagnosticCoverage`; otherwise they are `n/a` and never gated. This keeps
models without coverage data silent (zero W033). Targets by ASIL: SPFM ≥ {B 0.90, C 0.97,
D 0.99}; LFM ≥ {B 0.60, C 0.80, D 0.90}; PMHF < {B/C 1e-7, D 1e-8} /h (ASIL A: not gated).
SIL-only goals gate PMHF/PFH < {SIL2 1e-6, SIL3 1e-7, SIL4 1e-8} /h; SPFM/LFM are reported
but not gated for SIL. This is a **first-order FMEDA approximation** — verify independently.
See `docs/model-guide/safety-analysis.md` and `syscribe -m <root> metrics`.

**Safety targets (GH #343).** A goal without coverage data still gets a figure from its fault tree, labelled as
rate only: the exact top-event probability over `missionTime`, divided by it (PFH). A goal's `target:`
(`{mode: continuous|demand, value, unit, proofTestInterval}`) overrides the table; in demand mode the figure is
PFDavg = Σ over the minimal cut sets of Π λ·(1−DC)·TI^k/(k+1). `[reliability.targets.asil.<A-D>]` /
`[reliability.targets.sil.<1-4>]` (`spfm`, `lfm`, `pmhf`/`pfh`, `pfd`) in `.syscribe.toml` override the built-in
defaults, and `[reliability] plausibleProbability` sets the plausibility bound. A figure whose events fail with a
probability above the bound over the mission time is "not credible". `rateSource:`/`rateStatus:` record where a rate
comes from; a verdict resting on rates that are not `verified`/`secondary` says so. A rate-only or PFDavg figure gates W033 only
when the goal declares its own `target:` or `.syscribe.toml` sets the limit.

| Code | Severity | Condition |
|---|---|---|
| <a id="e846"></a>E846 | Error | `diagnosticCoverage` or `latentDiagnosticCoverage` is outside `0.0`–`1.0` |
| <a id="w033"></a>W033 | Warning | A `SafetyGoal` with diagnosticCoverage data has a computed SPFM, LFM, or PMHF below/above its ASIL/SIL target (one finding naming the metric(s) and actual vs target), or a goal whose project opted in (its own `target:` or a `.syscribe.toml` limit) has a credible rate-only or demand-mode figure (PFH, PFDavg) at or above it (GH #343). Gate with `--deny W033`; promotable via `[profiles]` |
| <a id="w985"></a>W985 | Warning | A fault-tree event contributing to the goal's metrics declares no `diagnosticCoverage` (or, once any event declares it, no `latentDiagnosticCoverage`); treated as 0 — the conservative choice. One finding per event and field (GH #213) |
| <a id="w986"></a>W986 | Warning | The goal's fault tree has dual-point (order-2) cut sets but no `missionTime`; PMHF uses a default exposure of 10000 h (GH #213) |
| <a id="e985"></a>E985 | Error | A `SafetyGoal.target:` is malformed: not a mapping, an unknown key, `mode` not `continuous`/`demand`, `value` not a positive number (at most 1 in demand mode), a `unit` that does not fit the mode (`/h` continuous, `probability` demand), or a demand-mode target without a positive `proofTestInterval` duration (GH #343) |
| <a id="e986"></a>E986 | Error | `rateStatus:` on a `FaultTreeEvent` or FMEA row is not one of `verified`, `secondary`, `unverified` (GH #343) |
| <a id="w988"></a>W988 | Warning | A `failureRate` claimed as `rateStatus: verified` or `secondary` fails with a probability above the plausibility bound over the tree's `missionTime` (default 0.1; `[reliability] plausibleProbability`); an unverified rate is labelled in the verdict instead (GH #343) |
| <a id="w989"></a>W989 | Warning | A malformed `[reliability]` entry in `.syscribe.toml` (a key, an unknown ASIL/SIL level or limit, a value out of range); the entry is ignored (GH #343) |

## Freedom From Interference / dependent-failure analysis (W034)

ISO 26262-9 §7 dependent-failure analysis. Two elements **share a resource** when both are
**allocated to the same target element**. The allocation edges `(source → target)` are the
§12.9 unified edge set — an element's `allocatedTo: [T, …]` (source = the element), a legacy
`allocatedFrom: [S, …]` authored on a non-`Allocation` element (target = the element), and an
`Allocation` element's `allocatedFrom`/`allocatedTo`, top-level or per `features:` entry (source →
target; the `Allocation` element itself is never an endpoint) — resolved via the `Resolver`, then
inverted into a `target → { sources }` map.

Each element gets an **integrity tag**: `asilLevel` if present, else `silLevel` (→ `SIL<n>`),
else `QM`. Two sources on the same target are **mixed-criticality** when their tags differ
(including classified vs `QM`). A mixed pair is **excused** when the **target** OR **at least
one** of the two sources declares a non-empty `ffiRationale:` string, OR carries a
`breakdownAdr:` that resolves to an `accepted` ADR.

**Opt-in.** The whole check is dormant unless at least one element in the model declares
`asilLevel` or `silLevel`; a non-safety model emits zero W034 and unchanged exit codes.

> Deferred: the issue's cross-domain "attack surface" bonus (reusing the shared resources for
> the cybersecurity co-analysis view) is not implemented.

| Code | Severity | Condition |
|---|---|---|
| <a id="w034"></a>W034 | Warning | For an allocation target with ≥2 sources, a mixed-criticality source pair has no freedom-from-interference argument. The pair is excused by an `ffiRationale`/`accepted` `breakdownAdr`, or when both sources are in the `analyses` of an `approved` `DependentFailureAnalysis` (it names the pair, not the shared target). One finding per offending `(target, sourceA, sourceB)`, naming both sources and their integrity tags. Gate with `--deny W034`; promotable via `[profiles]` |

See `docs/model-guide/safety-analysis.md`.

## Confirmation measures & DIA/CIA responsibility (E847–E851, E860, E924, W038, W039)

ISO 26262-2 §6 confirmation measures, ISO 26262-8 §5 Development Interface Agreement (DIA),
and ISO/SAE 21434 §7 Cybersecurity Interface Agreement (CIA). Both checks are **opt-in**.

**`responsibility:`** (common field, any element) — the accountable party/organisation for a
work product (the DIA/CIA split, e.g. `OEM` / `Supplier-X`).

**ConfirmationMeasure** (`type: ConfirmationMeasure`, `CM-*` id) — a confirmation review, FS
audit, FS assessment, or cybersecurity assessment, with `measureType:`, `independenceLevel:`
(`I1`/`I2`/`I3`), `status:` (`planned`/`in_progress`/`completed`), and `confirms:` (work-product ref(s) resolved via the `Resolver`).

The integrity → independence mapping is intentionally minimal: `asilLevel: D` or `silLevel: 3`/`4`
→ an I3 `functional_safety_assessment`; `calLevel: CAL4` → an I3 `cybersecurity_assessment`;
`calLevel: CAL3` → an I2-or-I3 `cybersecurity_assessment` (REQ-TRS-SEC-007). Lower integrity
levels are not gated.

| Code | Severity | Condition |
|---|---|---|
| <a id="e847"></a>E847 | Error | `ConfirmationMeasure` is missing `id`, `name`, or `status` |
| <a id="e848"></a>E848 | Error | `ConfirmationMeasure.id` does not match the `CM-*` pattern (`^CM(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `CM-001` is invalid) |
| <a id="e849"></a>E849 | Error | `measureType` is not one of `confirmation_review · functional_safety_audit · functional_safety_assessment · cybersecurity_assessment` |
| <a id="e850"></a>E850 | Error | `independenceLevel` is not one of `I1 · I2 · I3` |
| <a id="e851"></a>E851 | Error | a `confirms:` ref does not resolve to any model element |
| <a id="e924"></a>E924 | Error | `ConfirmationMeasure.status` is not one of `planned · in_progress · completed` (GH #136 — previously documented but unchecked) |
| <a id="e860"></a>E860 | Error | a `ConfirmationMeasure.confirms` ref resolves to an element that is not a `SafetyGoal`, `CybersecurityGoal`, `HazardousEvent`, native `Requirement`, `FaultTree`, `FMEASheet`, `TARASheet`, `ADR`, `Argument`, `TestPlan` or `Allocation` (REQ-TRS-SEC-005) |
| <a id="w038"></a>W038 | Warning | A non-draft work product (`Requirement`, `PartDef`, `Part`, `SafetyGoal`, `CybersecurityGoal`) declares no `responsibility:`. **Opt-in:** dormant unless some element declares `responsibility:`. Gate with `--deny W038`; promotable via `[profiles]` |
| <a id="w039"></a>W039 | Warning | A high-integrity item lacks its required independent assessment: an `asilLevel: D` **or `silLevel: 3`/`silLevel: 4`** `SafetyGoal`/native `Requirement` not confirmed by an I3 `functional_safety_assessment` (ISO 26262-2 §6 / IEC 61508-1 §8); a `calLevel: CAL4` `CybersecurityGoal` not confirmed by an I3 `cybersecurity_assessment`; or a `calLevel: CAL3` `CybersecurityGoal` not confirmed by an I2-or-I3 `cybersecurity_assessment` (REQ-TRS-SEC-007). **Opt-in:** dormant unless at least one `ConfirmationMeasure` exists. Gate with `--deny W039`; promotable via `[profiles]` |

See `docs/model-guide/safety-analysis.md`.

## GSN safety-argument layer (E852–E859, E718, W040)

The Goal Structuring Notation (GSN) argument layer (issue #20). `Argument` (`ARG-*`)
nodes argue for a `SafetyGoal` or a parent `Argument`, discharged by `evidence`
(`Requirement` / `TestCase` / sub-`Argument` / `AssumptionOfUse`). `AssumptionOfUse`
(`AOU-*`) records a safety-related application condition (SRAC). Render the tree with
`syscribe safety-case`.

### Argument (E852–E855, E718, W040)

| Code | Severity | Condition |
|---|---|---|
| <a id="e852"></a>E852 | Error | `Argument` is missing `id`, `name`, or `status` |
| <a id="e853"></a>E853 | Error | `Argument.id` does not match the `ARG-*` pattern (`^ARG(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `ARG-001` is invalid) |
| <a id="e854"></a>E854 | Error | `Argument.argumentType` is not one of `claim · strategy · solution · context · justification · assumption · undeveloped` (absent → treated as `claim`) |
| <a id="e855"></a>E855 | Error | an `Argument.supports` or `Argument.evidence` ref does not resolve to any model element |
| <a id="e718"></a>E718 | Error | an `Argument.evidence` entry is not a scalar reference (a string id/qname is expected — e.g. a `PlanningItem`-style `{ref:, path:}` mapping was used on an `Argument`) |
| <a id="w040"></a>W040 | Warning | a `claim`/`strategy` `Argument` has **both** an empty `supports` and an empty `evidence` (an orphan GSN node arguing nothing) |
| <a id="e881"></a>E881 | Error | an `Argument` is part of a cycle: it (transitively) supports itself through `supports:` / `evidence:` links (circular reasoning) |
| <a id="w861"></a>W861 | Warning | an `Argument` of `argumentType: solution` has no `evidence:` — a GSN solution must cite the Requirement/TestCase that discharges it (draft-suppressed) |

### AssumptionOfUse (E856–E859)

| Code | Severity | Condition |
|---|---|---|
| <a id="e856"></a>E856 | Error | `AssumptionOfUse` is missing `id`, `name`, or `status` |
| <a id="e857"></a>E857 | Error | `AssumptionOfUse.id` does not match the `AOU-*` pattern (`^AOU(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `AOU-001` is invalid) |
| <a id="e858"></a>E858 | Error | an `AssumptionOfUse.appliesTo` ref does not resolve to any model element |
| <a id="e859"></a>E859 | Error | an `AssumptionOfUse.appliesTo` ref resolves to an element that is not a `SafetyGoal`, `CybersecurityGoal`, `Argument`, or `Requirement` (REQ-TRS-SEC-004) |

See `docs/model-guide/safety-analysis.md`.

### SafetyMechanism (E896–E897, W894)

`SafetyMechanism` (`SM-*`, GH #236) records what a mechanism covers, its coverages and reaction
time; list them with `syscribe mechanisms`.

| Code | Severity | Condition |
|---|---|---|
| <a id="e896"></a>E896 | Error | `SafetyMechanism` is missing `id`, `name` or `status`, its `id` is not `SM-*`, its `status` is not `draft`/`review`/`approved`/`retired`, or its `reactionTime` is not a duration (the coverages' 0..1 range is the generic `E846`) |
| <a id="e897"></a>E897 | Error | a `SafetyMechanism.covers` entry does not resolve, or is not an `FMEAEntry`, `FaultTreeEvent`, `Requirement`, `SafetyGoal` or `HazardousEvent` |
| <a id="w894"></a>W894 | Warning | a non-draft `SafetyMechanism`'s `reactionTime` exceeds the `ftti` of a `SafetyGoal` it covers (directly or through a covered requirement's `derivedFromSafetyGoal`) |

### DependentFailureAnalysis (E890–E892, W890)

The ISO 26262-9 clause 7 independence argument as a model element (`DFA-*`). An `approved`
analysis silences `W034` for every pair of its `analyses`.

| Code | Severity | Condition |
|---|---|---|
| <a id="e890"></a>E890 | Error | `DependentFailureAnalysis` is missing `id`, `name`, `status` or `analyses`, its `id` is not `DFA-*`, its `status` is not `draft`/`review`/`approved`/`retired`, or `analyses` names fewer than two elements |
| <a id="e891"></a>E891 | Error | a `DependentFailureAnalysis.analyses` entry does not resolve to any model element |
| <a id="e892"></a>E892 | Error | a `sharedResources` entry is not a mapping, has no `resource`, has a `kind` outside `power`/`clock`/`memory`/`bus`/`software`/`other`, or a `couplingFactor` outside 0..1 |
| <a id="w890"></a>W890 | Warning | an `approved` `DependentFailureAnalysis` has a shared resource with no `mitigation` |

## Behaviour / executable models (E882–E889, E930–E939, E966, W933, W935, W936, W938)

Executable state machines, actions, composites, in-process plants and fault injection (GH #277–#306, #291; §8.8, §22.1). Several of these need the opt-in `fmi` Cargo feature (plants backed by an FMU).

| Code | Severity | Condition |
|---|---|---|
| <a id="e882"></a>E882 | Error | a state-machine transition's `accept:` has more than one trigger kind, an unknown trigger key, `via`/`as` without a `payload`, an `after` that is a constant but not a non-negative duration (a variable or expression is typed by `E935` and read when the timer is armed), a `when` that does not parse, or a `done` naming no state of the machine (GH #277) |
| <a id="e883"></a>E883 | Error | a `variables:` entry of a `StateDef` is malformed: not a mapping, no `name`, an invalid or duplicate name, or an initial `value` that does not evaluate (GH #277) |
| <a id="e884"></a>E884 | Error | a transition's or `initialEffect`'s `assign:` has a statement that is not `name := expression`, or assigns a name that is not a declared variable (GH #277) |
| <a id="e885"></a>E885 | Error | `internal:` on a transition is not a boolean, or an internal transition has a `target:` (GH #277) |
| <a id="e886"></a>E886 | Error | a `TestCase` whose `subject:` is an executable state machine has a Gherkin step outside the executable vocabulary (GH #280); for a composite also a malformed `Where`/`Except under` line, an `Except under` with no `Where` before it, a step naming an undeclared property, or a property named twice in one scope; for a state machine or action also any `Where`/`Except under` line (GH #342, §8.12.8); for a state machine or a composite also a malformed action step (`action <A> ran` or `<part> ran action <A>` as a `Given`/`When`, a count that is not a non-negative integer, an order list of fewer than two actions, more than one action in a single-action form; GH #635, §8.12.9) |
| <a id="e887"></a>E887 | Error | an executable `ActionDef` has a wiring error: more than one `else` succession of a decision, an `else` that is not last, a decision with no outgoing succession, a decision guard not in the expression language, a `while`/`until` loop without `condition:`, `loopKind: for`, `loopKind: loop` (it never ends, GH #580), or an `AcceptAction` whose `after:` is not a non-negative duration (GH #276); also, on any `ActionDef`, executable or not, an operation call (`SendAction`/`PerformAction` with `operation:`) whose `timeout:` is not a non-negative duration (PI-SEQ-365#Q2) |
| <a id="e888"></a>E888 | Error | a plant declaration or wiring is malformed (needs the `fmi` feature): an `fmu:` with an unknown key, no `file`, a `kind` other than `cosimulation` or unusable `parameters`; a TestCase `plantStep` that is not a positive duration, `plants` that do not resolve to a Part with `fmu:`, or plants without a state-machine `subject:` (GH #291) |
| <a id="e889"></a>E889 | Error | a `plantConnections` entry is wrong (needs the `fmi` feature): it names an unknown plant variable or machine variable, reads an input or writes an output or a parameter, names two plants alike, has a unit dimension different from the FMU variable's, or uses an unsupported type (GH #291) |
| <a id="e930"></a>E930 | Error | a part of a composite has more than one behaviour (several `exhibitsStates`, or a state machine and an `fmu:`), or its `exhibitsStates` entry does not resolve to a StateDef (needs a composite with an executable machine; GH #297). An `fmu:` and a `plant:` on one part are two behaviours too (GH #340). |
| <a id="e931"></a>E931 | Error | a composite `connections:` entry joins ports wrongly: the part or port does not exist, or a message does not go from an out/inout port to an in/inout port (GH #297) |
| <a id="e932"></a>E932 | Error | an executable machine sends or accepts through a port its part definition does not have, or in the wrong direction (GH #297); or, through a port typed by a `PortDef`, an event the type does not carry, carries the other way (after `isConjugated`), or a payload field its `ItemDef` does not have (GH #331, §8.8.5) |
| <a id="e933"></a>E933 | Error | a composite `bindingConnections:` entry names a variable the part's machine does not have, or joins variables of different type or unit dimension (GH #297). An in-process plant end must be one of its outputs (read) or inputs (written), of the matching dimension, and one end of every plant binding is a machine variable (GH #340). |
| <a id="e934"></a>E934 | Error | a composite is malformed: a part without a name, two parts with one name, or a connection `delay:` that is not a duration (GH #297). A composite with an in-process plant part (`plant:`) and no `plantStep:` is `E934` too (GH #340). |
| <a id="e935"></a>E935 | Error | a type or unit error that the evaluator would raise whenever evaluation reaches it, found statically in an executable state machine: a guard or `when` that is not boolean, a comparison or sum of unequal dimensions, an assignment of the wrong kind or dimension, `and`/`or`/`not` over a number, `min`/`max` over unequal dimensions, `sqrt` of an odd dimension, a non-integer or dimensional `pow` exponent; names that are not variables (event payload fields) are never errors (GH #272), except a field of an event accepted through a port typed by a `PortDef`, which has its `ItemDef` field's type; a `send` payload value of the wrong kind or dimension for that field is reported too (GH #331, §8.8.5). The same errors in the `equations:` of a `PlantDef`, and a derivative or output whose dimension differs from the one declared, are `E935` too (GH #340). A literal `send` payload value (a number with an optional unit, not an expression or `{{…}}` placeholder) outside the `range:` of the `AttributeDef` typing that `ItemDef` field — converted to the type's `unit:` — is `E935` too, as is such a value in a composite scenario's `<part> receives <Event> via <port> with <field> = <value>` step (REQ-TRS-DATA-004, GH #571). |
| <a id="e936"></a>E936 | Error | an `injection:` on an `FMEAEntry` row or a `FaultTreeEvent` is malformed: not a list, an item that is not a mapping, an unknown key or `kind` (stuck, offset, silent, drop, delay, corrupt, parameter), a field missing for its kind, a `value`/`by` that is not an expression, or a `delay` whose `by` is not a non-negative duration; or, when a composite is built for a scenario, a fault that names a variable, port or value that does not fit the part it applies to (GH #306). A `parameter` fault (`parameter`, `value`) changes a parameter of an in-process plant; `stuck`/`offset` may name a plant output and `silent` freezes a plant (GH #340). |
| <a id="e937"></a>E937 | Error | a `fault <id> is injected/cleared` step of a composite TestCase names an id that is not an `FMEAEntry` or `FaultTreeEvent` with a well-formed `injection:` (GH #306), or an `Except under` clause names such an id (GH #342) |
| <a id="e938"></a>E938 | Error | a `PlantDef` is malformed: an entry of `parameters:`/`inputs:`/`outputs:`/`states:` without a name or with an unknown key, a value that does not evaluate, a duplicate name, no output, an equation that is neither `der(state) = expression` nor `output := expression`, a name the plant does not declare, a state without one `der(…)` or an output without one `:=`, an algebraic loop between outputs, a `method:` other than `rk4`/`euler`, a `maxStep:` that is not a positive duration; or a plant key (`outputs:`, `states:`, `equations:`, `method:`, `maxStep:`, `inputs:` as mappings) on an element that is not a `PlantDef` (GH #340) |
| <a id="e939"></a>E939 | Error | a `plant:` declaration is wrong: not on a `PartDef`/`Part`, not a `PlantDef` reference or a `{def | library, unit, parameters}` mapping, a `def:` that does not resolve to a `PlantDef` (or names one with errors), an unknown `library:` plant, a `unit:` on a `def:`, or a parameter override that names no parameter or has the wrong dimension (GH #340) |
| <a id="e966"></a>E966 | Error | the FMU named by `fmu:` cannot be used (needs the `fmi` feature): the file is missing, remote or not an FMU, does not support Co-Simulation, its `fmiVersion` differs from its modelDescription.xml, or its hash differs from `sha256` (GH #291) |
| <a id="w933"></a>W933 | Warning | in an executable state machine, a `guard:` or `when:` that is not in the expression language or uses a bare name that is not a declared variable (GH #277) |
| <a id="w935"></a>W935 | Warning | in an executable `ActionDef`, a succession guard or `condition:` that is not in the expression language, or that uses a bare name which is not a parameter, a variable, an `as` binding or a sub-action (GH #276) |
| <a id="w936"></a>W936 | Warning | traffic along a composite connection that the other end does not handle (a plain `accept: X` handles X from a part's only in port; with several in ports it must name one with `via:`): an event sent via a port that the connected part never accepts, or accepted but never sent (draft-suppressed; GH #297) |
| <a id="w938"></a>W938 | Warning | a sub-action of an `ActionDef` (or of a case, analysis, verification or use case, GH #581) carries a key its kind does not define (it is ignored), or a `SendAction`/`AcceptAction` has a `payload:` that is not a type name; a payload's field values are bound with `parameters: [{name, value}]` (GH #508); `timeout:` on a `SendAction`/`PerformAction` without `operation:` is ignored too (PI-SEQ-365#Q2) |

## Integrity level propagation errors and warnings (E841–E843, W808)

Once any element in the traceability chain carries `asilLevel` or `silLevel`, all downstream elements must inherit the same field. A lower level is permitted only when accompanied by a `breakdownAdr` documenting the ASIL/SIL decomposition rationale (ISO 26262-9 / IEC 61508-2 §7.4.9).

| Code | Severity | Condition |
|---|---|---|
| <a id="e841"></a>E841 | Error | Element with `derivedFromSafetyGoal` is missing `asilLevel`/`silLevel` when the referenced SafetyGoal carries one |
| <a id="e842"></a>E842 | Error | Element with `derivedFrom` is missing `asilLevel`/`silLevel` when the parent element carries one Also applies when the target is a `[repos]` peer element (its declared level; nothing propagates, GH #544). |
| <a id="e843"></a>E843 | Error | Element with `satisfies` is missing `asilLevel`/`silLevel` when the satisfied requirement carries one Also applies when the target is a `[repos]` peer element (its declared level; nothing propagates, GH #544). |
| <a id="w808"></a>W808 | Warning | Element's integrity level is strictly lower than its source (`derivedFromSafetyGoal`, `derivedFrom`, or `satisfies`) but no `breakdownAdr` is set Also applies when the target is a `[repos]` peer element (its declared level; nothing propagates, GH #544). |
| <a id="e865"></a>E865 | Error | ASIL/SIL decomposition siblings (uniformly-lower children, or a QM channel / `decomposedFrom:`) at any integrity level share a `satisfies:` target — channels must be architecturally independent (§22.3) |
| <a id="w860"></a>W860 | Warning | An ASIL/SIL requirement (any level) has a single uniformly-lower child — a decomposition needs ≥2 independent channels (§22.3) |
| <a id="e878"></a>E878 | Error | ASIL decomposition children of a parent at ASIL A–D do not form an allowed ISO 26262-9 pair (D = C+A | B+B | D+QM, C = B+A | C+QM, B = A+A | B+QM, A = A+QM); fires when the children claim a decomposition (all lower, a QM channel, or `decomposedFrom:`) (#214) |
| <a id="e879"></a>E879 | Error | `decomposedFrom:` is not an original ASIL A–D, or is lower than the element's own `asilLevel` (#214) |
| <a id="e880"></a>E880 | Error | `ftti:` is not `<number><unit>` with unit `ns`, `us`, `ms`, `s`, `min` or `h` (#215) |
| <a id="w811"></a>W811 | Warning | `SafetyGoal` `asilLevel` is lower than the ASIL derived from the S/E/C of its linked `HazardousEvent`s (ISO 26262-3 Table 4) (#215) |
| <a id="w812"></a>W812 | Warning | `SafetyGoal` at ASIL C/D or SIL 3/4 has no `safeState:` or `ftti:` (draft-suppressed) (#215) |
| <a id="w813"></a>W813 | Warning | `HazardousEvent` has a partial ISO 26262 S/E/C set (some but not all of `severity`/`exposure`/`controllability`; draft-suppressed) (#215) |
| <a id="w814"></a>W814 | Warning | `HazardousEvent` mixes ISO 26262 S/E/C parameters with IEC 61508 risk-graph parameters (#215) |

## Tier 4 — Fault Tree Analysis (E900–E909, E927, W900–W901)

### FaultTree (E900–E902, W900)

| Code | Condition |
|---|---|
| <a id="e900"></a>E900 | `id`, `name`, `status`, or `topEvent` is absent |
| <a id="e901"></a>E901 | `id` does not match `FT-*` pattern (`^FT(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `FT-001` is invalid) |
| <a id="e902"></a>E902 | `topEvent` does not resolve, or resolves to an element that is not a `SafetyGoal` |
| <a id="w900"></a>W900 | FaultTree has no gates or events — the tree is empty |

### FaultTreeGate (E903–E906, W901)

| Code | Condition |
|---|---|
| <a id="e903"></a>E903 | `id`, `name`, or `gateType` is absent |
| <a id="e904"></a>E904 | `id` does not match `FTG-*` pattern (`^FTG(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `FTG-001` is invalid) |
| <a id="e905"></a>E905 | `gateType` is not one of `AND · OR · XOR · NOT · inhibit` |
| <a id="e906"></a>E906 | An entry in `inputs` does not resolve, or resolves to an element that is not a `FaultTreeGate` or `FaultTreeEvent` |
| <a id="w901"></a>W901 | FaultTreeGate has no `inputs` — it contributes nothing to the fault tree |

### FaultTreeEvent (E907–E909, E927)

| Code | Condition |
|---|---|
| <a id="e907"></a>E907 | `id`, `name`, or `eventKind` is absent |
| <a id="e908"></a>E908 | `id` does not match `FTE-*` pattern (`^FTE(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `FTE-001` is invalid) |
| <a id="e909"></a>E909 | `eventKind` is not one of `basic · undeveloped · house` |
| <a id="e927"></a>E927 | `ref` (the architecture element the event models; qualified name or id) does not resolve to a known element |

### Fault-tree structure and analysis (E980–E984, W980–W984, W987)

Checked once per `FaultTree` with the same graph builder `fault-tree analyze` and `metrics` use.

| Code | Condition |
|---|---|
| <a id="e980"></a>E980 | A gate cycle (`G1 → G2 → G1`) or a gate listing itself in `inputs`; analysis refuses such a tree |
| <a id="e981"></a>E981 | Gate arity: `NOT` with more than one input, `XOR` with more than two, or `inhibit` without a conditioning input (≥ 2 inputs: the event plus its condition) |
| <a id="e982"></a>E982 | `FaultTreeEvent.failureRate` is negative or not finite |
| <a id="e983"></a>E983 | `probability` on a `FaultTree`/`FaultTreeGate`/`FaultTreeEvent` is outside `0.0`–`1.0` |
| <a id="e984"></a>E984 | `FaultTreeEvent.ccfBeta` is outside `0.0`–`1.0` |
| <a id="w980"></a>W980 | A gate/event is not reachable from the tree's top node — it does not affect cut sets or metrics |
| <a id="w981"></a>W981 | A gate/event is outside any `FaultTree` directory — ignored by analysis and metrics (`W900` only fires on an empty tree) |
| <a id="w982"></a>W982 | An `AND`/`OR` gate has a single input |
| <a id="w983"></a>W983 | A `ccfGroup` has a single member in its tree |
| <a id="w984"></a>W984 | A `ccfGroup` declares no `ccfBeta`, or its members disagree on it (largest wins) |
| <a id="w987"></a>W987 | `FaultTree.missionTime` is not a positive duration (e.g. `"8760 h"`) |

## Tier 4 — FMEA (E911–E914, E922, E923, W902–W904, W928)

### FMEASheet (E911–E912, E923, W902, W928)

| Code | Condition |
|---|---|
| <a id="e911"></a>E911 | `id`, `name`, or `status` is absent |
| <a id="e912"></a>E912 | `id` does not match `FMEA-*` pattern (`^FMEA(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `FMEA-001` is invalid) |
| <a id="w902"></a>W902 | FMEASheet has no `entries` — add at least one failure mode row |
| <a id="e923"></a>E923 | An `FMEASheet` `entries:` row has no string `id:` (or is not a mapping) — it cannot become an `FMEAEntry` and is dropped from validation and `fmea report`; reported on the sheet, naming the row's 1-based position and its `failureMode:`/`name:`. Previously such a row vanished silently (GH #132) |
| <a id="w928"></a>W928 | An `entries:` row declares `fmeaSeverity` (or `severity`), `occurrence`, `detection` **and** an explicit `rpn:` that differs from their product — the computed `S × O × D` is kept; the message names the row, the explicit and the computed value. Silent when `rpn:` equals the product or any factor is absent |

### FMEAEntry (E913–E914, E922, W903–W904)

FMEAEntry elements are synthesised at parse time from each row in a `FMEASheet.entries:` list. They are not authored as standalone files.

| Code | Condition |
|---|---|
| <a id="e913"></a>E913 | Entry `id` does not match `FM-*` pattern (`^FM(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `FM-001` is invalid) |
| <a id="e914"></a>E914 | `fmeaSeverity`, `occurrence`, or `detection` is outside the range 1–10 |
| <a id="e922"></a>E922 | An `entries:` row contains an unrecognised key — the field is silently ignored, which constitutes silent data loss in a safety analysis (error-level) |
| <a id="w903"></a>W903 | Computed RPN (fmeaSeverity × occurrence × detection) exceeds 100 and no `recommendedAction` is set |
| <a id="w904"></a>W904 | Entry `ref` field does not resolve to a known model element |
| <a id="w926"></a>W926 | A `FaultTreeEvent.fmeaRef` does not resolve to a known `FMEAEntry` (FTA↔FMEA cross-link) |
| <a id="w927"></a>W927 | An `FMEAEntry.ftaRef` does not resolve to a known `FaultTreeEvent` (FMEA↔FTA cross-link) |
| <a id="w931"></a>W931 | Warning | the row declares no `fmeaSeverity`, `occurrence` and/or `detection` — the RPN cannot be computed and the row escapes the RPN/severity rules (draft-suppressed) |
| <a id="w932"></a>W932 | Warning | `fmeaSeverity` ≥ 9 (and `occurrence` ≥ 2 or absent) with no `recommendedAction`, regardless of RPN — the severity-priority rule; skipped when `W903` already fires (draft-suppressed) |

The canonical severity key is **`fmeaSeverity:`** (camelCase, integer 1–10). The deprecated alias `severity:` is accepted and silently mapped for backward compatibility. RPN is computed automatically as `fmeaSeverity × occurrence × detection` when `rpn:` is absent; an explicit `rpn:` overrides the computed value.

## Tier 4 — TARA container (E940–E941, W905)

`TARASheet` is an Option-B container whose four section tables (`damageTable`, `threatTable`, `goalTable`, `controlTable`) are each exploded at parse time into the corresponding Tier 2 element types.

| Code | Condition |
|---|---|
| <a id="e940"></a>E940 | `id`, `name`, or `status` is absent |
| <a id="e941"></a>E941 | `id` does not match `TARA-*` pattern (`^TARA(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `TARA-001` is invalid) |
| <a id="w905"></a>W905 | TARASheet has no rows in any section table |

Once rows are exploded, all existing Tier 2 validation rules (E807–E821, E825–E830, W800–W803) apply to the synthesised elements exactly as they would to hand-authored files.

## Tier 4 — Attack path analysis (E915–E921, W035–W037)

ISO/SAE 21434 §15.7 attack trees, mirroring the Fault Tree Analysis family. An
`AttackTree` (`AT-*`) substantiates a `ThreatScenario` via `threatRef` and
decomposes it into `AttackTreeGate`s (`ATG-*`, `gateType` `AND`/`OR`) and
`AttackStep`s (`ATS-*`, leaf with `attackFeasibility`), with the gates/steps
nested in a subdirectory named after the tree file. Feasibility is rolled up with
the **weakest-link** rule (rank `very_low`=0 … `high`=3): an `AttackStep` is its
`attackFeasibility` rank; an `AND` gate (a sequential path) is the **MIN** of its
children; an `OR` gate (alternatives) is the **MAX** of its children; the tree's
feasibility is the value of its root node — the one gate/step that no other gate
of the tree lists in `inputs:`, independent of file order (no unique root → not
computed) — mapped back to a label.

### AttackTree (E915–E917, W035–W036)

| Code | Condition |
|---|---|
| <a id="e915"></a>E915 | `id`, `name`, `status`, or `threatRef` is absent |
| <a id="e916"></a>E916 | `id` does not match `AT-*` pattern (`^AT(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `AT-001` is invalid) |
| <a id="e917"></a>E917 | `threatRef` does not resolve, or resolves to an element that is not a `ThreatScenario` |
| <a id="w035"></a>W035 | The tree's computed (weakest-link) feasibility does not match the linked `ThreatScenario.attackFeasibility` — message names computed vs declared. Gateable via `--deny W035`; promotable via `[profiles]` |
| <a id="w036"></a>W036 | AttackTree has no gates or steps — the tree is empty |

### AttackTreeGate (E918–E920, W037)

| Code | Condition |
|---|---|
| <a id="e918"></a>E918 | `id`, `name`, or `gateType` is absent, or `id` does not match `ATG-*` pattern (`^ATG(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `ATG-001` is invalid) |
| <a id="e919"></a>E919 | `gateType` is not one of `AND` (sequential path) · `OR` (alternatives) |
| <a id="e920"></a>E920 | An entry in `inputs` does not resolve, or resolves to an element that is not an `AttackTreeGate` or `AttackStep` |
| <a id="w037"></a>W037 | AttackTreeGate has no `inputs` — it contributes nothing to the attack tree |

### AttackStep (E921)

| Code | Condition |
|---|---|
| <a id="e921"></a>E921 | `id` or `name` is absent; `id` does not match `ATS-*` pattern (`^ATS(-[A-Z0-9]{2,12})+-[0-9]{3,}$` — at least one category segment is required, so `ATS-001` is invalid); or `attackFeasibility` is not one of `high · medium · low · very_low` |

## Coverage policy (E898)

The `[coverage]` table of `.syscribe.toml` (GH #253) sets how `W305` judges a parent requirement
(`both` by default; `rollup` accepts a parent whose every leaf descendant has an active
verifying TestCase; `direct` needs the parent's own test). `W305` names the rule applied.

| Code | Severity | Condition |
|---|---|---|
| <a id="e898"></a>E898 | Error | the `[coverage]` table of `.syscribe.toml` is invalid (unparseable, unknown key, bad rule or selector value), or an integrity-rated (ASIL/CAL/SIL) parent requirement is judged by a rule looser than `both` |

## Timing quantities and budgets (E895, W893)

`quantities:` (GH #237) states FTTI, latency, WCET and reaction time as `{kind, value, unit}`;
a `SafetyGoal`'s `ftti:` string counts as an `ftti` quantity.

| Code | Severity | Condition |
|---|---|---|
| <a id="e895"></a>E895 | Error | a `quantities` entry is not a mapping, has an unknown `kind` (`ftti`/`latency`/`wcet`/`reaction`) or `unit` (`s`/`ms`/`us`/`ns`), a non-positive / non-numeric `value`, or the same `kind` twice on one element |
| <a id="w893"></a>W893 | Warning | a timing budget is exceeded: the sum of a kind over the requirements derived from a `Requirement`/`SafetyGoal` (a serial chain) is larger than its own value, or a derived requirement's `latency` + `reaction` exceeds the goal's FTTI (draft-suppressed) |

## Test environments (E893–E894, W891–W892)

`TestEnvironment` (`TE-*`, GH #238) models the rig an L4/L5 test runs on; `runsOn:` and
`requiresCapabilities:` on a `TestCase`/`TestPlan` tie tests to it.

| Code | Severity | Condition |
|---|---|---|
| <a id="e893"></a>E893 | Error | `TestEnvironment` is missing `id`, `name` or `status`, its `id` is not `TE-*`, a `status` / `environmentKind` / `calibrationStatus` is outside its enum, or `calibrationDue` is not a `YYYY-MM-DD` date |
| <a id="e894"></a>E894 | Error | a `runsOn` entry on a `TestCase`/`TestPlan` does not resolve, or resolves to something that is not a `TestEnvironment` |
| <a id="w891"></a>W891 | Warning | a `TestCase`/`TestPlan` lists `requiresCapabilities` that none of its `runsOn` environments offers (case-insensitive) |
| <a id="w892"></a>W892 | Warning | a non-draft `TestCase`/`TestPlan` runs on a `retired` `TestEnvironment` or one whose `calibrationStatus` is `expired` |

## TestPlan (E600–E608, W610–W617)

| Code | Condition |
|---|---|
| <a id="e600"></a>E600 | `TestPlan` missing `id`/`name`/`status`, or `id` does not match `TP(-[A-Z0-9]{2,12})+-[0-9]{3,8}` |
| <a id="e601"></a>E601 | a `testCases:` entry does not resolve to a `TestCase` |
| <a id="e602"></a>E602 | a `selection.testLevels` value is not one of `L1`–`L5` |
| <a id="e603"></a>E603 | a `demonstrates:` target does not resolve to a Requirement/SafetyGoal/CybersecurityGoal/Argument |
| <a id="e604"></a>E604 | `status` is not one of `draft · review · approved · active · retired` |
| <a id="e605"></a>E605 | a `selection.domains` value is not one of `system`/`hardware`/`software` |
| <a id="e606"></a>E606 | a `configurations:` entry does not resolve to a `Configuration` |
| <a id="e607"></a>E607 | a required-coverage declaration is malformed: `conditions:` is not a map of axis → non-empty list of uniquely named points, `minUnits:` is below 1 or not an integer, `mode:` is not `each`/`product`, `points:` is not a list of maps, `points:` is given with `mode:`, or `mode:`/`points:` has no axis to apply to (ADR-SYS-COVERAGE-001) |
| <a id="e608"></a>E608 | a `points:` entry names an axis or a point that `conditions:` does not declare |
| <a id="w610"></a>W610 | `scope` is not in the recommended vocabulary (`unit·smoke·integration·hil·certification·security·regression`) |
| <a id="w611"></a>W611 | a member `TestCase` is active in none of the plan's bound configurations (escaping member) |
| <a id="w612"></a>W612 | the effective TestCase set is empty |
| <a id="w613"></a>W613 | a `TestCase` named explicitly in `testCases:` is `draft`/`retired` |
| <a id="w614"></a>W614 | an `approved`/`active` plan demonstrates a `Requirement` that no member verifies (honours goal-closure) |
| <a id="w615"></a>W615 | results-gated: an `approved` plan has members whose ingested verdict is Fail, flaky or Missing — one finding per plan listing them. For a plan with `runsOn:` and recorded results (`ingest-results --format records`), a member without `testFunctions:` is judged on each listed environment: a failure there, or no passing result there, is listed as `<test> @ <environment>` (REQ-TRS-RESENV-001). A plan with `configurations:` is judged on those Configurations' results only, and an entry found in one's own results ends `in <config>` (REQ-TRS-PLANCFG-001) |
| <a id="w616"></a>W616 | two plans share an identical `(configurations, scope)` pair and their effective member sets are redundant (one contains the other, or overlap ≥ 0.5) |
| <a id="w617"></a>W617 | an `approved` plan declares required coverage (`conditions:`/`points:`, `minUnits:`, `runsOn:`; ADR-SYS-COVERAGE-001) and a cell of the grid — member × rig × condition point — has no pass in the ingested results (missing, failed, or on fewer than `minUnits` distinct units); one finding per plan lists the cells as `<test> @ <rig> [axis=point] (missing|FAILED|n of m units)` (results-gated, REQ-TRS-PLANCOV-002); a plan with `configurations:` is judged on those Configurations' results only, and a cell then reads `… in <config> (…)` (REQ-TRS-PLANCFG-001) |

A duplicate `TestPlan` `id` is the generic `E101`.

## Evidence transfer (W618, W619, W620)

Dormant unless `[results] transfer` is set in `.syscribe.toml` (`ADR-SYS-EVXFER-001`, `ADR-SYS-EVXFER-002`; see [Evidence transfer](../model-guide/evidence-transfer.md)).

| Code | Condition |
|---|---|
| <a id="w618"></a>W618 | two Configurations hold direct records for the same key (test, scenario, environment) of a TestCase whose stored slices are identical (`ADR-SYS-EVXFER-001`, `[results] transfer` on), and one records `pass` while the other records `fail`: the model misses a difference between the products, or the test is not deterministic. Also a global (config-less) record and a Configuration's direct record of the same key that disagree when the TestCase's slice is the same in every complete Configuration (`ADR-SYS-EVXFER-002`; named `global`). One finding per key, on the TestCase, naming both. Not raised with transfer `off`, for a `transferable: false` TestCase (between Configurations), or for a staged Configuration (REQ-TRS-EVXFER-006, REQ-TRS-EVXFER-009) |
| <a id="w619"></a>W619 | a malformed `[results] transfer` / `transfer_max_asil` / `transfer_max_sil` / `transfer_max_dal` entry in `.syscribe.toml` (the default applies), or a `transferable:` on a TestCase that is not `true`/`false` (read as false) (REQ-TRS-EVXFER-006) |
| <a id="w620"></a>W620 | with `[results] transfer` on, a non-draft TestCase's global (config-less) `pass` or `waived` verdict is withheld from at least one Configuration because its verification slice is not the same in every complete Configuration that contains it (`ADR-SYS-EVXFER-002`). One finding per TestCase, naming the Configurations and the first differing slice member. Failures always count and raise nothing. Fix: ingest per Configuration (`--config`, or `results attach --config <CONF>`), or make the slice the same. Not raised with transfer `off` (REQ-TRS-EVXFER-009) |

## Custom fields (W041)

| Code | Condition |
|---|---|
| <a id="w041"></a>W041 | a `custom_fields` value is not a scalar or a list of scalars (e.g. a nested map); names the offending key |

## Unrecognized frontmatter fields, locale variants and about comments (W047, W049, W051, W052)

The frontmatter schema is fixed. A top-level key that is not a recognized schema field
lands in the parser's catch-all — it round-trips through writes but takes no part in
validation or semantics. Every such key is flagged so silent data loss (most often a
typo like `reqDomian` for `reqDomain`) becomes visible. Author-defined data belongs
under `custom_fields:` (which is exempt). Advisory; gate with `--deny W047`.

| Code | Condition |
|---|---|
| <a id="w047"></a>W047 | A top-level frontmatter key is not a recognized schema field and is not `custom_fields`. One finding per key, naming the key and file, pointing to `custom_fields:`. Keys under `custom_fields:` and all recognized fields are exempt. Also raised for a key inside a `features:` entry (nested lists included) that is not an inline-feature field (§3.6.1), naming the entry by its path; a misplaced element field such as `connections` gets a hint to move it to the owner's top level. Also raised for a key inside a `subStates:` or `transitions:` entry of a `StateDef`/`State` that is not a sub-state (§8.8.2) or transition (§8.8.3) field, naming the sub-state by its path or the transition by its endpoints and position. `appliesWhen` is a key of both (GH #649, §8.8.3) and is not reported. A trigger key written beside `accept:` (`after`, `when`, …) is told to move inside it (REQ-TRS-SCHEMA-004, GH #642). `bindingTime:`/`latestBindingTime:` on a `features:` entry, or at the top level of an `Attribute` or `AttributeDef`, is raised with a hint to the binding the entry derives (`show --config`, `refs`): only a `FeatureDef` and its parameters declare a binding time (REQ-TRS-BT-042, `ADR-SYS-BT-002`). `defaultValue:` on a `FeatureDef` or a `featureTree:` entry gets a message naming the replacements — `mandatory: true`, an explicit `features:` entry in each Configuration, or a shared `derivedFrom:` base: a feature has no default selection (`ADR-SYS-CFGVAL-002`, `REQ-TRS-CFGVAL-011`). The retired two-level fields (§9.9, `ADR-SYS-HPLE-002`) get a message naming their replacement and create no link: `contributesTo:` on any element (add the feature to the upper feature's `requires:`) and `satisfies:` on a `Configuration` (name it in the upper `Configuration`'s `subConfigurations:`). A `Configuration`'s `features:` map is not checked. |
| <a id="w048"></a>W048 | (single-file feature model, REQ-TRS-FM-005) `featureTree:`/`crossTreeConstraints:` is declared on an element whose `type:` is not `FeatureModel`, or `parameterConstraints:` on anything other than `Package`/`LibraryPackage`/`Namespace`/`FeatureModel`, or `exports:` (§14.7) on anything other than a `Package`/`LibraryPackage` — the field is silently inert there, so this names the mistake |
| <a id="w049"></a>W049 | `qualifiedName:` on a file without `locale:` differs from the element's path-derived qualified name. It is not an identity override (the qualified name is purely path-derived, §4.5/§11.3) and is ignored — move or rename the file instead (§3.1) |
| <a id="w058"></a>W058 | A name-identified element's `name:` differs from the file (or directory) name that forms its qualified name, so references written with the `name:` do not resolve |
| <a id="w059"></a>W059 | A `visibility: private` element is referenced (`supertype:`/`typedBy:`) from outside the namespace that owns it |
| <a id="w051"></a>W051 | A §3.10 locale variant is partly ignored: its target already has documentation for that locale (an earlier variant, or the element's own `locale:` — the first wins), its `type:` differs from the target's, or it declares fields other than `type`/`name`/`locale`/`qualifiedName` (a variant never redefines the element's structure) (§3.10) |
| <a id="w052"></a>W052 | A §3.10 `about:` comment is partly ignored: it declares fields other than `type`/`name`/`about`/`locale` (a comment defines no element), an `about:` entry is not a non-empty string, or `about:` lists nothing; or `about:` is set on a package `_index.md`, which defines its package and is never a comment (§3.10) |
| <a id="w068"></a>W068 | A redefining feature declares a `multiplicity:` not contained in the redefined feature's multiplicity (a redefinition may only narrow, SysML v2 §7.3) — element-level `redefines:` and inline `features:` entries, including an entry that redefines an inherited feature by name (REQ-TRS-FMT-004); the redefined feature is found via `Owner::feat` or inherited through `supertype:`/`typedBy:`/`subsets:`. Skipped when either side declares no multiplicity or uses a named bound. Warning: implicit/default multiplicities are not modelled, so only explicit numeric widening is flagged. |
| <a id="w069"></a>W069 | A redefining `features:` entry states a type that is neither the redefined feature's type nor a specialization of it (REQ-TRS-FMT-004). An entry redefines an inherited feature by having its name (implicit redefinition, SysML `:>>`) or with `redefines:`; the redefined feature is inherited through `supertype:`/`typedBy:`/`subsets:`, transitively. Specialization is judged through the stated definition's `supertype:` chain, the `ScalarValues` tower (`Integer` specializes `Real`) and ISQ dimensions; when the relation cannot be determined nothing is reported. Fix: drop the type to inherit it, or name a specialization. |
| <a id="w684"></a>W684 | A reference value names an element of the wrong type, or a usage subsets a feature of an unrelated type (REQ-TRS-USAGE-004). The target's type is the definition itself, or a usage's effective type (`E682`); it must be the feature's effective type or a specialization of it. The same check applies to `subsets:`: a usage (element or `features:` entry) typed `PduDef` cannot subset `ctrl : CanController`. KerML classifiers are not disjoint unless declared so, hence a warning, the standing of `W069`; gate with `--deny W684`. Not reported when either type does not resolve or the relation cannot be determined. |
| <a id="w685"></a>W685 | A usage marked complete leaves a mandatory feature it inherits open (REQ-TRS-USAGE-009..012). Opt-in: only a usage with `isComplete: true`, or one beneath a package `_index.md` or a usage with `isComplete: true` (the nearest explicit `isComplete:` wins, so `isComplete: false` opts a usage out; a usage element owned by a complete usage is complete, GH #627), is checked. **Attributes:** those inherited through `typedBy:`/`subsets:` and the definitions' `supertype:` chain, as `features:` entries of kind `Attribute` or `Attribute` elements, whose effective lower bound is at least 1 (the §7.6.3 default `1..1` included; `isDerived: true` excluded). A value is given by a redefining entry or usage element, by a `value:` or `default:` anywhere along the redefinition chain, or by the type's `default:`. The inline part, item and port entries of such a usage (kind `Part`/`Item`/`Port`, or typed by a part, item or port definition, at any depth) are checked the same way against their type's mandatory attributes, a value being given by a nested entry of that name (or redefining it) or by the type; a missing one is named by its path (`'rx.id' of 'PduDef'`, GH #614). **References** (`isReference: true`, `isComposite: false` or `type: Reference`, GH #627): the distinct targets named by `value:`, `references:`, a `subsets:` entry naming a usage outside the owner's features, or a `value:`/`default:` inherited along the chain must reach the lower bound — `'supply' of 'Pump' (reference: 0 of 1 targets)`. **Parts, items and ports:** the usages that count for the feature — a child element or `features:` entry that `subsets:` or `redefines:` it (qualified, or a bare inherited name), one named after it, or one inherited through the usage's own `subsets:` chain — add up their effective lower bounds (their own `multiplicity:`, else the feature's, §7.6.3: `w :> wheels [4]` counts 4); the sum must reach the feature's lower bound — `'filter' of 'Pump' (1..2: 0 usages)`. A redefinition stands for the whole feature; a usage subsetting another counted usage is not counted again. A feature the definition fixes (multiplicity `n..n` and a type that leaves nothing to set) needs no usage. A usage stating only a type counts for nothing (SysML v2 infers no subsetting from a type): when its type matches exactly one feature, the finding names it and the `subsets: [<feature>]` line to add. `crosses:` features (values from connections) and `isDerived: true` are exempt. In the base model a usage gated by `appliesWhen:` counts toward the lower bound; `--config`/`--all-configs` count each product. One warning per usage, listing every gap. SysML v2 does not make an omitted mandatory feature an error, hence opt-in; gate with `--deny W685`. |
| <a id="w686"></a>W686 | More usages for a feature than its multiplicity allows (REQ-TRS-USAGE-013, -014, GH #627). The usages that count for a part, item or port feature of a usage's definition chain (as for `W685`: a child element or `features:` entry that `subsets:`, `redefines:` or is named after it, or one inherited through `subsets:`) add up their effective lower bounds; when the sum exceeds the feature's finite upper bound (or that of a redefinition of it in the usage), the usage is reported, with or without `isComplete`. A usage with no `multiplicity:` of its own takes the feature's (SysML v2 §7.6.3), so three `f :> filter` under `filter [1..2]` count 1 each, and two `w :> wheels` under `wheels [4]` count 4 each: the message lists the counted usages and suggests `multiplicity: "1"` for those that state none. For a reference, the distinct targets its declarations name are counted (two naming the same target count once). A usage subsetting another counted usage (`g :> f1 :> filter`) is not counted again. In the base model only usages present in every product count (a usage gated by `appliesWhen:` does not); `validate --config`/`--all-configs` count each product exactly. A count `W068` (a redefinition widening the multiplicity) or `E686` (values in one `value:`) already reports is not repeated. A warning because subsetting usages may share values in SysML v2 (counting them as distinct is this format's reading, as in the specification's `truck` example); gate with `--deny W686`. |
| <a id="w066"></a>W066 | A `features:` entry's `type:` names a definition or scalar type (`type: ScalarValues::Real`, `type: ISQ::MassValue`) instead of a usage kind (`Part`, `Port`, `Attribute`, …). `type:` is the usage kind only (REQ-TRS-FMT-005); write `typedBy: <it>`. The entry is still read as typed by it. A `Configuration`'s `features:` map is not checked. |

## MagicGrid overlay (E316, W307, MG010–MG070)

The MagicGrid method is supported as a **`custom_fields:` overlay** — see the
[MagicGrid guide](../model-guide/magicgrid.md). The `MG###` namespace is **opt-in**:
these checks fire only under the MagicGrid profile (`[profiles.<name>] magicgrid = true`,
e.g. `validate --profile magicgrid`). They validate `mg_`-prefixed `custom_fields:`
and the base `actors:` field, all of which stay inert in the base format. The
`MG010`–`MG070` findings are **Error** severity; the coverage checks `MG080`–`MG083` are warnings. `E316` (above) is a base-format check that
always runs; `W307` (above) is advisory until promoted.

| Code | Condition |
|---|---|
| MG010 | An `actors:` entry (on a `UseCaseDef`/`UseCase`/use-case-style `RequirementDef`/`Requirement`) resolves to no model element |
| MG011 | An `actors:` entry resolves to an element that is not a `Part`/`PartDef` |
| MG012 | A referenced actor `Part`/`PartDef` is not marked `custom_fields: { mg_external: true }` — a non-external actor is a B3 modelling error |
| MG013 | A non-`draft` `UseCaseDef` declares an empty or absent `actors:` list |
| MG020 | `custom_fields.mg_cell` is not one of the recognised coordinates `B1`–`B4`, `W1`–`W4`, `S1`–`S4` |
| MG021 | An element's `type` is incompatible with the pillar implied by its `mg_cell` column (col1→Requirement; col2→UseCase/Action/State; col3→Part/Port/Interface/Connection; col4→Constraint/Calculation/AnalysisCase) |
| MG030 | `custom_fields.mg_moe: true` on an element that is not a `CalculationDef` or `AnalysisCase` |
| MG031 | `mg_moe_measures` is absent, or does not resolve to a `Requirement`/`RequirementDef` |
| MG032 | `mg_moe_direction` is absent or not `maximize`/`minimize` |
| MG033 | `mg_moe_threshold`/`mg_moe_objective` not numeric or inconsistent with the direction (`maximize` ⇒ objective ≥ threshold; `minimize` ⇒ objective ≤ threshold); or `mg_moe_weight` present and not numeric in `[0, 1]`, or a recorded-measurement field malformed — `mg_moe_source` not `expression`/`measurement` (or `measurement` with neither `mg_moe_measurement` nor a non-empty `mg_moe_variables`), `mg_moe_aggregate` not `mean`/`max`/`p95`/`last`, `mg_moe_measurement` empty, `mg_moe_unit` not a unit a measurement can be converted to |
| MG034 | warning on a MagicGrid MoE/MoP: an unknown `mg_moe*`/`mg_mop*` key (with a "did you mean" hint); a missing `mg_moe_direction`/`threshold`/`objective`, `mg_moe_weight` (not asked of a MoE that is another's input) or `mg_moe_unit`/`mg_moe_measurement` (not asked of a MoE with `mg_moe_variables`/`mg_moe_inputs`); threshold equal to objective; ranked-MoE weights not summing to 1; an `mg_moe_inputs` entry that names no MoE, or a cycle of inputs; an `expression:` name bound by no `mg_moe_variables`, `mg_moe_inputs` or Configuration `parameterBindings` key |
| MG040 | `custom_fields.mg_layer` is present on a `Part`/`PartDef` and is not `logical` or `physical` |
| MG041 | A `Part`/`PartDef` with `mg_layer: logical` has no `Allocation` to a `physical` element |
| MG042 | A `logical` and a `physical` `Part`/`PartDef` share a direct `supertype:`/`typedBy:` link — relate the layers only through an explicit `Allocation` |
| MG050 | `custom_fields.mg_mop: true` (a Measurement of Performance) on an element that is not a `CalculationDef`, `ConstraintDef`, or `AnalysisCase` |
| MG051 | `mg_mop_refines` is absent, or does not resolve (by qname/id) to a model element |
| MG052 | `mg_mop_refines` resolves to an element that is not marked `custom_fields: { mg_moe: true }` — a MoP must refine an MoE |
| MG060 | `custom_fields.mg_soi: true` (the System of Interest) on an element that is not a `Part`/`PartDef` |
| MG061 | More than one element in the model is marked `mg_soi: true` — a MagicGrid model has a single system of interest |
| MG062 | An element is marked **both** `mg_soi: true` and `mg_external: true` — the SoI cannot also be external to itself |
| MG070 | `custom_fields.mg_variant: true` on an element that is not a `Configuration` |
| MG080 | **Warning** (coverage) — a non-`draft` B1 `Requirement` (`mg_cell: B1`) neither refined by a use case nor derived into a system requirement (orphan need) |
| MG081 | **Warning** (coverage) — a W2 functional-analysis element (`ActionDef`/`StateDef`, `mg_cell: W2`) allocated to no logical (W3) `Part`/`PartDef` |
| MG082 | **Warning** (coverage) — the model declares an external actor (`mg_external: true`) but no element is marked `mg_soi: true` (missing System of Interest) |
| MG083 | **Warning** (coverage) — an `mg_moe` element that no Measurement of Performance refines (empty `mopRefinedBy`) |

The `MG080`–`MG083` checks are the **completeness / gap-analysis** half of MagicGrid
validation: advisory warnings (draft-suppressed where applicable, gateable with `--deny`,
promotable via the profile). They are rolled up, with a readiness summary and a PASS/FAIL
verdict, by **`magicgrid --audit`** (`--json` for CI).

**Root-name cross-reference hint (`REQ-TRS-XREF-006`).** Qualified names are derived
relative to the model root, so the root package (`_index.md`) contributes **no**
segment — a reference starts at the first sub-namespace
(e.g. `ProblemDomain::WhiteBox::…`), never `<RootName>::ProblemDomain::…`. When an
unresolved cross-reference begins with the root package's `name:` followed by `::`
and the *stripped* remainder resolves, the tool appends a diagnostic **hint** naming
the corrected reference. The hint augments the existing unresolved-reference finding
(`E102`/`E103`/`E311`/`E316`/`E502`/`E503`/`E506`/`E632` and the structural
supertype/typedBy/subsets/redefines and satisfies resolution errors `E110`–`E114`); it is advisory
only — it never changes resolution and never rewrites the model. It does not fire
when the root package has no `name:`, nor when stripping the prefix still does not
resolve.

## Naming (W042)

| Code | Condition |
|---|---|
| <a id="w042"></a>W042 | A qualified-name segment — an element's own name or a package/directory name — is not a SysMLv2 basic name (`[A-Za-z_][A-Za-z0-9_]*`) and is not a stable id; rename using `_` or CamelCase. Hyphenated names cannot be referenced in `appliesWhen`/`parameterConstraints` (`-` is the subtraction operator). `Allocation` (and every other name-identified type) is identified by its file name, so a file named after a project id scheme such as `SC-DC-001-Implementation.md` raises it: name such files with underscores (`SC_DC_001_Implementation.md`) or CamelCase, and keep the human title in `name:`. |
| <a id="w065"></a>W065 | An id-identified element (`Requirement`, `TestCase`, `ADR`, `PlanningItem`, …) is stored in a file whose stem differs from its `id` (convention: `<id>.md`, so the element is findable by id in the file tree). Opt-in (`[ids] check_file_names = true` in `.syscribe.toml`); draft-suppressed; skipped for synthesized/plugin/annotation elements. Gate with `--deny W065`. MCP `create_element` writes `<id>.md` for these types. |

## Additional stable-ID prefixes (W046)

Each id-identified element type accepts a built-in prefix (`REQ` for `Requirement`, `TC` for `TestCase`, … `FEAT` for `FeatureDef`). A project may declare **additional** prefixes per type in the `[ids.prefixes]` table of `<model_root>/.syscribe.toml` — keyed by element-type name, each value a list of extra prefixes. Extras are strictly **additive** (the built-in always stays valid) and **pure identity** (they affect only id validation and id-based resolution — `reqClass`, `domain`, etc. are untouched). Each prefix must match `^[A-Z][A-Z0-9]{1,11}$`.

```toml
[ids.prefixes]
Requirement = ["STK", "SYS"]   # STK-SCHED-001 and SYS-SCHED-001 are now valid Requirement ids
TestCase    = ["QT"]
```

| Code | Condition |
|---|---|
| <a id="w046"></a>W046 | An `[ids.prefixes]` entry is malformed: the key is not an id-identified element type, **or** a prefix string does not match `^[A-Z][A-Z0-9]{1,11}$` (uppercase, 2–12 chars, starting with a letter). The offending entry/prefix is ignored; well-formed siblings still take effect. Also an `[ids] reservation_ttl` that is not a positive whole number and a unit (`24h`, `30m`, `7d`, `90s`); the 24 h default then applies. |

## Built-in standard-library types (W043, W044)

| Code | Condition |
|---|---|
| <a id="w043"></a>W043 | A type reference (`supertype`/`typedBy`/`returnType`/parameter `type`) names a member of a **closed** auto-imported package (`ScalarValues`, `Base`) that the package does not declare — e.g. `ScalarValues::Flota` — a likely typo; the message lists the package's known members. Recognised members (`ScalarValues::{Integer,Real,Natural,Boolean,String}`, `Base::{Anything,DataValue}`) resolve cleanly with no `W404`/`W043`. The **open** packages `ISQ`/`SI` are curated-recognised (clean, no `W404`) but **lenient** — an unrecognised `ISQ`/`SI` member is never flagged `W043`. |
| <a id="w044"></a>W044 | An element/feature declares **both** a recognised `ISQ` quantity type (`typedBy:`/parameter `type`) **and** a recognised `SI` unit (`unit:`) whose **physical dimensions differ** — e.g. `typedBy: ISQ::MassValue` with `unit: SI::metre`. The message names both and their dimensions (over the seven SI base quantities). Lenient when either side is unrecognised (e.g. a domain unit like `USD`). |
| <a id="w057"></a>W057 | An `ISQ::` quantity type or `SI::` unit is not known to this tool's tables (a subset of the SysML v2 library); SI prefixes (`k`, `M`, `m`, `µ`/`u`, `n`, … and `kilo`, `milli`, …) are parsed, so `kN`, `mm`, `MHz` are known — usually a typo; no dimensional check is possible for it. A bare `unit:` (`kg`, `kgg`) that is not known is `W057` only when it is a near miss of a known unit, with a `did you mean` hint; any other domain unit (`USD`, `percent`) stays permissive, and units declared under `[units]` in `.syscribe.toml` are known (REQ-TRS-FMT-002) |
| <a id="w056"></a>W056 | A `connections:` endpoint's later segment (the port after the part) is not found on the part it follows — advisory; models often wire a sibling port loosely |

## Stereotypes — metadata applications (E317, E318, E322–E329, E650, E651, W045, W316, W650)

SysMLv2 has no UML stereotypes; a stereotype is a `MetadataDef` applied to an element via its `metadata:` field (bare reference, or a map whose `apply`/`def` names the def and whose other keys are tagged values).

| Code | Condition |
|---|---|
| <a id="e317"></a>E317 | A `metadata:` application does not resolve to a `MetadataDef` (unresolved stereotype). The root-name hint applies. A `metadata:` list on a `features:` entry (at any depth) is checked the same way, and so are its tagged values (`W045`, `E318`, `E322`–`E327`); the message names the entry by its path, `inline feature 'outer.inner'` (REQ-TRS-USAGE-008). |
| <a id="e318"></a>E318 | A `metadata:` application names a `MetadataDef` whose `annotates:` does not include the annotated element's type (directly or via the abstract `Element`/`Definition`/`Usage` metaclasses) — stereotype not applicable to this element kind. Standard-library metadata (`ModelingMetadata`, `RiskMetadata`) is recognised (no `E317`). |
| <a id="w045"></a>W045 | A tagged-value key in a `metadata:` application is not a declared `features:` attribute of the referenced `MetadataDef` (likely typo / undeclared attribute). Also for an application on a `features:` entry (REQ-TRS-USAGE-008). |
| <a id="e322"></a>E322 | A tagged value has the wrong type or a unit of a different dimension than its `MetadataDef` feature declares (`typedBy`, `unit`); also raised on the definition when a feature's `default` violates its own typing. |
| <a id="e323"></a>E323 | A tagged value is outside the feature's declared `range` (`lo..hi`). |
| <a id="e324"></a>E324 | A tagged value is not in the feature's declared `enumValues`. |
| <a id="e325"></a>E325 | A tagged value has fewer or more values than the feature's declared `multiplicity` (an omitted required value included; a `default` counts as one value). |
| <a id="e326"></a>E326 | A reference-typed tagged value (`typedBy:` an element-type name such as `PartDef`) does not resolve, or resolves to an element of another type. |
| <a id="e327"></a>E327 | A `constraints:` entry of a `MetadataDef` evaluates false for an application (`A implies B` is accepted), or does not parse (reported on the definition). |
| <a id="e328"></a>E328 | An abstract `MetadataDef` (`isAbstract: true`) is applied directly; apply a specialisation of it. |
| <a id="e329"></a>E329 | A `MetadataDef` `supertype:` is not a valid specialisation: it does not resolve, is not a `MetadataDef`, is on a cycle, or the sub-definition widens a `range`, adds `enumValues`, or `annotates` a kind its supertype does not. |
| <a id="w316"></a>W316 | `[metadata] profiles` in `.syscribe.toml` names an element that is not a package with `profile: true` (or does not exist). |
| <a id="e650"></a>E650 | A `MetadataDef` `checks:` entry fails on an element that carries the stereotype (`severity: error`, the default), or the entry is malformed — no `expr:`, a bad `severity:`, an expression that does not parse, or a call naming a stereotype that does not exist (reported on the definition). |
| <a id="w650"></a>W650 | A `MetadataDef` `checks:` entry with `severity: warning` fails on an element that carries the stereotype. Draft-suppressed; gate with `--deny W650`. |
| <a id="e651"></a>E651 | A stereotype selector is malformed (a mapping needs `stereotype:`, optional `where:`; or the string `Def where <expr>`), its `where` expression does not parse, or it names no `MetadataDef`. Reported on the TestPlan whose `selection.stereotypes` holds it. |
| <a id="e660"></a>E660 | An `ArchitectureRule` of kind `forbid-dependency`, `allow-only` or `layering` (`severity: error`) is violated: a component chosen by `from` depends, directly or through a chain of connections, usages and allocations (and performed actions and operation calls when `via` names `performs`, `operations`), on one chosen by `to`. The message names the rule and the whole path. |
| <a id="w660"></a>W660 | The same violation under `severity: warning`. |
| <a id="e661"></a>E661 | An `ArchitectureRule` of kind `independence` (`severity: error`) is violated: the two chosen sets both depend on a shared component. One finding per shared component, with a path from each set. |
| <a id="w661"></a>W661 | The same violation under `severity: warning`. |
| <a id="e662"></a>E662 | An `ArchitectureRule` is malformed — id not `AR-…`, `name` missing, unknown `kind`, `from`/`to` missing (where the kind needs them), `layers` or `maxDepth` missing or malformed, a malformed waiver or a selector with an unknown key, an empty selector, a bad domain or an unknown stereotype, a bad `via` or `severity` — and is not evaluated. |
| <a id="e663"></a>E663 | An `ArchitectureRule` of kind `max-depth` (`severity: error`) is violated: a dependency chain starting at a chosen component is longer than `maxDepth`. The message names the rule, the start, the depth and the chain; a chain contained in a longer reported one is not reported again (REQ-TRS-ARCH-007). |
| <a id="e670"></a>E670 | An operation's `errors:` is wrong: an entry does not resolve or is not an `ItemDef`, `AttributeDef` or enumeration, or the operation is asynchronous (`isAsync: true`) and so returns nothing (REQ-TRS-OPS-001). |
| <a id="e671"></a>E671 | An operation's `realizedBy:` does not resolve to an `ActionDef` (REQ-TRS-OPS-002). |
| <a id="e672"></a>E672 | An operation's signature differs from that of the `ActionDef` that realises it: a parameter the action lacks, an extra action parameter, a different direction, type or unit, or a return that does not correspond (one finding per difference; REQ-TRS-OPS-003). |
| <a id="e673"></a>E673 | A sub-action's `operation:` is on something other than a `SendAction`/`PerformAction`, or does not name an operation (`<owner>::<name>`: the owner does not resolve or declares no such operation) (REQ-TRS-OPCALL-001). |
| <a id="e674"></a>E674 | A call that names an operation passes an argument that is not one of its input parameters, or omits an `in`/`inout` parameter (REQ-TRS-OPCALL-002). |
| <a id="e675"></a>E675 | An argument value of a call that names an operation has a different kind (number, boolean, string) or unit dimension than its parameter declares, found statically; names and untypable values are not checked (REQ-TRS-OPCALL-003). |
| <a id="e680"></a>E680 | An `AttributeDef`'s `range:` (or a `features:` entry's) is not an interval (`lo..hi`, `[lo, hi]`, `(lo, hi)`, `[lo, hi)` or `(lo, hi]`, with `lo <= hi`; `*` for an open end: `[0, *)`, `(*, 85]`, `0..*`, `*..85`) or not text, or its `pattern:` is not a valid regular expression (REQ-TRS-DATA-001). A `*` end with a square bracket (`[0, *]`), `*` on both ends, and `inf`/`+inf`/`-inf` are refused; the message names the cause and `*` (REQ-TRS-DATA-005). |
| <a id="e681"></a>E681 | An `AttributeDef`'s `default:` is outside its (inherited) `range:`, not a number under a numeric range, or does not match its `pattern:` (REQ-TRS-DATA-002). |
| <a id="e682"></a>E682 | A `value:` is outside the `range:` (converted to its `unit:`) or does not match the `pattern:` of its feature's *effective type* (REQ-TRS-DATA-003, REQ-TRS-USAGE-002). The effective type is the feature's own `typedBy:`, resolved from the owner's package outward like `E111` (so `typedBy: Sub::Small` inside `Ecu` is `Ecu::Sub::Small`); else that of the feature it redefines, explicitly or by name; else that of the feature it subsets, transitively. A usage that redefines `PduDef::length` therefore needs no `typedBy:` to be checked. Covers `features:` entries at every nesting depth (named by their path, `nest.inner`) and usage elements. A `range:`/`pattern:` written on the entry itself, or on the entry it redefines, is checked too (REQ-TRS-USAGE-006). A list is checked member by member. A value bound to a feature parameter (`{{Feature.param}}`) is checked against the value it takes in every stored Configuration, also by plain `validate`; the message names the placeholder, the value and the Configurations that give it (`… is bound to {{Features::Radio.channel}}, which is 150 in CONF-DEMO-002, outside the range [1, 100] of Types::Channel`), and `--config`/`--all-configs` name their Configuration the same way, once. A Configuration checks nothing where the element or entry is inactive, the parameter's feature is not selected, the parameter has no value (`E243`/`W245`), or the parameter is still open at its `bindingStage:` and not bound there (REQ-TRS-VARVAL-009, GH #625). The same holds for `E684` and an `AttributeDef` default (`E681`). When gated alternatives of the redefined feature disagree on the type, the value is checked per Configuration only; an unresolved type or redefinition is not checked (`E111`/`E113` report it). |
| <a id="e683"></a>E683 | A specialising `AttributeDef` widens its supertype: a `range:` not contained in the supertype's (an open end of the supertype is not covered by a closed end; a subtype may close a `*` end, never open a closed one, REQ-TRS-DATA-005), or a different `pattern:` (REQ-TRS-DATA-002). Also a `range:`/`pattern:` on a `features:` entry that does not narrow its effective type's, or that of the entry it redefines (REQ-TRS-USAGE-006). `MetadataDef`, `FeatureDef` and `FeatureModel` entries keep their own meaning of `range:`. |
| <a id="e684"></a>E684 | A value of an enumeration-typed feature is not a literal of the feature's enumeration (REQ-TRS-USAGE-003, SysML v2 §7.8). The enumeration is the feature's effective type (see `E682`), so a usage that redefines `crc : Crc16Mode` is checked without restating the type. `Crc8Mode::CRC_8_TABLE` on a `Crc16Mode` feature names both enumerations; a bare `CRC_8_TABLE` lists the literals, closest first. Fix: use one of the listed literals, bare or as `Enum::lit`. `Crc16Mode::CRC_16_NOPE` (a literal its own enumeration lacks) stays `E124`. |
| <a id="e685"></a>E685 | A reference value names no element (REQ-TRS-USAGE-004). A string `value:` is a reference when the feature is `isReference: true`, or its effective type is an occurrence or structure definition (`PartDef`, `ItemDef`, `PortDef`, `OccurrenceDef`, `ConnectionDef`, `InterfaceDef`, `ActionDef`, `StateDef`, …). It names a qualified name (relative to the owner's package, walking outward, like `typedBy:`), a stable id, or a feature of an enclosing namespace (`slotA` inside `Board`), optionally followed by a feature chain into inline features: `Ecu::Board::slotA` or `Ecu::Board.bank.deep`. A unique display name is not enough. |
| <a id="e686"></a>E686 | The number of values in a `value:` lies outside the feature's effective multiplicity (REQ-TRS-USAGE-005). A scalar is one value, a list as many as its entries. The effective multiplicity is the feature's own `multiplicity:`, else that of the feature it redefines or subsets, else the SysML v2 §7.6.3 default — `1..1` for an attribute, item, part or port usage owned by a definition or usage. A named bound (`0..n`) is not compared; a vector or collection library type takes a list as one value. |
| <a id="e687"></a>E687 | A variation holds something other than variants (REQ-TRS-USAGE-007, SysML v2 §7.6.7): a usage owned by an `isVariation: true` element that is not `isVariant: true` (a variation's `features:` entries are implicitly its variants), or a variation definition whose `supertype:` is a variation (a variation does not specialise a variation). Checked on every origin. Fix: mark the member `isVariant: true` or move it out of the variation; specialise the variation's base definition instead. |
| <a id="e688"></a>E688 | A feature that redefines a variation usage (explicitly or by name) chooses something that is none of its variants (REQ-TRS-USAGE-007). A choice is a `typedBy:` naming a variant or a variant's type, a `subsets:` naming a variant, or a `value:` naming a variant (bare, or as a qualified name or feature chain); the message lists the variants. A redefinition that states none of these (or restates the variation's own type) leaves the choice open and is not a finding. The variants of a variation usage are its owned `isVariant: true` usages, the usages naming it in `variantOf:` and its `features:` entries; those of an inline variation entry (`isVariation: true` on a `features:` entry) are its nested entries. A variant typed by a definition unrelated to its variation is not a finding: SysML v2 implies the specialization. Checked on every origin. |
| <a id="e690"></a>E690 | The static memory of the components allocated to a hardware part (and of everything they contain, each counted once) exceeds `capacity × margin / 100` for a resource it declares a capacity for (`ramCapacity`, `flashCapacity`, `nvmCapacity`); RAM includes `stack`. Names the part, the resource, the use, the limit and the contributors, largest first (REQ-TRS-BUD-002). |
| <a id="e691"></a>E691 | A budget field is malformed: a size (`ram`, `flash`, `nvm`, `stack`, `ramCapacity`, `flashCapacity`, `nvmCapacity`) that is negative, not a number or `<number> <unit>`, or has an unknown or ambiguous unit (`KB`; use `kB` or `KiB`), or a `margin` outside 0–100 (REQ-TRS-BUD-001). Also: a `period` or `deadline` that is not a positive duration, a `priority` that is not an integer, a malformed `cpuMargin`, or a `scheduling` other than `edf`/`rate-monotonic` (REQ-TRS-BUD-004). `priority:` is this integer only on a `PartDef`/`Part`; on a `PlanningItem` it is an urgent/high/medium/low level ([`E729`](#e729)). |
| <a id="e692"></a>E692 | The CPU utilisation of the tasks (software parts with a `period` and a `wcet` duration) allocated to a hardware part that declares `cpuMargin` or `scheduling`, counting contained components once, exceeds its limit: the bound (1 for `edf`, Liu–Layland `n (2^(1/n) − 1)` for `rate-monotonic`) × `cpuMargin` / 100. Names the utilisation, the limit and the tasks, largest first (REQ-TRS-BUD-006). |
| <a id="e693"></a>E693 | A software part's `wcet` (when it is a duration) is greater than its `deadline` (REQ-TRS-BUD-005). |
| <a id="e694"></a>E694 | A `Requirement`'s `budgetChecks:` is malformed (not a list of mappings, an unknown key, a missing `element` or `resource`, a `resource` other than `ram`/`flash`/`nvm`/`cpu`, a `maxUtilisation` outside 0–100), or an entry's `element` does not resolve, is not a `PartDef`/`Part`, or declares no capacity for the resource (no `<resource>Capacity`; no `cpuMargin`/`scheduling` for `cpu`) (REQ-TRS-BUD-007). |
| <a id="w694"></a>W694 | A `budgetChecks:` entry of a `Requirement` fails: the utilisation is above the limit (`maxUtilisation`, else the part's margin, or its CPU bound × `cpuMargin`). Names the requirement, the element, the resource, the utilisation and the limit. A `verificationMethod: analysis` requirement whose checks all pass is verified by the roll-up and raises no `W002`/`W003` (REQ-TRS-BUD-007). |
| <a id="e730"></a>E730 | A part's `deploymentKind` is not one of `soc`, `core`, `partition`, `container`, `process`, `thread` (REQ-TRS-DEPL-001). |
| <a id="e731"></a>E731 | A deployment node contains (through `features:`) a node that is not of a later kind than its own, outermost first: `soc` > `core` > `partition` > `container` > `process` > `thread` (REQ-TRS-DEPL-001). |
| <a id="e732"></a>E732 | A component is allocated to two or more distinct parts that declare a `deploymentKind`, and is not marked `replicated: true` (REQ-TRS-DEPL-002). |
| <a id="e733"></a>E733 | A component is allocated to a deployment node that declares a lower `asilLevel` (QM < A < B < C < D) or `silLevel` than the component; nodes or components that declare none are not checked (REQ-TRS-DEPL-003). |
| <a id="w734"></a>W734 | A software component (`domain: software`, no `deploymentKind`) is deployed on no node: neither it, a part containing it, nor a part it contains is allocated to a part with a `deploymentKind`. Raised only when the model declares a deployment node (REQ-TRS-DEPL-004). |
| <a id="e740"></a>E740 | A part's `level` is not `component` or `unit` (REQ-TRS-UNIT-001). |
| <a id="e741"></a>E741 | A non-`draft` `level: unit` part has no `implementedBy:` code link (REQ-TRS-UNIT-002). |
| <a id="e742"></a>E742 | A non-`draft` `level: unit` part satisfies no requirement (REQ-TRS-UNIT-002). |
| <a id="e743"></a>E743 | A non-`draft` `level: unit` part has no unit-level test: no `testLevel: L1` TestCase verifies it or a requirement it satisfies (REQ-TRS-UNIT-002). |
| <a id="e744"></a>E744 | A non-`draft` `level: unit` part is contained (through `features:`) by no part with `level: component` (REQ-TRS-UNIT-002). |
| <a id="w662"></a>W662 | An `ArchitectureRule` selector (`from` or `to`) chooses no component, so the rule would pass without checking anything. |
| <a id="w663"></a>W663 | The same violation under `severity: warning`. |
| <a id="w664"></a>W664 | An `ArchitectureRule` waiver is expired — under `validate --as-of <date>` only, when `expires` is that date or earlier, so it no longer suppresses anything (plain `validate` reads no clock and applies every well-formed waiver; ADR-SYS-RECUR-001) — or suppresses nothing (REQ-TRS-ARCH-008). |
| <a id="w740"></a>W740 | A `level: unit` part has an `implementedBy:` local path that names no symbol (`path#symbol`); remote URIs and package references are not judged (REQ-TRS-UNIT-002). |

## Audit policy configuration (W934)

| Code | Severity | Condition |
|---|---|---|
| <a id="w934"></a>W934 | Warning | a malformed `[audit]` entry in `.syscribe.toml` (unknown key, a `fail_on` entry that is not a finding code, a `fail_on_asil` level outside A–D); the entry is ignored and the default policy kept |
## Cyber risk configuration (E640, E641, W640–W642)

GH #222. The `[cyber]` table of `.syscribe.toml` selects and tunes the ISO/SAE 21434 risk/CAL method (see the [ISO/SAE 21434 guide](../guides/iso-21434.md)). The built-in `annex` tables are *example* tables, not normative.

| Code | Severity | Condition |
|---|---|---|
| <a id="w640"></a>W640 | Warning | A `[cyber]` entry in `.syscribe.toml` is malformed (unknown key, bad `method`, unknown impact/feasibility/vector key, non-integer points, non-increasing attack-potential thresholds, bad `CALn`/level/value); that entry is ignored and the default applies |
| <a id="w641"></a>W641 | Warning | A `ThreatScenario`/`AttackStep` supplies some but not all five attack-potential factors (`elapsedTime`, `expertise`, `knowledge`, `windowOfOpportunity`, `equipment`); the partial set is ignored |
| <a id="w642"></a>W642 | Warning | A `ThreatScenario`/`AttackStep` declares an `attackFeasibility` that differs from the one its attack-potential factors compute to; the declared value is used |
| <a id="e640"></a>E640 | Error | A per-category impact rating (`safetyImpact`, `financialImpact`, `operationalImpact`, `privacyImpact`) on a `DamageScenario` is not one of `severe · major · moderate · negligible` |
| <a id="e641"></a>E641 | Error | An attack-potential factor value is neither a known label of its (configurable) table nor a non-negative integer |

## Security-analysis completeness (E960–E965, E967, W960–W979)

Completeness and consistency checks for the ISO/SAE 21434 / IEC 62443 analysis elements (GH #219, #220, #221). Weakest-link note: an `AND` attack-tree gate rolls up as the MIN of its inputs' feasibility and an `OR` gate as the MAX; there is no attack-potential sum mode.

| Code | Condition |
|---|---|
| <a id="e960"></a>E960 | A typed security field has the wrong YAML shape — `securityProperty` / `derivedFromCybersecurityGoal` is neither a string nor a list of strings (a mapping, number, ...); the message names the field (previously a misleading E002 "not valid YAML"). Both fields now accept a string or a list. |
| <a id="e961"></a>E961 | A `TARASheet` section-table row (`assetTable`/`damageTable`/`threatTable`/`goalTable`/`controlTable`) is not a mapping or has no `id:` — it is silently dropped from validation and the risk views (mirrors FMEA `E923`). |
| <a id="e962"></a>E962 | A `TARASheet` row has an unknown key or does not deserialize as an element — the field would be silently ignored (mirrors FMEA `E922`). |
| <a id="e963"></a>E963 | `Asset.assetOwner` does not resolve to a model element. |
| <a id="e964"></a>E964 | `Asset.relatedSafetyGoal` does not resolve, or resolves to something other than a `SafetyGoal`. |
| <a id="e965"></a>E965 | Cycle (including a gate listing itself) in an attack tree's `AttackTreeGate.inputs` — the feasibility roll-up is undefined. |
| <a id="e967"></a>E967 | `VulnerabilityReport.threatScenarios` does not resolve to a `ThreatScenario`. |
| <a id="w960"></a>W960 | Non-draft `ThreatScenario` whose risk cannot be determined (no resolvable `damageScenarios`, no linked `damageSeverity`, or no `attackFeasibility`) — `cyber-risk` reports risk=unknown. |
| <a id="w961"></a>W961 | Non-draft `DamageScenario` listed in no `ThreatScenario.damageScenarios` (orphan; contributes to no risk). |
| <a id="w962"></a>W962 | Non-draft `DamageScenario` with no `assets` (ISO/SAE 21434 §15.3). |
| <a id="w963"></a>W963 | `ThreatScenario` with `riskTreatment: reduce` that no `CybersecurityGoal.threatScenarios` lists — the reduction is realised by no goal/control. |
| <a id="w964"></a>W964 | `ThreatScenario` with `riskTreatment: retain` on a computed high/critical risk and no `residualRisk` rationale. |
| <a id="w965"></a>W965 | `ThreatScenario` declares `residualRisk` but no `riskTreatment`. |
| <a id="w966"></a>W966 | An attack tree has more than one root node (no single top gate/step) — its feasibility is not computed. |
| <a id="w967"></a>W967 | An `AttackStep` has no `attackFeasibility` — the tree cannot be rolled up and `W035` is silently skipped. |
| <a id="w968"></a>W968 | An `AttackTreeGate` lists the same input more than once. |
| <a id="w969"></a>W969 | Non-draft `SecurityControl` with no `implementsGoals`. |
| <a id="w970"></a>W970 | Non-draft `CybersecurityGoal` with no `threatScenarios`. |
| <a id="w971"></a>W971 | A `PartDef`/`Part` belongs to more than one `Zone` (`Zone.members` / `inZone`). |
| <a id="w972"></a>W972 | A `Conduit` has `fromZone` and `toZone` naming the same zone. |
| <a id="w973"></a>W973 | An `approved` `Zone` or `Conduit` declares no `achievedSL`. |
| <a id="w974"></a>W974 | `VulnerabilityReport.cveId` is not of the form `CVE-YYYY-NNNN...`. |
| <a id="w975"></a>W975 | `VulnerabilityReport.status` is not in the documented vocabulary (`draft`, `open`, `triaged`, `investigating`, `in_progress`, `mitigated`, `resolved`, `fixed`, `accepted`, `wont_fix`, `closed`, `not_affected`, `false_positive`, `deprecated`). |
| <a id="w976"></a>W976 | `VulnerabilityReport` is `mitigated`/`resolved`/`fixed`/`closed` but names neither `mitigatedBy` nor `fixedIn`. |
| <a id="w977"></a>W977 | `VulnerabilityReport` is `accepted`/`wont_fix` with no `rationale:` (frontmatter or a Rationale section). |
| <a id="w978"></a>W978 | `VulnerabilityReport.cvssVector` is not a CVSS vector string, `cvssSeverity` is not `none`/`low`/`medium`/`high`/`critical`, or it disagrees with the bucket of `cvssScore` (0 none, <4 low, <7 medium, <9 high, else critical). |
| <a id="w979"></a>W979 | Unresolved `VulnerabilityReport` (open/triaged/investigating/in_progress) with `cvssScore >= 7.0` and no `threatScenarios` link. |
