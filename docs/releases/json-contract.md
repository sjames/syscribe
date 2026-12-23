# JSON contract changelog

The `--json` forms a front end depends on are published contracts (GH #413): each carries a `schemaVersion` and has a
JSON Schema, printed by `syscribe schema <name>` and checked against the real output in CI. `syscribe capabilities
--json` (also the `experimental.syscribe` field of the LSP `initialize` result) lists them with their versions.

**Rules.** Adding an optional property is compatible and does not change the version. Removing or retyping a property,
or changing what it means, bumps `schemaVersion` and is listed here. Clients ignore properties they do not know.

| Contract | Command | Version |
|---|---|---|
| `features` | `features --json` | 1.0 |
| `feature` | `feature <name> --json` | 1.0 |
| `configure` | `configure <Configuration> --json` | 1.0 |
| `residual` | `residual --config <Configuration> --json` | 1.0 |
| `matrix` | `matrix --json` | 1.0 |
| `diff` | `diff --config <A> --config <B> --json` | 1.0 |
| `feature-check` | `feature-check [--deep] --json` | 1.0 |
| `params-check` | `params check <FILE> --config <Configuration> --json` | 1.0 |
| `propagate` | `propagate --json`, MCP `propagate`, LSP `syscribe/propagate` | 1.0 |
| `scaffold` | `new … --json`, MCP `scaffold` | 1.0 |
| `bind` | `bind --json` | 1.0 |
| `timeline` | `timeline --json`, MCP `timeline`, LSP `syscribe/timeline` | 1.0 |
| `change-impact` | `change-impact --json`, MCP `change_impact`, LSP `syscribe/changeImpact` | 1.0 |
| `health` | `health --json`, MCP `health`, LSP `syscribe/health` | 1.0 |
| `children` | `children --json`, MCP `children`, LSP `syscribe/children` | 1.0 |
| `explain-feature` | `explain-feature --json`, MCP `explain_feature`, LSP `syscribe/explainFeature` | 1.0 |
| `show` | `show <element> [--config <Configuration>] --json` | 1.0 |
| `capabilities` | `capabilities [-m <root>] --json`, LSP `initialize` `capabilities.experimental.syscribe` | 1.0 |
| `model-changed` | LSP notification `syscribe/modelChanged` | 1.0 |
| `generator-request` | what `generate <alias>` writes to a generator plugin's stdin (`--print-request` prints it) | 2.1 |
| `generator-response` | what a generator plugin writes to its stdout | 1.0 |

The two generator schemas are not hand-written: they are derived from the Rust types that serialise the request and
parse the response (`ADR-SYS-GEN-002`, GH #592), so they cannot drift from the code. The request keeps
`protocolVersion: 1`; the same compatibility rule applies.

## Breaking changes

- **`generator-request` 2.0** (GH #626, `ADR-SYS-CFGVAL-003`, `REQ-TRS-CFGVAL-017`). In `variability.features[]` and
  `variability.parameters[]`, an own entry of a `derivedFrom:` Configuration that gives a key a different value than
  the nearest ancestor that authors it now has `source: "override"` (1.0 reported it as `own`), `decidedBy` the
  Configuration itself, and a new optional `overrides: {from, was}` — the ancestor (id, else qualified name) and the
  value it gave (a boolean for a feature, the bound value for a parameter). `overrides` is omitted on every other
  entry, so the `contractHash` of a model with no override is unchanged; a model with one gets a new hash, and
  `generate --check` reports that drift once. **Migration:** a generator that matches `source` exhaustively must
  accept `override`; one that only tells "this Configuration" from "an ancestor" treats `override` as `own`.
  `protocolVersion` stays 1 (the request's shape is unchanged) and `generator-response` stays 1.0. `params export`
  writes the override's source as `overrides <ancestor>: <value>`, as `show` prints it.

## Additive changes within 1.0

- GH #620 (`ADR-SYS-GEN-003`, `REQ-TRS-BT-050..052`): **`generator-request` 2.1** — `variability` gained an
  optional `guards[]`: `{id, kind, severity, status, items, checkAt, expr, reason?, example}`, one per rule the open
  items can break, with `expr` a JSON tree over a closed node set (`GuardExpr` in the schema) or `null` with `reason`.
  Omitted when empty, so a Configuration with nothing open keeps its `contractHash`. `residual` `breakable[]` items
  gained optional `guard`, `checkAt`, `expr` and `reason`; `params-check` `findings[]`, `undetermined[]` and
  `undeterminedRules[]` items gained an optional `guard`. `capabilities` gained `runtimeGuards` (since 0.67.0).
- GH #620 (`ADR-SYS-FEATLIFE-001`, `REQ-TRS-FEATLIFE-006`): a feature that is not active carries an optional
  `lifecycle` — in `generator-request` `variability.features[]` `{status, replacedBy}` (`replacedBy` omitted when
  empty), omitted for an active feature so a model without `status:` on a `FeatureDef` keeps its `contractHash`; in
  `features --json` items `{status, replacedBy, replacement}`; in `feature --json` and `show --json` (on a
  `FeatureDef`) the same plus `selectedBy` (Configuration status → ids). `configure --json` gained optional
  `retired` (qualified names) and `deprecated` (`[{feature, replacement}]`), each omitted when empty. The
  `/api/feature-model/diagram` feature marks gained optional `status`/`replacedBy` and the analysis a `retired`
  state. Validation gained `E246`, `E258`, `W236`, `W237`, `W241`; `E007` covers a `FeatureDef` status;
  `capabilities` gained `featureLifecycle` (since 0.67.0).
- GH #616 (`ADR-SYS-BT-003`, `REQ-TRS-BT-049`): `show --json` gained an optional `realisation` — `{stage, derived,
  consumes: [{item, kind: "feature"|"parameter", window: string|null, via, late?, decidedAt?}]}` (`late`/`decidedAt`
  only with `--config`), present for a design element with an effective `realisedAt:` and for a `FeatureDef` whose
  build variable reads a windowed item. `feature --json` gained an optional `realisations` (`{"" | <param>: [string]}`).
  In `generator-request`, a feature and a parameter gained an optional `latestAccepted` — the earliest realisation stage
  among its consumers present in the Configuration — omitted when none states one, so a model without `realisedAt:`
  keeps its `contractHash`. `build-config --format json` (not a published contract) gained an optional `"open"` list.
  Validation gained `E765`, `E766` and `W758`; `E230` also covers `realisedAt:` and `W757` a bad `build_stage`.
- GH #638 (`ADR-SYS-RECUR-001`): new `due --json` (also the MCP `due` tool) — `{schemaVersion: "1.0", asOf,
  within, items: [{id, qualifiedName, name, type, file, status, kind: "recurring"|"expiry", field, recurs, every,
  anchor: "floating"|"fixed"|null, on, grace, lead, until, lastDone, doneSource, nextDue, graceUntil, state,
  scheduleState, daysLeft, draft, rrule, undetermined}], counts: {<state>: n}}`; `state` is one of `overdue`, `due`,
  `soon`, `ok`, `never`, `failing`, `expired`, `expiring`, `ended`. `next --json` (MCP `next_item`) gained `asOf`
  and a per-candidate `due` (`{state, nextDue}` for a recurring item, else `null`); a skip may have `kind:
  "notDue"`. MCP `validate` gained an optional `asOf` argument (MCP `next_item` judges recurring items as of today). `show --json`/`list --json` carry
  `recurs`, `completions` and `repeats` when authored. The results sidecar (`.syscribe/results.json`) gained a
  top-level `record_dates` map (record key → `{ingestedOn?, lastPass?: {date, source}}`), absent when empty; record
  entries themselves are unchanged, so an older binary reads the file. `capabilities` gained `recurrence` (since
  0.67.0). Plain `validate` no longer raises `W943`; it is raised under `validate --as-of <date>`.
- GH #637 (`ADR-SYS-USERTYPE-001`): elements of a type the project declares in `[types]` of `.syscribe.toml` carry
  that type name in every `type` field (`list --json`, `show --json`, `export`, MCP), as any built-in name does.
  `show --json` (and MCP `get_element` with detail) gained `declaredFields` — `[{name, value, valueType, isDefault,
  description}]`, absent for any other element. New: `types --json` (`{types, ignored, inventory}`) and the MCP
  `element_types` tool (`{types, ignored}`); MCP `describe_type` gained `declaredTypes` (no `type`) and `declared` (a
  declared `type`). A baseline manifest gained `vocabularyDigest` (absent when the model declares neither `[types]`
  nor `[linkTypes]`). `capabilities` gained `userTypes` (since 0.67.0).
- GH #618 (`ADR-SYS-HPLE-002`, `REQ-TRS-HPLE-008`): a provenance `source` may have `kind: "drives"`, with `from` the
  driving parameter (`<FeatureDef qname>.<param>`) — a value a parameter takes from the parameter whose `drives:` names
  it. It appears wherever `bindTo` does: `configure --json` and `show --json` provenance, `timeline`, `diff`, `export`
  parameter rows, `params export` comments (`source: drives <driver>`) and `generator-request`
  (`variability.parameters[].source`, with `decidedBy`/`stage` of the driver's binding, as for `bindTo`). `bindTo`
  stays for a value propagated by a deprecated `bindTo:`; a `bindTo:` and a `drives:` stating the same edge report
  `drives`. A generator that matches `source` exhaustively must accept `drives`. The `parameters` row fields a View
  table may name gained `drives`.
- GH #626 (`REQ-TRS-CFGVAL-014`): the `bind` report gained `override` — `{from, was, declared, closed}` when the
  written value overrides an inherited one (`declared`: the key is in `overrides:` after the write; `closed`: the
  ancestor is staged, so the change is `E754` and refused), else `null`. `bind --override` adds the key to
  `overrides:` in the same write.
- GH #626 (`ADR-SYS-CFGVAL-003`, `REQ-TRS-CFGVAL-017`): a provenance `source` may have `kind: "override"` — an own
  entry of a `derivedFrom:` Configuration that changes the value the nearest ancestor naming the key gave it — with
  `from` (that ancestor's id) and `was` (its value: a boolean for a selection, the bound value for a parameter). It
  appears in `configure --json` (`provenance.selections[]`/`parameters[]`), `show --json` (`featureSelections[]`,
  whose `kind` enum gained `override`), `timeline` and `export`. `own` keeps its meaning for an entry that overrides
  nothing. (The `generator-request` resolved contract reported an override as `own` until its 2.0, above.) `capabilities` gained
  the `modelFormat` entry `configurationOverrides` (`Configuration.overrides`). Validation gained `W234`, `W235` and
  `E245`, and `E754` is now raised on an unstaged descendant of a staged ancestor too.
- GH #632 (`REQ-TRS-BT-040`, `REQ-TRS-BT-041`): `residual` gained an optional `breakable[]` — the constraints a staged
  Configuration's open choices can break, each `{kind: "parent"|"mandatory"|"group"|"requires"|"excludes"|
  "parameterConstraint", id: string|null, label, appliesWhen: string|null, items[], severity: "error"|"warning"|null,
  status: "breakable"|"unknown", example[{item, value: bool|number}]}` (empty for an unstaged Configuration).
  `params-check` gained an optional `undetermined[]` — `{id, expression, open[]}`, the `parameterConstraints:` entries
  that read a value the file does not set — and its `findings[]` may carry the new codes `E763`, `E764` and `W755`
  (a file whose values break a feature rule or a `parameterConstraints:` entry). Exit codes keep their meaning.
- `capabilities` was published (GH #629, `ADR-SYS-CAPS-001`, `REQ-TRS-CAPS-002`/`-003`) and gained two optional
  properties: `modelFormat` — `{ <name>: { since, covers[], ref } }`, one entry per model-format capability this
  build reads (presence means it reads it; there is no `false`) — and `build` — `{ commit: <40 hex> | null, dirty:
  bool | null, release: bool, source: "git" | "env" | "cargo-vcs-info" | "archive" | "unknown" }`. With `-m <root>`
  it also reports `modelRequires`, the model's `[syscribe] requires` list (or `null`), beside `modelMinVersion`.
  `version` stays the bare Cargo version; `features` keeps its meaning (commands). Outside the published contracts,
  the MCP and LSP `serverInfo.version`, `export --resolved` `meta.syscribeVersion`, a baseline's `tool_version` and
  the coverage `Basis.toolVersion` now carry the full version string with build metadata
  (`0.67.0-dev+9cf454ce[.dirty]`), and `policy --json` gained `requires`.

- `show` was published (GH #612, `REQ-TRS-BT-044`): `show <element> --json` is the element as MCP `get_element`
  with `detail` returns it (`qname`, `id`, `type`, `name`, `status`, `file`, `doc`, `frontmatter`, `contentHash`)
  plus `schemaVersion`; with `--config` it adds `config` and, for an element with a gated or bound entry,
  `entryBindings: [{path, binding: {open, presence, value?, dependsOn}}]`.
- `generator-request` and `generator-response` were published (GH #592). The request gained `variability` (the
  Configuration's resolved features, parameters and constraints, with `--config`) and `options` (the
  `[plugins.<alias>.options]` table); every earlier key is unchanged. The generator manifest
  (`.syscribe-generated.json`) gained an optional `stage`, written only when `--stage` is given.
- `residual` lists the parameters of a feature that is still `undecided` (a later stage can select it, so they can be
  bound now: REQ-TRS-GENVAR-005). The shape is unchanged.
- GH #606 (REQ-TRS-GENVAR-003): in `generator-request`, a feature's `source` may also be `mandatory` or `implied`
  (a mandatory feature no Configuration names, and a parent selected through a selected child, are now `selected`), and
  a `bindTo` parameter carries the `decidedBy` and `stage` of the binding of its source parameter, which closes it when
  made before `runtime`. `configure --json` and `timeline` list those selections with `source.kind` `mandatory` or
  `implied` (`implied` also has `by`, the child), and a `bindTo` value's `stage`. `residual` lists as closed a feature
  whose window closes exactly at the Configuration's stage, and no longer lists a parameter decided through `bindTo:`.
  The shapes are unchanged; `params export` hashes of affected models change (`W751` until re-exported).

- GH #587 (`ADR-SYS-EVXFER-002`, `REQ-TRS-EVXFER-009`): with `[results] transfer` on, a `matrix` row's
  `verdicts.<CONF>` entry gained an optional `globalWithheld: true` when a covering TestCase's global (config-less)
  pass is withheld from that Configuration because its verification slice varies between products; such an entry is
  now also present for a cell that is not passing or failing. Outside the published contracts: `results transfer
  --json` and MCP `results_transfer` gained `global[]` (`{testCase, function, scenario, environment, condition,
  unit, verdict, source: "global", state: "counted" | "withheld", reason}`); `testplan --json`
  `verdictByConfiguration[]` gained an optional `withheld[]` (`{testCase, reason}`); `results failures --json`
  gained an optional `withheld[]` (`{testCase, configuration, reason}`); MCP `ingest_results` gained the `config`
  argument and returns `config` and `notice` when they apply; `results attach --json` is new
  (`{configuration, dryRun, moved[], refused[]}`).

- `matrix` gained `gaps` (GH #424): one entry per cell needing work, with the action to take, the linked tests and, for `create-test`, a suggested test id. Existing properties are unchanged.

- `diff` gained `changes` (GH #423): each differing element with its type, side and `location` (file and line).

- GH #601 (`REQ-TRS-VARVAL-005`, `-007`): a `diff` `usages[]` entry gained an optional `changed` list —
  `{entry: "features:<path>", a: {value, unit?, type?, typedBy?}, b: {…}}` for a `features:` entry in both products
  whose value, unit, type or typedBy differs — and a `usages[]` entry is now also present for an element whose only
  difference is such a change (its `onlyInA`/`onlyInB` then `[]`). MCP `get_element` gained the `config` argument
  and echoes `config` in its result when given. `refs <Elem>.<attr> --json` gained `knockoutAlternatives`
  (`[{subject, grade, lens, source}]`) when an alternative group has one knockout subject per alternative. In
  `knockout --json`, an alternative of a gated group on the base model is keyed `Elem.attr[when <condition>]`
  (`[ungated]` for an ungated member), and a value bound to a feature parameter is `not-screened` with a `reason`
  starting `bound to <Feature>.<param>`. Every other key is unchanged.

## 1.0 — first published version

- `features`, `feature`, `configure`, `residual` and `diff` gained `schemaVersion: "1.0"`; the other fields are unchanged.
- `params check` gained `--json`; its exit codes are unchanged (`1` on errors, `2` when a `--deny`-ed code is raised).
- `syscribe schema` and `syscribe capabilities` were added.
