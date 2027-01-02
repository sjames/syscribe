# Model-Format Capabilities

A *model-format capability* is something a model can write that an older syscribe would ignore or misread: a
field, an element type, a `.syscribe.toml` key or a value form. Each has a stable name and the release that first
reads it (`since`). This page lists every capability of the current release; the binary you have installed is
the authority:

```bash
syscribe capabilities                                  # text, under "## Model format"
syscribe capabilities --json | jq '.modelFormat'       # name -> {since, covers, ref}
syscribe capabilities --json | jq '.modelFormat.recurrence'
```

## Declaring what a model needs

List the capabilities a model relies on in `[syscribe] requires` of `<model_root>/.syscribe.toml`, and
optionally the oldest release that may read it in `minVersion`:

```toml
[syscribe]
minVersion = ">=0.61.0"
requires   = ["recurrence", "userTypes", "configurationOverrides"]
```

- A syscribe that does not have a listed capability **refuses the model** (exit 1, before reading it), naming each
  missing capability with a did-you-mean for a misspelt one. An older tool therefore fails clearly instead of
  silently dropping a field.
- A syscribe older than `minVersion` refuses the model too, naming both versions.
- `validate` raises `W329` when the model uses a capability that `requires` does not list and whose `since` is
  above `minVersion` (every capability it uses when no `minVersion` is set), so the list stays complete as the
  model grows. Add the name it reports to `requires`. Nothing is raised when the model declares neither key.
- `minVersion` alone is not precise: a `-dev` build of `main` that predates a capability satisfies the version
  but cannot read the field. `requires` is the exact check.
- `syscribe -m <root> capabilities --json` also reports the model's `modelRequires` and `modelMinVersion`.

Before writing a field introduced recently, check that its capability is in this list (or in the output of the
installed binary), and add the name to `requires`.

## The capabilities

`covers` names what the capability reads: `<Type>.<field>` a frontmatter field, `config:` a `.syscribe.toml`
table or key, `type:` an element type, `value:` a value form of an existing field, `step:` a Gherkin step form.

| Capability | Since | Covers | Ref |
|---|---|---|---|
| `actionRanSteps` | 0.67.0 | `step:Then action <A> ran\|did not run\|ran <n> times`<br>`step:Then the actions <A>, <B> ran in this order`<br>`step:Then <part> ran action <A>\|did not run action <A>\|ran action <A> <n> times`<br>`step:Then <part> ran the actions <A>, <B> in this order` | GH #635 |
| `amendments` | 0.59.0 | `ADR.amendments`<br>`Requirement.amendments` | GH #454 |
| `blockedByQuestion` | 0.67.0 | `value:PlanningItem.blockedBy[]=PI-X#Qn` | GH #595 |
| `budgetVerification` | 0.67.0 | `Requirement.budgetChecks` | GH #565 |
| `calculationBuildVar` | 0.61.0 | `CalculationDef.buildVar` | GH #492 |
| `claimLease` | 0.67.0 | `config:[agents] claim_ttl` | GH #485 |
| `commitEvidenceRepo` | 0.67.0 | `PlanningItem.evidence[].repo` | GH #588 |
| `configurationOverrides` | 0.67.0 | `Configuration.overrides` | GH #626 |
| `crossTierConstraints` | 0.67.0 | `value:FeatureDef.requires\|excludes naming a FeatureDef of a subConfigurations: lower tier`<br>`value:FeatureModel.crossTreeConstraints[] naming a FeatureDef of a subConfigurations: lower tier` | GH #618, ADR-SYS-HPLE-002 |
| `effectiveSelection` | 0.67.0 | `value:Configuration.features implied ancestors and mandatory members` | GH #623 |
| `entryValuePlaceholders` | 0.67.0 | `value:features[].value{{}}`<br>`value:features[] same-name entries gated by appliesWhen` | GH #601, #625 |
| `evidenceTransfer` | 0.67.0 | `config:[results] transfer` | GH #584 |
| `featureExports` | 0.67.0 | `Package.exports`<br>`LibraryPackage.exports` | GH #618, ADR-SYS-HPLE-002 |
| `featureLifecycle` | 0.67.0 | `FeatureDef.status`<br>`FeatureDef.replacedBy`<br>`FeatureModel.featureTree[].status`<br>`FeatureModel.featureTree[].replacedBy` | GH #620, ADR-SYS-FEATLIFE-001 |
| `filelessBaselines` | 0.67.0 | `Package.elementBaselines` | GH #573 |
| `interactionCoverage` | 0.68.0 | `config:[variability] interaction_coverage` | GH #620, ADR-SYS-SAMPLE-001 |
| `linkProvenance` | 0.67.0 | `*.linkProvenance`<br>`*.elementLinkProvenance`<br>`config:[traceability] require_reviewed_links`<br>`config:[traceability] unattributed_links` | GH #552, #575 |
| `oneSidedRange` | 0.67.0 | `value:AttributeDef.range=[lo, *)\|(*, hi]\|lo..*\|*..hi`<br>`value:features[].range=[lo, *)\|(*, hi]\|lo..*\|*..hi` | GH #628 |
| `parameterDerivedFrom` | 0.61.0 | `FeatureDef.parameters[].derivedFrom` | GH #490 |
| `parameterDrives` | 0.67.0 | `FeatureDef.parameters[].drives` | GH #618, ADR-SYS-HPLE-002 |
| `planningAcceptance` | 0.67.0 | `PlanningItem.acceptance`<br>`PlanningItem.evidence[].criterion` | GH #624 |
| `planningPriority` | 0.67.0 | `PlanningItem.priority` | GH #622 |
| `realisationStage` | 0.67.0 | `*.realisedAt`<br>`config:[variability] build_stage` | GH #616, ADR-SYS-BT-003 |
| `recurrence` | 0.67.0 | `TestCase.recurs`<br>`PlanningItem.recurs`<br>`PlanningItem.completions`<br>`ReviewRecord.recurs`<br>`ReviewRecord.repeats`<br>`config:[due]`<br>`config:[types.<Name>] recurs\|doneField`<br>`config:[types.<Name>.fields.<f>] expires\|lead`<br>`value:<declared type>.recurs\|completions` | GH #638, ADR-SYS-RECUR-001 |
| `requirementLint` | 0.67.0 | `Requirement.earsPattern`<br>`Requirement.lintWaivers`<br>`type:Term`<br>`type:Glossary`<br>`Term.synonyms`<br>`Term.acronym`<br>`Term.avoid`<br>`Term.replacedBy`<br>`Glossary.terms`<br>`config:[reqLint]` | GH #586 |
| `residualConstraints` | 0.67.0 | `config:[variability] residual_constraints` | GH #632 |
| `runtimeGuards` | 0.67.0 | `value:generator request variability.guards[]`<br>`value:params check --json findings[].guard` | GH #620, ADR-SYS-GEN-003 |
| `stateEntryConditions` | 0.70.0 | `value:subStates[].appliesWhen`<br>`value:transitions[].appliesWhen` | GH #649 |
| `sysmlFeatureConditions` | 0.69.0 | `value:@SyscribeFeature in any definition, usage or package of a SysML submodel`<br>`value:@SyscribeFeature in a connect statement` | GH #644 |
| `unconditionalLoop` | 0.67.0 | `value:subActions[].loopKind=loop` | GH #580 |
| `unitTable` | 0.67.0 | `config:[units]` | GH #559, #562 |
| `usageCompleteness` | 0.67.0 | `*.isComplete` | GH #599, #614 |
| `usageSubsetting` | 0.67.0 | `*.references`<br>`*.crosses` | GH #580 |
| `userTypes` | 0.67.0 | `config:[types]`<br>`type:<declared type>`<br>`value:custom_fields typed by [types.<Name>.fields]`<br>`value:[linkTypes].sourceTypes\|targetTypes naming a declared type`<br>`value:[ids.prefixes] keyed by a declared type` | GH #637, ADR-SYS-USERTYPE-001 |

This table was generated from `syscribe capabilities --json` (`0.67.0-dev`). When a release adds a capability,
regenerate it from the new binary.
