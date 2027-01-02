**DISCLAIMER:** Syscribe is provided "as-is" without warranty of any kind. The authors accept no responsibility or liability for the use of this tool in safety-critical, life-critical, or mission-critical applications. Output from Syscribe must be independently reviewed and verified by qualified engineers before use in any certification, regulatory submission, or safety case. Compliance with applicable standards (ISO 26262, IEC 61508, DO-178C, ISO/SAE 21434, etc.) remains the sole responsibility of the user and their organisation.

---

This prompt supports two modes. Choose one and fill in the corresponding context block.

**Mode A — New model:** you are creating a model from scratch.
**Mode B — Change request:** you are adding requirements or making changes to an existing model.

---

## Mode A — New Model Context

*Fill in if creating a new model. Delete this block if using Mode B.*

```
Mode: NEW MODEL

System name:       [e.g. "Autonomous Inspection Drone"]
System short code: [e.g. "AID" — 2–6 uppercase letters, used in IDs]
Domain:            [e.g. "unmanned aerial vehicle for infrastructure inspection"]

Top-level stakeholder goals (3–5 bullet points):
  - ...

Architecture elements (hardware and software parts):
  - ...

Key interfaces between elements:
  - ...

Safety concerns (if any):
  - ...

Security concerns (if any):
  - ...
```

---

## Mode B — Change Request Context

*Fill in if modifying an existing model. Delete this block if using Mode A.*

```
Mode: CHANGE REQUEST

Change request title: [e.g. "Add redundant IMU requirement"]
Change description:   [What is changing and why — be specific]

Change type (pick all that apply):
  [ ] New stakeholder goal (new parent requirement, no derivedFrom)
  [ ] New derived requirement(s) under an existing parent
  [ ] Decompose an existing leaf requirement into sub-requirements
  [ ] Status update on existing requirement(s) (e.g. approved → implemented)
  [ ] Replace / supersede a requirement with a revised one
  [ ] New architecture element satisfying an existing requirement
  [ ] New interface or operation on an existing PortDef/InterfaceDef
  [ ] Supersede an existing ADR with a revised decision
  [ ] Amend an accepted ADR or approved requirement (record it in `amendments:`)
  [ ] Other: ...

Elements affected by this change (qualified names):
  - Requirements::SomeReq          (status: approved, reqDomain: software)
  - Decisions::SomeADR             (status: accepted)
  - AID::Avionics::FlightController (domain: software, satisfies: [REQ-XXX-001])
  - ...

Elements that must NOT change:
  - ...
```

---

## Discovering what the tool can do

This prompt covers the core authoring workflow. Syscribe has more commands, element types and fields than any prompt can list, and it grows — **do not guess; ask the tool.** Every answer below comes from the installed binary, so it is always current.

| You need | Run |
|---|---|
| The list of commands, grouped by purpose | `syscribe help` |
| One command's synopsis, flags and examples | `syscribe help <command>` (same as `syscribe <command> --help`) |
| Which element types the model uses / exist | `syscribe -m model/ types`, then `syscribe spec types` |
| The exact frontmatter for a type | `syscribe template <type>`, then `syscribe spec fields` |
| What a validation code means and how to fix it | `syscribe spec validation` (every code, one row each); MCP `explain_finding` |
| Format rules: directories, cross-references, multiplicity | `syscribe spec namespace`, `syscribe spec traceability`, `syscribe spec safety` |
| A topic beyond those: executable models, evidence, plants, diagrams, placeholders | `syscribe spec behaviour`, `spec evidence`, `spec diagrams`, `spec variability` |
| Which link types the project declares | `syscribe -m model/ link-types` |
| Which element types the project declares (`[types]`) | `syscribe -m model/ types` |
| Which binding-time stages a `bindingTime:` may name | `syscribe -m model/ timing` | Time load, validate and per-Configuration validation on this model (is it slow enough to need incremental revalidation?) |
| `syscribe -m model/ new feature\|configuration\|parameter …` | Scaffold a FeatureDef (derived FEAT id), a derived Configuration at a stage, or a parameter with window/range/unit — previewed, refused if it adds an error |
| `syscribe -m model/ health` | One cheap project summary: error/warning counts, orphan and unverified requirements, failing Configurations, with the command for each |
| `syscribe -m model/ binding-times` |
| What a (staged) Configuration still leaves to later stages | `syscribe -m model/ residual --config CONF-X` |
| Which rules the running system must enforce (open choices can break them) | `syscribe -m model/ residual --config CONF-X` (section "Constraints the open choices can break"; `[variability] residual_constraints = true` makes `validate` warn `W756`) |
| Which valid feature combinations no Configuration contains, and Configurations that would | `syscribe -m model/ sample --t 2` (read-only; `--write <dir>` writes them as draft Configurations; `[variability] interaction_coverage = 2` makes `validate` warn `W255`) |
| The file a system reads its `load`/`runtime` parameters from | `syscribe -m model/ params export --config CONF-X` |
| The coverage grid as known at a binding stage | `syscribe -m model/ matrix --stage load` |
| Whether this syscribe reads a field, type, `.syscribe.toml` key or value form a release added | `syscribe capabilities --json` → `modelFormat.<name>` (with `since`, `covers`) |

Rules of thumb:

1. **Before using a command, field, element type or flag you have not seen in this session, look it up** with the table above. An unrecognised key is not an error in itself, but it is ignored and raises `W047`.
2. **Before writing an element**, run `template <type>` — it prints the current schema, which is authoritative when it differs from an example in this prompt.
3. **After writing**, run `validate` and read each finding's code in `syscribe spec validation` rather than inferring its meaning from the message alone.
4. **If a task mentions simulation, fault injection, executable evidence, a plant, a context diagram, or a feature parameter placeholder (`{{Features::…param}}`)**, read Part 9e for the map, then `syscribe spec behaviour` / `spec evidence` and the *Execution* group of `syscribe help` — the prompt does not carry the detail.
5. **Before writing a field, element type, `.syscribe.toml` key or value form a recent release added** (e.g. `priority:` or `acceptance:` on a PlanningItem, `[units]`, `{{…}}` in a `features:` `value:`), check `syscribe capabilities --json`: the `modelFormat` entry that `covers` it names the capability. If the model's `.syscribe.toml` has `[syscribe] requires = [...]`, add that name to it (a syscribe without the capability then refuses the model instead of silently ignoring the field); `validate` warns `W329` for a capability the model uses and does not list. Never remove a name from `requires` to make an older syscribe accept the model.
6. Over MCP, the equivalents are `describe_type` (fields of a type), `explain_finding` (a code), `link_types`, and the `syscribe://spec/<section>` resources.

---

## CLI Tools

Use these commands throughout the workflow. Run them in the project root.

**Discovery and navigation:**

| Command | Purpose |
|---|---|
| `syscribe -m model/ show <qname\|id>` | Show element details and all fields |
| `syscribe -m model/ ls [qname]` | List namespace children (default: root) |
| `syscribe -m model/ tree [qname]` | Recursive namespace tree |
| `syscribe -m model/ find <pattern>` | Fuzzy search by name / ID / content |
| `syscribe -m model/ list <type> [scope] [--tag <t>]` | List elements of a type, optionally scoped; `--tag` filters by `tags:` |
| `syscribe -m model/ ls\|find\|list … --where custom.<key>[op<val>]` | Filter by `custom_fields:` (`=` exact, `=~` regex/substring, `~=` list-membership, bare key = presence) |
| `syscribe -m model/ types` | All element types present in the model with counts |
| `syscribe -m model/ search-text <query> [--type <T>] [--limit N]` | Ranked (BM25) full-text search over element text — find elements by what they *say* |
| `syscribe -m model/ stats [--json] [--group-by <facet>]` | Requirement population at a glance: status/domain/SIL/ASIL/package histograms + coverage/orphan rollups |
| `syscribe -m model/ digest [--limit N] [--offset N] [--status <s>]` | One compact NDJSON row per Requirement (~30 tokens) — bulk-scan a large model without reading files |
| `syscribe -m model/ untyped` | List elements with no `type:` field set |
| `syscribe -m model/ topics [--top N]` / `clusters [--k N]` / `summarize [--scope <q>] [--depth N]` | Large-model overview: distinctive keywords per package (TF-IDF), topical clusters, hierarchical content digest |
| `syscribe -m model/ sysml [--json]` | Inspect the SysMLv2 submodels (`sysmlSubmodel:`) ingested into the model |
| `syscribe -m model/ view render <View\|ViewDef> [--format tree\|table\|json\|mermaid\|latex\|markdown\|csv\|html]` | Materialise a `View`: the elements its `expose:` selects; a view with `columns:` is a table for a document (`syscribe help view`) |
| `syscribe -m model/ doc build <Document> [--check]` | Build a `Document` element from its template; `--check` reports one that is out of date (`syscribe help doc`) |
| `syscribe -m model/ export [--ndjson] [--config <C>]` | The structured model graph as JSON / NDJSON |
| `syscribe -m model/ render <diagram-path>` | Print a hand-authored `Diagram` with element links injected |
| `syscribe -m model/ render <file> [--out <file>]` | Write an external document (`.tex`, `.typ`, `.adoc`, `.html`) with its value references replaced; `--template` renders a template |
| `syscribe -m model/ req-lint [<id>...] [--status <s>] [--enable W114,W116] [--json]` | Requirement wording lint (W110–W119): vague terms, escape clauses, TBD, `must`/`should`, unitless bounds; `glossary list\|show\|uses\|candidates` reads the Terms |
| `syscribe -m model/ glossary [list\|show <term>\|uses <term>\|candidates] [--json]` | The project glossary: every `Term`, one term with its definition, the requirements that use it, or the undefined acronyms and vague words to define next |
| `syscribe -m model/ links <qname\|id>` | All outbound and inbound relationships |
| `syscribe -m model/ refs <qname\|id>` | What elements reference this element (for a `Configuration`: the TestCases that run in it); `refs REQ-X#slug` / `PI-X#Q3` lists who cites that item or question; `refs <Elem>.<attr>` lists the uses, literal copies and stale copies of an attribute value |
| `syscribe -m model/ matrix [--json] [--tag <t>]` | Requirement × Configuration coverage grid (variant-aware; see Part 9b) |
| `syscribe -m model/ feature-check [--json]` | Holistic feature-model validation (requires/excludes, cycles, driven-parameter ranges, constraints, orphan-feature W024); separate from `validate` |
| `syscribe -m model/ features [--json]` | The feature model as a tree (groupKind, constraints, params, per-feature config rollup) |
| `syscribe -m model/ feature <qname>` | One feature's card: constraints, params, configs that select it, elements it gates |
| `syscribe -m model/ matrix --features` | Feature × Configuration grid (which feature ships in which product) |
| `syscribe -m model/ list <type> --feature <F>` | Elements gated by feature `F` (via `appliesWhen:`) |
| `syscribe -m model/ why-active <qname\|id> --config <C>` | Whether an element is active in a product, and why |
| `syscribe -m model/ feature-check --deep` | SAT-backed analysis: void / dead / core / false-optional features, full-semantics config validity, explanations + diagnoses |
| `syscribe -m model/ feature-check --count` / `--enumerate` | Count / list the valid configurations the feature model permits |
| `syscribe -m model/ configure <Configuration>` | Assisted configuration: from a partial selection, report satisfiability + forced/free features |
| `syscribe -m model/ validate --config <C>` | Project onto a configuration and validate that variant (escaping refs: E226/W019) |
| `syscribe -m model/ validate --all-configs` | Validate every stored Configuration (CI gate) |
| `syscribe -m model/ diff --config <A> --config <B>` | Elements active in one variant but not the other |

**Traceability:**

| Command | Purpose |
|---|---|
| `syscribe -m model/ trace <qname\|req-id>` | Full traceability slice for a requirement |
| `syscribe -m model/ trace-export [--config <C>] [--sort directory\|asc\|desc] [--out <f>]` | One JSON document of every requirement's trace (derivedFrom/children, breakdownAdr, satisfiedBy, verifiedBy, refinedBy, coverage) for CI coverage checks; MCP `trace_export` |
| `syscribe -m model/ why <qname>` | What requirements this element satisfies |
| `syscribe -m model/ who-verifies <req-id>` | Which test cases cover a requirement |
| `syscribe -m model/ suspect list` / `suspect accept <src> <tgt>` | Suspect links: trace links whose target changed since review (W090). `accept` writes the reviewed hash into the source's `traceBaselines:` — never hand-edit that map |
| `syscribe -m model/ link-review list` / `link-review record <src> <tgt> --method agent --by <you>` | Who asserted each trace link and whether a person reviewed it (`linkProvenance:`). Record the links you add; never write `reviewedBy` — `link-review accept` is for a person |
| `syscribe -m model/ overlay list` / `overlay show <id>` / `overlay accept <id>` | Overlays of imported read-only requirements (`importedFrom:` packages): state `current`/`stale`/`unbaselined`; `show` diffs the base since `baseHash`; `accept` records the reviewed base hash (clears `W570`) — never hand-edit `baseHash:` |
| `syscribe -m model/ coverage tree <req> [--plan <TP-id>] [--config <C>]` | Roll test coverage up the derivation tree (parent coverage from its children) |
| `syscribe -m model/ baseline create --tag <t> …` / `baseline verify\|diff\|list\|show` | Release baselines: frozen, git-anchored, content-hashed snapshots; `verify` recomputes the seal |
| `syscribe -m model/ results runs\|failures\|diff <runA> <runB>` | Retained test runs and run-to-run diffs (`--fail-on-regression`) |
| `syscribe -m model/ results transfer --config <CONF> [--test <TC>] [--json]` | Evidence transfer across variants (`[results] transfer = "report"\|"credit"`): which records of other Configurations count for `<CONF>` because the TestCase's verification slice is identical, and why the others do not. A transferred verdict reads `transferred from CONF-A`, never as run on the target; `transferable: false` on a TestCase opts it out |
| `syscribe -m model/ budgets [--json]` | Memory used against capacity per hardware part (`ram`/`flash`/`stack` on software parts, `ramCapacity`/`flashCapacity`/`margin` on hardware); a margin `Requirement` names the rows that verify it in `budgetChecks:` |
| `syscribe -m model/ design-report <part> [--json]` | The detailed design of one software part: interface, behaviour, data, resources, code, requirements and tests |
| `syscribe -m model/ meta [--def <Def>] [--group-by <key>] [--json]` | Stereotype report: who applies a `MetadataDef`, grouped by a tagged value (the compliance worklist) |
| `syscribe -m model/ link-types [--json]` | The project's declared link types for `links:` (run **before** authoring any link — see §12.10 in Part 10) |
| `syscribe -m model/ types [--json]` | The project's declared element types (`[types]`): identity, statuses, typed fields, admitted links (run **before** authoring an element of a project type — see §12.10a in Part 10) |
| `syscribe -m model/ binding-times [--json]` | The project's binding-time stages for a parameter's `bindingTime:` (run **before** authoring one — the built-in `compile < load < runtime` may be refined in `.syscribe.toml`; an unknown stage is `E230`) |
| `syscribe -m model/ residual --config <Configuration> [--json]` | What a Configuration leaves open, grouped by the stage each item can next be bound at (and that stage's binder), with the three-valued state of each `parameterConstraints:` entry and the constraints the open choices can break (each with an example combination, or `unknown`); use it to see what a later stage must still decide and what the running system must enforce |
| `syscribe -m model/ params export --config <Configuration> [--stage <stage>] [--out FILE] [--schema FILE] [--allow-open]` / `params check <FILE> --config <Configuration>` | Generate the YAML file of late-bound parameter values (and its JSON Schema) from a Configuration, or validate such a file against the model — `check` also judges the file as a product: a feature rule its toggles break is `E763`, a `parameterConstraints:` entry its values break `E764` (`W755` for `severity: warning`); give a parameter a `fallback:` (safe value) and `consumedBy:` (who reads it) |
| `syscribe -m model/ matrix --stage <stage> [--json]` | The Requirement × Configuration grid as it can be known at a binding stage (`?` = not yet decided). A `TestCase` that exercises a late-bound feature or parameter's declared range or values lists it in `coversVariability:`; a safety requirement influenced by one without such a test is `W753` |
| `syscribe -m model/ follow <qname\|id> <link> [--reverse] [--transitive] [--depth N] [--format text\|json\|dot]` | Walk one link type (custom type, its `inverse`, or a built-in link / reverse index such as `satisfiedBy`) |

**Reports & analysis:**

| Command | Purpose |
|---|---|
| `syscribe -m model/ audit [--json] [--profile <p>]` | Safety-readiness dashboard: status split, SIL/ASIL distribution, coverage %, orphans, PASS/FAIL verdict (exit 2 on fail) |
| `syscribe -m model/ verification-depth [--sil <v>] [--status <s>] [--min-levels N] [--json]` | Per-requirement distinct verification levels + depth flag (none/hil-only/single/ok); `--min-levels` gates |
| `syscribe -m model/ metrics [--json]` | Quantitative HW safety metrics SPFM/LFM/PMHF per SafetyGoal vs ASIL/SIL target (needs `diagnosticCoverage`; cut-set driven; exits 2 when a goal fails) |
| `syscribe -m model/ fault-tree analyze <FT> [--json]` | Fault-tree minimal cut sets, top-event probability over `missionTime`, Fussell-Vesely/Birnbaum importance, beta-factor CCF |
| `syscribe -m model/ cyber-risk [--json]` | ISO/SAE 21434 risk per ThreatScenario (severity×feasibility) + treatment + untreated flag |
| `syscribe -m model/ co-analysis [--json]` | Safety↔security: which cyber threats can violate each SafetyGoal (via `hazardRef`) |
| `syscribe -m model/ safety-case [<SG>] [--json]` | GSN goal→argument→evidence tree (Argument/AssumptionOfUse + implicit goal→req→test) |
| `syscribe -m model/ connectivity <element> [--depth N] [--format text\|dot\|json]` | Element-rooted subgraph of elements + connections (model root = whole model) |
| `syscribe -m model/ n2 [<qname>] [--depth N] [--format text\|html\|json] [--interfaces-only] [--allocations]` | N² interface matrix: parts on the diagonal, connecting interfaces in the cells |
| `syscribe -m model/ impact <qname\|id> [--direction downstream\|upstream\|both] [--depth N] [--format text\|json\|dot] [--kinds <csv>]` | Change impact: every element reachable through the traceability graph, with hop distance + edge kind |
| `syscribe -m model/ behavioral-coverage [<qname>] [--depth N] [--format text\|json] [--uncovered-only] [--include-planned]` | How completely active TestCases exercise ActionDef/StateDef behaviors (source/requirement/testFn/allocation paths) |
| `syscribe -m model/ sbom [--format cyclonedx\|spdx] [--config <C>] [--output <f>] [--include-tests] [--scope <qname>]` | Software Bill of Materials from implementedBy: links (CycloneDX 1.6 / SPDX 2.3; registry URIs → PURLs) |
| `syscribe -m model/ export-reqif [--output <f>] [--scope <qname>] [--config <C>] [--include-tests] [--zip]` | Export Requirements as a ReqIF 1.2 document (DOORS/Jama/Polarion interchange) |
| `syscribe -m model/ export-sysml [<package>] [--out <file\|dir>]` | One-way export of native elements as SysML v2 textual notation (unsupported types become `// skipped:` comments) |
| `syscribe -m model/ zones [--coverage] [--json]` / `conduits [--json]` | IEC 62443 security zones (SL gap) and conduits (SL adequacy), with a Zone × SecurityControl coverage table |
| `syscribe -m model/ fmea report [--fmea-sheet <id>] [--format md\|html\|json]` | FMEA report from `FMEASheet` rows |
| `syscribe -m model/ hara matrix [--format md\|html\|json]` / `hara trace [<subject>]` | HARA ASIL matrix and the hazard → goal → requirement trace graph |
| `syscribe -m model/ lint-docs <path>… [--deny <CODES>]` | Scan external Markdown/SVG for references to model elements that no longer resolve |
| `syscribe -m model/ plugins run <alias> --dry-run` / `annotations scan <qname-or-label> --dry-run` | Preview foreign-format (stdio plugin) or annotated-source ingestion for one package, no merge |
| `syscribe -m model/ generate <alias> [--config C] [--dry-run] [--check]` | Run a generator plugin (`kind = "generator"`): write files (stubs, glue) from the model with a hash manifest; `--check` exits 2 when a generated file is stale or was edited by hand. Never edit a generated file: change the model and regenerate |
| `syscribe -m model/ compliance --standard <name> [--fail-on-missing]` | Which expected work products of a standard (ASPICE, ISO 26262, ISO/SAE 21434) the model has |
| `syscribe -m model/ mechanisms [--uncovered]` | What each `SafetyMechanism` covers; lists uncovered failure modes |
| `syscribe -m model/ export-html [--out <dir>]` | Standalone offline HTML site for the whole model |
| `syscribe -m model/ import-reqif <file.reqif> [--into <pkg>] [--id-prefix P] [--update] [--prune] [--dry-run]` | Create Requirements from a ReqIF document (the inverse of `export-reqif`); into an `importedFrom:` (or new) package it writes read-only base files and seeds overlays — never edit a base file, `set` writes the overlay (`syscribe spec import`) |
| `syscribe -m model/ import-reqif --adopt <pkg> [--label L] [--dry-run]` | Convert an earlier import to read-only base files + overlays (one-time; refused if already imported) |
| `syscribe -m model/ repos [list\|status\|sync] [--json] [--all]` | Multi-repository composition (§14): list/sync peer repos from `[repos]` in `.syscribe.toml` |
| `syscribe -m model/ reviews [<qname>] [--open-only] [--json]` / `review <RR-id>` / `reviews --coverage` | List/detail `ReviewRecord`s and their requirement coverage |
| `syscribe -m model/ trade-study [<TRD-id>] [--json]` | List/score `TradeStudy` elements (normalised, weighted, ranked) |
| `syscribe -m model/ extref <ref> [--json]` | Find elements by external reference (`extRef`) |
| `syscribe -m model/ ingest-results [--format cargo-json\|junit\|session-log\|records\|robot] [--replace] <file>` | Record test-run verdicts (`.syscribe/results.json`); `matrix`/`trace` then show executed evidence and `validate` warns W010 for a failed/missing `active` TestCase function |
| `syscribe -m model/ list <type> [--status <s>] [--sil <v>] [--has-wcet] [--json]` | (filters) status/integrity/WCET filters + JSON |
| `syscribe -m model/ matrix [--gaps-only] [--status <s>] [--linked-only]` | (flags) drop covered rows; status filter; coverage-% footer; executed-evidence glyphs when results ingested |

**Executable behaviour & evidence** (state machines, action flows, plants, fault injection — `syscribe help <command>` for each; see also Part 9e):

| Command | Purpose |
|---|---|
| `syscribe eval '<expr>' [--set n=v]… [--unit <u>]` | Evaluate an expression of the execution engine's typed, unit-aware language |
| `syscribe -m model/ constraints check\|calc\|sweep …` | Evaluate `ConstraintDef`/`CalculationDef` against attribute values or a `Configuration` (`--all-configs` checks every Configuration) |
| `syscribe -m model/ compile <StateDef> [--config <C>]` | Lower a state machine to its IR; surfaces typing errors (`E935`) before running |
| `syscribe -m model/ simulate <TestCase\|StateDef> [--scenario <t>] [--trace] [--record] [--coverage]` | Run a machine's Gherkin scenarios (or `--do "<script>"`) and print the trace; `--record` stores the verdict as evidence |
| `syscribe -m model/ inject <composite\|TestCase> [--ft <FT>] [--max-order N] [--record]` | Run a composite's safety invariants under injected single faults and fault-tree cut sets; `--record` keeps the campaign as evidence |
| `syscribe -m model/ mutate <StateDef\|TestCase\|composite> [--min-score N]` | Judge scenario quality by seeding faults; surviving mutants are scenario gaps |
| `syscribe -m model/ requirement-coverage [<REQ>…] [--config <C>]` | Per requirement: which executable scenarios verify it, what they exercised, and which have **no** executable evidence |
| `syscribe -m model/ exec-coverage [<element>…] [--config <C>]` | Per architecture element: modelled (`models:`) and exercised by executable scenarios |
| `syscribe -m model/ export-scxml <StateDef> [--output <f>]` | Write a state machine as W3C SCXML |
| `syscribe -m model/ scaffold-gherkin <TC-id> [--fix]` | Generate/align Gherkin scenarios for a TestCase |

**Authoring helpers:**

| Command | Purpose |
|---|---|
| `syscribe init [<dir>] [--name <Name>] [--agent-policy] [--agent-guide AGENTS.md] [--harness claude-code\|agents-md\|cursor]` | Start a new model when there is none: writes `model/_index.md` (root package) and `model/.syscribe.toml` (root marker), validates clean, prints the next steps; never overwrites (exit 1 on an existing model) |
| `syscribe -m model/ validate` | Validation findings only — errors and warnings |
| `syscribe -m model/ validate --json` | Same, machine-readable JSON |
| `syscribe -m model/ validate --file <path>` | Findings for a single file only |
| `syscribe -m model/ template <type> [--prefix P]` | Print a ready-to-fill frontmatter skeleton (`Requirement` defaults to the first `[ids.prefixes]` prefix; `--prefix` picks another) |
| `syscribe -m model/ next-id <prefix>` | Print the next available stable ID (e.g. `REQ-AID-FC-002`) |
| `syscribe -m model/ next-id <prefix> --reserve --by <you>` | Reserve the next id so concurrent agents never get it (`--count N`, `--release <id>`, `--list-reserved`) |
| `syscribe -m model/ check-ref <qname\|id>` | Verify a cross-reference resolves before writing it; also an item/question citation (`REQ-X#slug`, `PI-X#Q3`) |
| `syscribe -m model/ path-for <qname\|id>` | Print the file path for an element |
| `syscribe -m model/ set <qname\|id> status=<v>` / `evidence.add ref=<id>` / `achieves.add <req-id>` | Validated single-field edit (value checked **before** writing); `--dry-run` previews |
| `syscribe -m model/ applies-when <element> [--set "<expr>" \| --clear]` | Show (with inheritance) or edit an element's `appliesWhen:` gate |
| `syscribe -m model/ move <src> <dest> [--dry-run]` | Move/rename an element or package, rewriting every reference to it |
| `syscribe help <Type>` / `help --search <keyword>` / `help tasks` / `explain <code>` | Discover what a type is and which commands act on it, find a command by what it does, map a job to commands, or get a finding's meaning and fix (no model needed) |
| `syscribe -m model/ agent-guide [--write <file> \| --check <file>]` | Generate (or verify in CI) the project-specific agent instruction block — id prefixes, status vocabularies, gates, safe-mutation rules — into the marked region of a repo instruction file. `--harness claude-code\|agents-md\|cursor [--write \| --check]` generates each harness's files: CLAUDE.md plus a merged `.claude/settings.json` (guard hook, drift check), AGENTS.md, `.cursor/rules/syscribe.mdc` |
| `syscribe -m model/ policy` | The project's agent policy (`[agents]` in .syscribe.toml): protected paths, statuses only a person sets, questions only a person answers (`human_only_answers`), what must hold before a PlanningItem is done, whether every change must name its actor, and how recorded results stay protected while CI can still ingest (`sidecar_writers`, `sidecar_audit`; see `syscribe help policy`). It binds a change that names an actor (`--by`); a person passes `--as-human`. A refusal names the rule and exits 1 |
| `syscribe -m model/ log [<element>] [--by <actor>] [--unattributed]` | Who changed the model and why, from git; with an element, what each commit changed in it. Writing commands take `--by <you> --reason "…" --commit` (commit only that change, you as author) and `--expect-hash <contentHash>` (refuse a stale edit); `--dry-run` previews any of them |
| `syscribe -m model/ check-staged [--install-hook]` / `impact --files <path>... \| --since <rev>` | Validate only what is staged (a pre-commit gate), or see what changed files affect — the elements bound to them and what those reach, marked changed or not |
| `syscribe -m model/ trace-code [--all] [--json] [--write-baseline]` | Code that no `implementedBy:`/`sourceFile:` names (needs a `[traceCode]` table): untraced units against a shrink-only baseline; exits 2 on a new untraced unit or a stale baseline entry |
| `syscribe -m model/ owners <path \| dir \| path#symbol> [--json]` | Before changing code: the design elements whose `implementedBy:` names it (or a directory above it), the requirements they satisfy and the tests that verify them — the tests to run afterwards |
| `syscribe -m model/ guard <path>... [--json]` / `guard --hook claude-code` | Whether `[agents] protected_paths` lets an agent write a file (exit 1 = protected, with the reason); as a Claude Code `PreToolUse` hook it blocks a Write/Edit of a protected path. A shell edit is caught at commit: `check-staged --install-hook` adds a commit-msg hook that refuses an agent's commit of a protected path |
| `syscribe -m model/ changes <revA> [<revB>]` / `validate --new-since <rev>` | Element-level diff between git revisions (status moves, links, evidence, broken refs); gate `validate` only on findings not present at `<rev>` |
| `syscribe capabilities --json` / `syscribe schema [<name>]` | What this binary supports and the JSON Schema of each stable `--json` form (no model needed) |
| `syscribe -m model/ bind <CONF> <feature.param> <value>` / `timeline <CONF>` | Write one checked binding/selection into a staged Configuration (previewed, refused if it adds an error — except a configuration-validity error `E216`–`E220`/`E244`, which is written and reported, so finish the selection and run `validate`); see what each stage decided |
| `syscribe -m model/ change-impact <element> --set <field>=<yaml>` | Which Configurations a proposed feature/constraint/parameter edit would break or re-project, evaluated on a copy |
| `syscribe -m model/ children [<node>] [--view configurations]` | One page of a tree node's direct children with counters (explorer data) |
| `syscribe -m model/ explain-feature <feature> [--from CONF] [--select FEAT-X=true]` | Why a feature is forced on/off or free for a selection, and which choice to drop to select it |
| `syscribe -m model/ propagate [--from CONF] [--select FEAT-X=true]` | What a partial feature selection forces on, off or leaves free, with clashes explained — no file written |
| `syscribe -m model/ context <ref> [--depth N] [--max-bytes N]` | One bounded briefing on an element: neighbours, verifying tests with verdict and rig, a PlanningItem's work state plus its requirements' full text, ancestry and `breakdownAdr`, why they exist (safety/cybersecurity goals with their safe state, the hazardous events or threats behind them, the decision text), the satisfying design with its `implementedBy:` paths, and hazards (claim lease, protected paths, suspect links), findings — use it before starting work instead of several show/trace calls |
| `syscribe -m model/ questions [--open]` / `steps <PI>` / `set <PI> question.add\|answer\|defer` | A PlanningItem's decisions awaiting an answer (record one instead of guessing when blocked) and its child-item breakdown with a roll-up. A question with `answerBy: human` (or every question under `[agents] human_only_answers`, unless it says `answerBy: any`) is a person's to answer: never `question.answer` it yourself — `questions --json` shows `answerBy` |
| `syscribe -m model/ next [--limit N] [--as-of D]` | The `PlanningItem` to take next (unclaimed, unblocked, leaf), its hazards, and why every other item is not offered; a recurring item is offered only when due, soon or overdue (`notDue` otherwise); exit 2 when nothing is |
| `syscribe -m model/ due [--as-of D] [--within P] [--type T] [--overdue] [--json\|--format ics]` | The agenda of recurring checks (`recurs:`) and expiry dates: last done, next due, state (`overdue`, `due`, `soon`, `ok`, `never`, `failing`, `expired`, `expiring`, `ended`). Use it — never compute due dates yourself. `validate --as-of D` adds `W780`–`W783`/`I780`/`I781`; plain `validate` reads no clock |
| `syscribe -m model/ done <PI-id>` | Whether the item may be called done and exactly what is missing (steps, questions, blockers, evidence, acceptance criteria, validate, gates, trace-code); never writes; exit 2 when something is missing |
| `syscribe -m model/ set <PI> acceptance.add text=…` / `set <PI> evidence.add ref=… criterion=A1` | A PlanningItem's acceptance criteria (`acceptance: [{id: A1, text}]`, what the item must deliver — a product obligation belongs in a Requirement) and the evidence that proves each (`criterion:` on an evidence entry). A done item must meet every criterion (`E737`); a waived entry meets one, shown as waived. Under `[agents]` an agent may add a criterion but not remove or reword one |
| `syscribe -m model/ claim <PI-id> --by <agent-id>` / `release <PI-id>` | Advisory ownership of a `PlanningItem` when several agents share a model (see Part 6e); a claim expires `[agents] claim_ttl` (default 24h) after `claimedAt`, after which `next` offers the item and another agent's `claim` takes it over — re-claim to keep a long task |
| `syscribe -m model/ scripts list\|run\|validate` | User-authored Rhai extension scripts from the `[scripts]` directory (tooling, not model content) |
| `syscribe -m model/ mcp [--read-only] [--tools core\|standard\|all\|<groups,tools>]` / `lsp` | Run the MCP server / language server for this model; `--tools standard` for clients that load every tool definition (Cursor); `tool_help` lists the rest |

**Before writing a new element:**
1. `template <type>` — get the frontmatter skeleton
2. `next-id <prefix>` — get the next non-colliding ID (for Requirement / TestCase / ADR); when other agents work on the model at the same time, `next-id <prefix> --reserve --by <you>` so no one else is handed the same id
3. `check-ref <qname>` — verify every cross-reference resolves before committing it to a file

---

## Validation Workflow

**Validate as you work.** Do not output all files at once and validate at the end. Write a batch, validate, fix errors, then continue.

### The validator command

```bash
syscribe -m model/ validate
```

- **Errors** (`E___`) block a correct model. Fix every error before continuing.
- **Warnings** (`W___`) are advisory. Aim to fix them, but they do not block progress.

The target is **0 errors**. `ScalarValues::*` (and the other standard-library packages) resolve built-in — they raise no warning.

For single-file feedback during iterative authoring:

```bash
syscribe -m model/ validate --file model/Requirements/MyNewReq.md
```

For structured output (useful when parsing findings programmatically):

```bash
syscribe -m model/ validate --json
```

### Validation batches

Work in this order, validating after each batch:

**Batch 1 — Skeleton**
If there is no model yet, run `syscribe init` in the project root first: it creates the root package `model/_index.md` and `model/.syscribe.toml`; never hand-write those two files. Then write the other `_index.md` package files. Validate. There should be 0 errors.

**Batch 2 — Architecture elements**
Write PartDef / ItemDef / PortDef / InterfaceDef / ActionDef elements, then Part / Port / Connection instances. Validate and fix before continuing.

**Batch 3 — ADRs**
Write all `ADR` elements first — they must exist before any Requirement cites them in `breakdownAdr:`. Validate: 0 errors expected.

**Batch 4 — Requirements**
Write parent `Requirement` elements (no `derivedFrom`) first, then child Requirements. Validate and fix any E310 (missing `breakdownAdr:`), E311 (unresolved `breakdownAdr:`), E103 (unresolved `derivedFrom:`).

**Batch 5 — TestCases**
Write one `TestCase` per leaf Requirement. Validate and fix any E011 (missing gherkin), E013 (missing `verifies:`), E102 (unresolved `verifies:`).

**Batch 6 — Satisfaction links**
Add `satisfies:` to architecture elements. Validate and fix any E312 (parent in satisfies), E313 (domain mismatch).

**Batch 7 — Allocations** (if needed)
Write `Allocation` elements. Validate: fix E502/E503 (unresolved `allocatedFrom`/`allocatedTo`).

**Batch 8 — Diagrams**
Write `Diagram` elements after all model elements are in place.

- **Derived BDD / IBD** — **preferred for those two kinds.** Declare only `diagramKind: BDD` (subject: a Package, PartDef or ItemDef) or `diagramKind: IBD` (subject: a PartDef or Part) and `subject:`; no `shapes:`/`edges:` — the content is derived from the model and follows it. Optional `include:`/`exclude:` narrow the members shown. On an IBD, `depth: 2` draws each part's own parts inside it (deployed software inside the hardware it is allocated to) and `groupBy: domain` frames the parts by `domain:`. For a view of one concern, give `include:` as a mapping (`{kinds: [power]}`, `domains`, `tags`, `features`): the rest is faded; `style: <name>` picks a `[diagram.style.<name>]` of `.syscribe.toml` (`context = "hide"` leaves the rest out), and `layout: {flow: left-to-right, layers: [power, sensing]}` orders the bands. Validate: fix W401, W417 (filter entry names no member), W418 (subject type wrong for the kind), W420 (`groupBy:` other than `domain` or `stereotype`, or not on a derived IBD), W421 (malformed view, style or layout hint).
- **Mermaid** — write the `.md` directly with a fenced ` ```mermaid ` block. Validate: fix E400, W408, W409.
- **svgMode: companion** (companion SVG) — the `.svg` is saved from the browser (Save companion SVG) or produced by `syscribe -m model/ plantuml render`; there is no CLI command that composes it. Commit both `.md` and the `.svg`.
- **pumlMode: companion** (PlantUML) — preferred for BDD, IBD, StateMachine, Sequence, and Requirement diagrams. Set `pumlMode: companion` and `pumlFile: ./<Name>.puml`. Then run:
  ```bash
  syscribe -m model/ plantuml          # generates .puml files and injects ![name](./stem.svg) if absent
  syscribe -m model/ plantuml render   # renders .puml → .svg (needs PLANTUML_JAR or plantuml on PATH)
  ```
  Commit the `.md` (with the auto-injected image link), the `.puml`, and the generated `.svg`. Validate: fix E403, E404, W413, W414.

**Batch 9 — Resolve leaf PartDefs (closure pass)**
After all architecture and requirement elements exist, verify that every leaf `PartDef`/`Part` is properly closed. See Part 7b for the full procedure. Validate: resolve all W300 (unassigned leaf requirements).

After all batches pass with 0 errors, review warnings and fix any that indicate genuine gaps (W300 — leaf requirement has no satisfying element; W002 — approved requirement has no active TestCase).

### Fixing errors

When the validator reports errors, fix them before writing new files. Paste the error table as a checklist:

```
Errors to fix:
[ ] E310  model/Requirements/FaultDetectionReq.md  — add breakdownAdr:
[ ] E102  model/Verification/FCTest.md             — verifies: REQ-AID-FC-999 does not resolve
```

Check off each one, then re-run `validate` to confirm 0 errors before proceeding.

---

## Output Format

When you write a file, show its full content in a fenced block labelled with the file path and action keyword:

<!-- syscribe-example: skip reason="illustrates the new:/update: output-block convention, not a model file" -->
````
```new: model/Requirements/MyNewReq.md
---
type: Requirement
...
---

Body text.
```

```update: model/AID/Avionics/FlightController.md
---
type: PartDef
...
satisfies:
  - REQ-AID-FC-001
  - REQ-AID-FC-002    ← added
---

Updated body.
```

```deprecate: model/Decisions/OldADR.md
Change status: accepted → superseded
No other changes. (The link is stored on the NEW ADR as `supersedes: Decisions::OldADR`; `supersededBy` is computed.)
```
````

**Action semantics:**

| Action | Meaning |
|---|---|
| `new:` | Create this file; it does not exist yet |
| `update:` | Replace the entire file; show the complete new content |
| `deprecate:` | Describe field changes only — do not rewrite the whole file |

After each batch of files, show the validator command and its output before continuing:

```
Running: syscribe -m model/ validate

[paste output here]

✓ 0 errors — continuing to next batch.
```

---

## Part 1 — Directory and Namespace Conventions

The model root is `model/` (`syscribe init` creates it with its root `_index.md` and `.syscribe.toml`). Every directory corresponds to a package. The file path encodes the qualified name.

```
model/
  _index.md                    ← root package, type: Package
  <System>/
    _index.md                  ← type: Package
    <PartDef>.md
    Avionics/
      _index.md
      FlightController.md
  Requirements/
    _index.md
    <ParentReq>.md
    <ChildReq>.md
  Decisions/
    _index.md
    <ADR>.md
  Verification/
    _index.md
    <TestCase>.md
  Interfaces/
    _index.md
    <PortDef>.md
  Allocations/
    _index.md
    <Allocation>.md
```

**Qualified name rule:** a file at `model/Foo/Bar/Baz.md` has qualified name `Foo::Bar::Baz`. Use `::` as the separator in all cross-references.

**Package index:** every directory must contain `_index.md`:

```yaml
---
type: Package
name: <DirectoryName>
---

One-line description of this package.
```

Describe the package's **purpose and scope** in `_index.md` — never list its members (ids or file names). Membership is generated from the directory (`syscribe -m model/ show <package>` prints it), so a hand-written list only drifts; `lint-docs` flags one with `W103`.

---

## Part 2 — Element Types Quick Reference

| File `type:` | SysML concept | Typical location |
|---|---|---|
| `Package` | `package` | `_index.md` in any directory |
| `PartDef` | `part def` | `<System>/` or sub-package |
| `Part` | `part` (usage) | inside a `PartDef`'s directory |
| `ItemDef` | `item def` | `Items/` |
| `Item` | `item` | inside owning element |
| `PortDef` | `port def` | `Interfaces/` |
| `Port` | `port` | inside a `PartDef` |
| `InterfaceDef` | `interface def` | `Interfaces/` |
| `ConnectionDef` | `connection def` | `Interfaces/` |
| `Connection` | `connection` | inside a `PartDef` |
| `ActionDef` | `action def` | `Behavior/` |
| `Action` | `action` | inside an `ActionDef` |
| `Requirement` | native requirement | `Requirements/` |
| `RequirementDef` | `requirement def` | `Requirements/` |
| `TestCase` | native test case | `Verification/` |
| `TestPlan` | native test plan (groups TestCases) | `TestPlans/` |
| `ADR` | architecture decision | `Decisions/` |
| `PlanningItem` | work item (epic/story/task) toward a Requirement (PI-*; see Part 6e) | `Planning/` |
| `FeatureDef` / `FeatureModel` / `Configuration` | product-line variability (FEAT-* / sheet / CONF-*; see Part 9b) | `Features/`, `Configurations/` |
| `Baseline` | frozen, git-anchored release snapshot (BL-*; created by `baseline create`, not hand-authored) | `Baselines/` |
| `ReviewRecord` | formal review event + traceability (RR-*) | `Reviews/` |
| `TradeStudy` | weighted-criteria evaluation of alternatives (TRD-*) | `TradeStudies/` |
| `Zone` | IEC 62443 security zone (ZN-*; `targetSL`, `members`) | `Security/Zones/` |
| `Conduit` | IEC 62443 conduit between zones (CD-*; `fromZone`/`toZone`) | `Security/Zones/` |
| `Allocation` | `allocation` | `Allocations/` |
| `Diagram` | diagram | `Diagrams/` |
| `HazardousEvent` | native hazard (HARA) | `Safety/HARA/` |
| `SafetyGoal` | native safety goal | `Safety/HARA/` |
| `DamageScenario` | native damage scenario (TARA) | `Safety/TARA/` or inside `TARASheet` |
| `ThreatScenario` | native threat scenario | `Safety/TARA/` or inside `TARASheet` |
| `CybersecurityGoal` | native cybersecurity goal | `Safety/TARA/` or inside `TARASheet` |
| `SecurityControl` | native security control | `Safety/TARA/` or inside `TARASheet` |
| `VulnerabilityReport` | tracked vulnerability | `Safety/TARA/` |
| `TARASheet` | TARA container (exploded at parse time) | `Safety/TARA/` |
| `FaultTree` | FTA root element | `Safety/FTA/` |
| `FaultTreeGate` | FTA logic gate | `Safety/FTA/<FT-id>/` |
| `FaultTreeEvent` | FTA leaf event | `Safety/FTA/<FT-id>/` |
| `FMEASheet` | FMEA container | `Safety/FMEA/` |
| `AttackTree` | attack-path tree root (ISO/SAE 21434) | `Safety/AttackTrees/` |
| `AttackTreeGate` | attack-tree gate (AND=path, OR=alternatives) | `Safety/AttackTrees/<AT-id>/` |
| `AttackStep` | attack-tree leaf step (carries `attackFeasibility`) | `Safety/AttackTrees/<AT-id>/` |
| `ConfirmationMeasure` | confirmation review / FS audit / FS or cyber assessment (I1–I3) | `Safety/Confirmation/` |
| `Argument` | GSN safety-case node (claim/strategy/solution) | `Safety/Case/` |
| `AssumptionOfUse` | safety-related application condition (SRAC) | `Safety/Case/` |

The safety/security **analysis fields and checks** (HARA S/E/C, TARA `attackFeasibility`/`damageSeverity`, `hazardRef` safety↔security link, `riskTreatment`, `diagnosticCoverage` + SPFM/LFM/PMHF, `ffiRationale`, `responsibility`, attack-tree roll-up, GSN `Argument`) are documented in full under **`syscribe spec safety`**, with every field in **`syscribe spec fields`** and every rule code in **`syscribe spec validation`**.

**Packages authored in another notation (opt-in, read-only ingestion).** A package `_index.md` may hand its whole subtree to another source instead of Markdown files: `sysmlSubmodel: true` (native SysML v2 `.sysml`/`.kerml` text), `foreignFormat: <alias>` (an external plugin process configured under `[plugins.<alias>]` in `.syscribe.toml`), or `annotationFormat: <label>` with `marker:`/`include:`/`exclude:` (YAML frontmatter embedded in source-code comments). At most one per package. Never write `.md` element files inside such a subtree — edit the source it ingests; the resulting elements are referenced by qname/id like any other. A named SysML `allocation n allocate a to b;` usage becomes an `Allocation` edge `a → b` (§12.9), exactly like a Markdown `Allocation` element.

**Imported requirements are read-only; local fields live in an overlay.** A package whose `_index.md` declares `importedFrom: <label>` (written by `import-reqif --into <pkg>`, or by any importer following the contract in `syscribe spec import`) holds **base files** owned by the source tool (DOORS, Polarion, a supplier's ReqIF): they carry only `type`, `id`, `name`, `extRef`, the body and the optional `sourceStatus`/`origin`. **Never edit a file under an `importedFrom:` package** — not its text, not its frontmatter, and never create a file inside it. Everything the model adds (`status`, `reqClass`, `reqDomain`, `appliesWhen`, `derivedFrom`, `breakdownAdr`, `links`, tags, amendments) goes in the requirement's **overlay**, a separate `type: Overlay` file (default `Overlays/<package path>/<id>.md`): use **`set`**, **`applies-when`**, `suspect accept` or MCP `update_element`, which write the overlay (creating it with its `baseHash:`) — never hand-write `baseHash:`. A source-owned field is changed in the source tool and re-imported (`set <id> name=…` is refused). With no overlay the requirement is `draft`. When a re-import changes the text, the overlay is **stale** (`W570`): re-review its local fields against `syscribe -m model/ overlay show <id>` (diff of the source text), then `syscribe -m model/ overlay accept <id>`. Imported requirements are referenced by id like any other (`verifies:`, `satisfies:`, `derivedFrom:`). Codes: `E570`–`E574`, `W570`–`W572`; `syscribe help Overlay`, `syscribe template Overlay`.

For a ready-to-fill frontmatter skeleton for any type, run:

```bash
syscribe -m model/ template <type>
```

---

## Part 3 — Common Frontmatter Fields

Key fields that apply to most element types:

| Field | Notes |
|---|---|
| `type` | Required — one of the types in Part 2 |
| `name` | The single human-readable label on **every** element type (`Requirement`, `TestCase`, `ADR`, `PartDef`, `Package`, `FeatureDef`, the safety/security types — all of them). For **name-identified** types (SysML structural types, `Package`, `Diagram`, `FeatureDef`) `name` is also the identity segment: it defaults to the filename stem and **must be a SysMLv2 basic name** `[A-Za-z_][A-Za-z0-9_]*` — letters/digits/`_`, no hyphens or spaces (use `_` or CamelCase: `Anti_Lock`, not `Anti-Lock`); a hyphen breaks `appliesWhen`/`parameterConstraints` references and non-basic names warn `W042`. For **id-identified** types (`Requirement`, `TestCase`, `TestPlan`, `Configuration`, `ADR`, `Baseline`, `ReviewRecord`, `TradeStudy`, `Zone`, `Conduit`, and the safety/security types) identity is the stable `id`, so `name` is **free prose** — spaces and punctuation allowed, `W042` does not apply — and is **required** on these types. |
| `title` | **REMOVED — use `name`.** `title` is no longer a label field on any element; a stray `title:` is error `E025` ("rename it to `name`"). |
| `supertype` | Specialisation link (`>` in SysML) |
| `typedBy` | Type of a usage element (port, part, action, etc.) |
| `isAbstract` | `true` for abstract definitions. On a **`FeatureDef`** it marks an *abstract feature*: a grouping feature that is not a choice. Never list one in a `Configuration`'s `features:` (`E238`, selected or not): its value is derived from the concrete features, and `appliesWhen:` may name it |
| `multiplicity` | Cardinality; default `"1"` |
| `domain` | `system` \| `hardware` \| `software` — required on Part/PartDef |
| `features` | Inline attributes or ports; see `features:` entries below |
| `connections` | Port bindings (on Part files) |
| `satisfies` | List of `REQ-*` IDs this element satisfies |
| `implementedBy` | Path(s) to the source artifact realising this Part/PartDef/Interface/InterfaceDef (string or list); missing local paths warn W023. `path#symbol` names one function in the file (`repo:src/frame.rs#parse_frame`): W089 if the `[matchers]` patterns find no such definition; `suspect accept <elem> <path#symbol>` baselines it so a later change raises W090 |
| `models` | On an executable Part/PartDef (no `domain:`): the architecture element(s) it is a behavioural model of; with `portMap:` (exec port → arch port, a list, or `null`), `abstracts:` (arch ports or requirement ids it leaves out) and `fidelity:` (prose). Checked by E990–E991, W990–W992 (§12.11) |
| `role` | On a part usage in a composite's `features:` (GH #332): `environment` marks a part of the test set-up (a grid source, a stimulus), not the product: no architecture counterpart, never evidence for a requirement. Where the executable part and the architecture element coincide, put `exhibitsStates:` on the architecture `PartDef` and use it directly instead of a separate part with `models:`. `external` (GH #337) marks an actor outside the product (the PV array, the grid, an operator) in a context `PartDef` that holds the system beside its actors; diagrams draw it «actor», and in such a context every port of a product part must be connected (`W996`) |
| port `typedBy` / `isConjugated` | On a `type: Port` feature or `Port` element: the `PortDef` whose `ItemDef` items are the events it carries (item `direction:` seen unconjugated). A machine's send/accept and payload fields are checked against them (E932/E935, §8.8.5) |
| `flowKind` / `side` | On a `PortDef`, a `Port`, a port feature or a `connections:`/`flowConnections:` entry, `flowKind:` (`power`, `signal`, `command`, `data`, `protection`, `mechanical`) says what it carries so diagrams style the line (§8.16.9); `side:` (`north`/`east`/`south`/`west`) on a port feature places that port. Anywhere else, or any other value, is `W419` |
| `links` | Project-defined relationships: map of declared link-type name → ref or list of refs (see §12.10 in Part 10). Never invent a type — discover them with `link-types` |
| `custom_fields` | Optional freeform user metadata (see below) |

### `features:` entries — one way to say each thing

- `type:` in an entry is the **usage kind** only (`Part`, `Port`, `Attribute`, `Item`, `Action`, …). The definition or scalar type is **always** `typedBy:`. `type: ScalarValues::Real` or `type: ISQ::MassValue` in an entry is `W066`: write `typedBy:` instead. With `typedBy:` naming a scalar or quantity type, `type: Attribute` is the default and may be left out.
- A valued entry with no `typedBy:` is typed by its value (a number with a `unit:` is `ScalarValues::Real`).
- To set an **inherited** feature, repeat its name and give the value: the entry redefines the feature it inherits through `supertype:`/`typedBy:`/`subsets:` (SysML `:>>`) and keeps its type. Write `redefines:` only when the name changes. A restated type must be the inherited type or a specialization of it (`W069`). The value is checked against the inherited type: its range (`E682`), enumeration literals (`E684`, write a literal bare or `Enum::lit` of that enumeration), a reference (`E685`/`W684`: a qualified name or id of an element of the feature's type) and the multiplicity (`E686`: a list only where the multiplicity allows several values). To constrain one value without a type file, put `range:`/`pattern:` on the entry. For a limit with one side, write `*` for the open end with a round bracket (`[0, *)`, `(*, 85]`, `0..*`), never `inf` or an invented bound (GH #628).
- **Exactly one of these:** write `isVariation: true` on an entry and list the alternatives as its nested `features:` (or use a variation directory, spec §9.1). A usage chooses one by redefining the entry with `value: <variant>`, `typedBy:` a variant's type, or `subsets:` a variant; any other choice is `E688`. Every usage a variation owns must be `isVariant: true` (`E687`).
- `metadata:` on an entry is checked like an element's (`E317`, `W045`). To require every mandatory inherited attribute to be given a value, mark the usage, or its package `_index.md`, `isComplete: true` (`W685` lists what is missing: attributes with no value, references with no target, parts/items/ports with too few usages). A child usage counts for an inherited part feature `F` only when it says `subsets: [F]`, `redefines: F` or is named `F`; a usage with only `typedBy:` counts for nothing. One with no `multiplicity:` counts the lower bound of `F` (`w :> wheels [4]` counts 4), so give each of several `multiplicity: "1"`; more usages than `F` allows is `W686`, complete or not.

```yaml
# Cell.md
features:
  - {name: capacity, typedBy: ScalarValues::Real, unit: Ah}
  - {name: mass, typedBy: ISQ::MassValue, unit: kg}
  - {name: power, type: Port, typedBy: PowerPort}
# LfpCell.md (supertype: Cell) — redefines Cell::capacity, type inherited
features:
  - {name: capacity, value: 100, unit: Ah}
```

### `custom_fields:` — user-defined metadata

Attach arbitrary metadata to any element under a `custom_fields:` map. Use this instead
of inventing top-level keys (an unknown top-level key warns `W047` and is otherwise ignored).

```yaml
custom_fields:
  supplier: Bosch
  costCenter: PWT-4471
  partNumbers: [A-1001, A-1002]   # lists of scalars allowed
```

- Keys are freeform; values must be a scalar or a list of scalars (a nested map warns `W041`).
- Serialised in sorted order; read-only in the UI and `show`.
- Query with `--where`: `syscribe -m model/ ls --where custom.supplier=Bosch` (also
  `=~` regex/substring, `~=` list-membership, and bare `custom.key` presence).

### `domain:` field rules

- Set `domain:` on every `PartDef` and `Part` that represents a physical or software element.
- Values: `system` (top-level or cross-cutting), `hardware` (physical), `software` (firmware/SW).
- `supertype:` and `typedBy:` must not cross the `hardware`/`software` boundary (error E315). Use `Allocation` for cross-domain integration.

---

## Part 4 — Native Requirement (`type: Requirement`)

### Required fields

| Field | Rule |
|---|---|
| `id` | Must match `^REQ(-[A-Z0-9]{2,12})*-[0-9]{3,8}$` — e.g. `REQ-SYS-001`, `REQ-AID-FC-001` |
| `name` | Short human-readable label — free prose (spaces/punctuation allowed) |
| `status` | One of: `draft` · `review` · `approved` · `implemented` · `verified` |

### Optional fields

| Field | Notes |
|---|---|
| `reqDomain` | `system` · `hardware` · `software` — required on leaf requirements |
| `silLevel` | Integer 1–4 (IEC 61508). **Do not set both `silLevel` and `asilLevel`** — they are incompatible standards (W006). |
| `asilLevel` | `A` · `B` · `C` · `D` (ISO 26262). Mutually exclusive with `silLevel`. |
| `plLevel` | `a` · `b` · `c` · `d` · `e` (ISO 13849-1 Performance Level). Use one standard per element (only the `silLevel`+`asilLevel` pair is flagged, W006). |
| `derivedFromSafetyGoal` | ID of the `SafetyGoal` that motivated this requirement. The SafetyGoal's integrity level must also be set on this element (E841). |
| `derivedFromCybersecurityGoal` | ID of the `CybersecurityGoal` that motivated this requirement. Requires `verificationMethod:` (W807). |
| `verificationMethod` | `test` · `inspection` · `analysis` · `demonstration` — required for ASIL B/C/D (W701). |
| `budgetChecks` | Budgets that check a margin requirement: `[{element: <hardware part>, resource: ram\|flash\|nvm\|cpu, maxUtilisation?: <percent>}]`. With `verificationMethod: analysis` and every check passing (`syscribe budgets`), the requirement needs no TestCase; a failing check is W694, a bad entry E694. |
| `derivedFrom` | List of parent Requirement `id`s — triggers §12 rules |
| `breakdownAdr` | Qualified name of an `accepted` ADR — **required whenever `derivedFrom` is set** (E310); also required when integrity level is lower than the source (W808) |
| `decompositionKind` | For an ASIL D / SIL 4 decomposition: `independent` · `redundant` · `diverse` (informational; shown in the `safety-case` report). The decomposition's siblings must satisfy **distinct** architecture elements (`E865`) and number **≥2** (`W860`). |

### Normative body rules

- The Markdown body **before the first `##` heading** is the normative text.
- It must be **non-empty** (error E012) and contain the word **`shall`** (warning W001).

### Numbered items, anchors and citations

When a requirement lists several obligations, write them as a top-level numbered list and give
each item that others may rely on a stable **anchor** right after its number — `{#slug}`, slug
lowercase letters/digits/`-`, starting with a letter:

```markdown
The key server shall:

1. {#grant-keys} **Server keys.** Hold the grant keys in an HSM.
2. {#rotate} **Rotation.** Rotate the keys every 12 months.
```

Items are numbered by position; `show`/`export-html` hide the token. From any other element's body,
cite an item **by anchor**: `REQ-KEY-001#grant-keys`. Avoid `REQ-KEY-001#2` and the legacy
`REQ-KEY-001 item 2`: a number shifts when an item is inserted, and only an anchored citation can be
baselined (`suspect accept <src> REQ-KEY-001#grant-keys`, so `W090` fires only when that item changes).
Cite a PlanningItem question as `PI-KEY-001#Q3`. Confirm with `check-ref REQ-KEY-001#grant-keys`.
Validation: `W092` dangling item/question reference or duplicate anchor; `W093` a non-draft element
cites a still-open question (answer it first); `W094` an answered question is still cited as "to
confirm" (state the answer instead; phrases set by `[references] open_markers`).

### Design values: reference, never copy

When a requirement, TestCase scenario or planning item states a number that a design element
holds as an attribute (a size budget, a limit, a rate), write a **value reference** instead of the
number: `{{Elem.attr}}`, where `Elem` is the element's stable id, qualified name or (if unique) basic name and `attr` the
attribute — a `features:` entry with a `value:` (nested: `outer.inner`), an `Attribute` child, a
tagged value `Stereotype.key`, or a budget field such as `ram` or `period`. It works in prose and
inside ` ```gherkin ` scenarios (not in other code). `show`/`export-html` render the current value
and unit, so the text follows the design when it changes; a copied number goes stale. A state
machine's guards, `after:` timers, effects and initial values, and executable scenario steps, read
the value too, so a running scenario checks it: write `after: "{{Grid.clearingMs}}"`, never the
number, and no unit after the reference (a value with a `unit:` already carries it). Validation:
`E331` the reference does not resolve (the message lists the element's attributes — pick one);
`W096` a literal equals a previous value of an attribute of a linked element (a stale copy — replace
it with the reference); `W095` (opt-in `[references] copied_values = true`) a literal equals its
current value. `refs Elem.attr` lists every use and copy. A feature parameter is a placeholder
`{{Features::F.p}}` instead: executable scenario steps read it under `--config` as the machine does
(as written, unit after it: `When {{Features::F.p}} s elapses`; titles keep it). A step that reads the
same value as the machine changes with it, so keep a scenario with an independent expected number.

A value you cite should also be **checked**: a constraint, a `budgetChecks:` entry, a
`parameterConstraints:` entry or an executable scenario that reads it. `syscribe knockout
[Elem.attr] [--config C]` changes each value in memory and grades it by what notices (`killed`,
`loose`, `exported`, `mentioned-only`, `unnoticed`); it also lists *unwired copies* — a machine or
scenario that states the number instead of reading the parameter. With `[references] knockout =
true`, `W333` flags a cited value or bound parameter nothing checks; `knockout --config C --record`
records a scenario kill for it.

### Requirement wording and the glossary

Write each obligation with `shall` (not `must`/`should`), state a measurable property instead of a
vague word (`clear`, `sufficient`, `fast`, `appropriate`, `optimal`, …), avoid escape clauses (`if
possible`, `as appropriate`, `etc.`, `and/or`), give every bound a unit, and never leave `TBD`.
`syscribe -m model/ req-lint [REQ-X]` checks exactly this (W110–W119); run it on what you write.
When a project word is precise in this domain, define it once as a `Term` (`syscribe template Term`,
or many on a `Glossary` sheet) instead of rewording it everywhere: a word inside a Term is never
reported as vague, and `glossary candidates` lists what to define first. A finding that is right
where it is gets a waiver with a reason: `set REQ-X lintWaiver.add code=W110 match=<word>
reason="…" --by <you>` — never waive to silence the tool.

### Requirement hierarchy

```
REQ-SYS-000  (parent — stakeholder goal, no derivedFrom, no reqDomain needed)
  ├── REQ-HW-001   (leaf, derivedFrom: [REQ-SYS-000], breakdownAdr: Decisions::MyADR, reqDomain: hardware)
  └── REQ-SW-001   (leaf, derivedFrom: [REQ-SYS-000], breakdownAdr: Decisions::MyADR, reqDomain: software)
```

**Parent requirements** must **never** appear in any element's `satisfies:` list (error E312). Only leaf requirements may be satisfied.

**Getting the next ID:** `syscribe -m model/ next-id REQ-AID-FC` → prints e.g. `REQ-AID-FC-002`

**Template:** `syscribe -m model/ template Requirement`

---

## Part 5 — Architecture Decision Record (`type: ADR`)

### Required fields

| Field | Rule |
|---|---|
| `id` | Must match `^ADR(-[A-Z0-9]{2,12})*-[0-9]{3,8}$` |
| `name` | Short description of the decision — free prose |
| `status` | `proposed` · `accepted` · `deprecated` · `superseded` |

**ADR must be `accepted` before any Requirement can cite it in `breakdownAdr:`** (warning W303 if still `proposed`).

**Amend, never silently edit, an accepted ADR.** When a decision must change after acceptance, edit its text **and** record the change: `syscribe -m model/ set <ADR-id> amendment.add kind=clarification|scope-change reason="…" [ref=…] --by <you>` appends `{date, by, reason, ref?, kind}` to `amendments:` (date = today). `clarification` keeps the meaning; `scope-change` changes it and needs `ref:` to the owner's decision — an answered question `PI-X#Qn`, a `ReviewRecord`, or a person's commit (else `W325`). `E330`: malformed entry or unresolved `ref`. With `[traceability] require_amendments = true`, an edit since acceptance with no amendment dated on or after it is `W324`. The same applies to a `Requirement` at `approved`/`implemented`/`verified`. Never fold the change into the prose silently, and never reset `status:` to dodge the check; to replace a decision, use Pattern F.

Body structure: `## Context`, `## Decision`, `## Consequences` (conventional — not validated beyond being non-empty).

**Getting the next ID:** `syscribe -m model/ next-id ADR-AID-SAFE`

**Template:** `syscribe -m model/ template ADR`

---

## Part 6 — Native TestCase (`type: TestCase`)

### Required fields

| Field | Rule |
|---|---|
| `id` | Must match `^TC(-[A-Z0-9]{2,12})*-[0-9]{3,8}$` |
| `name` | Short description — free prose |
| `status` | `draft` · `review` · `approved` · `active` · `retired` |
| `testLevel` | `L1` · `L2` · `L3` · `L4` · `L5` |
| `verifies` | List of Requirement `id`s — **must not be empty** (error E013) |
| `verifiesElement` | Optional list of `PartDef`/`InterfaceDef`/`ActionDef`/`StateDef` qnames the test verifies directly (E129 if another kind). An active architecture element with no such link and no verified satisfied requirement gets `W104`; silence it with `testExempt: <why>` on the element |

### Body rules

- Must contain a fenced ` ```gherkin ` block (error E011).
- First ` ```gherkin ` block must begin with `Feature:` (error E015).
- Every `Scenario Outline:` must have an `Examples:` table (error E014).
- When a TestCase verifies several requirements, tag each scenario with the ones it is evidence for: `@verifies REQ-A,REQ-B` on the line before `Scenario:` (GH #344). Tags only narrow `verifies:`; a tag naming a requirement outside it is `W994`, and a `verifies:` requirement no tagged scenario claims is `W995`. `requirement-coverage` then shows which requirements have executable evidence.

**Getting the next ID:** `syscribe -m model/ next-id TC-AID-FC`

**Template:** `syscribe -m model/ template TestCase`

---

## Part 6b — Native TestPlan (`type: TestPlan`)

A `TestPlan` groups reusable `TestCase`s into the unit a team executes and reports
against. It is a per-product artifact: typically one plan per `(configuration, scope)`.
Place plans under `TestPlans/`.

### Fields

| Field | Rule |
|---|---|
| `id` | Required; must match `^TP(-[A-Z0-9]{2,12})+-[0-9]{3,8}$` |
| `name` | Required — free prose label |
| `status` | Required; `draft` · `review` · `approved` · `active` · `retired` |
| `scope` | Optional; `unit` · `smoke` · `integration` · `hil` · `certification` · `security` · `regression` (other values warn `W610`). Distinguishes multiple plans over the same config. |
| `configurations` | Optional; a `Configuration` id or list. Absent = applies to every configuration. Each must resolve (`E606`). |
| `demonstrates` | Optional; goals/requirements this plan is evidence for (`E603` if unresolved). Not required. |
| `testCases` | Optional; explicit `TC-*` members (`E601` if not a TestCase). |
| `selection` | Optional additive query: `testLevels` (L1–L5), `domains` (system/hardware/software), `tags`. |

Effective members = `testCases` ∪ `selection` matches. Membership of a config is still
computed from each TestCase's own `appliesWhen:` — the plan only says which products it
is *for*.

### Tooling

- `syscribe -m model/ testplan` — list plans (scope, configs, coverage %, verdict).
- `syscribe -m model/ testplan TP-X [--json]` — per-plan detail.
- `--plan TP-X` lens on `matrix`, `verification-depth`, `audit` (composes with `--config`).

**Getting the next ID:** `syscribe -m model/ next-id TP-DELIVERY-INTEGRATION`

**Template:** `syscribe -m model/ template TestPlan`

---

## Part 6c — ReviewRecord (`type: ReviewRecord`)

A `ReviewRecord` (id `RR-*`) captures a **formal review event** (design / requirements /
hazard / test-readiness review, inspection, walkthrough) and the model elements it covers —
a thin, **baselined traceability anchor**. Keep it thin: put a `recordedAt:` URI to the
external review (e.g. a GitHub PR) and the action-item dispositions in the model; the
discussion stays in the review tool.

```yaml
---
type: ReviewRecord
id: RR-SW-ARCH-001
name: Software Architecture Review — Sprint 12   # free prose
status: closed                # open | closed | waived
reviewType: design_review     # requirements_review | hazard_review | test_readiness_review | inspection | walk_through
reviewDate: "2026-05-14"
reviewedBy: [alice, bob]
recordedAt: "https://github.com/org/repo/pull/42"   # thin pointer to the review
reviews:                      # ≥1 covered elements (qnames or stable IDs)
  - Logical::ABSController
  - REQ-ABS-001
items:
  - { description: "Add watchdog requirement.", disposition: closed, closedBy: REQ-ABS-WD-001 }
---
```

Validation: `E700` (required fields), `E701` (RR-* id), `E702`/`E703`/`E705` (status / reviewType /
disposition enums), `E704` (unresolved `reviews:`), `W700` (closed review with an open item),
`W704` (a non-draft Requirement covered by no review — dormant unless ReviewRecords exist).
Commands: `reviews`, `review <RR-id>`, `reviews --coverage`. Template: `template ReviewRecord`.

---

## Part 6d — TradeStudy (`type: TradeStudy`)

A `TradeStudy` (id `TRD-*`) records a **weighted-criteria evaluation** of design alternatives.
The tool computes (never writes) min-max normalised scores, weighted totals, and rankings.

```yaml
---
type: TradeStudy
id: TRD-COMM-001
name: Communication Bus Trade
status: complete             # draft | review | complete
objective: REQ-COMM-001      # the Requirement this study informs (optional)
decision: ADR-COMM-BUS-001   # the ADR recording the choice (optional; W061 if complete and absent)
criteria:
  - { name: latency, weight: 0.6, direction: minimize, unit: ms }   # weight in [0,1]; tool normalises
  - { name: cost,    weight: 0.4, direction: maximize, unit: Mbps }
alternatives:
  - { name: CAN-FD, element: Physical::CANFDBus }
  - { name: TSN }
scores:
  - { alternative: CAN-FD, criterion: latency, score: 0.5 }
  - { alternative: CAN-FD, criterion: cost,    score: 8 }
  - { alternative: TSN,    criterion: latency, score: 0.1 }
  - { alternative: TSN,    criterion: cost,    score: 1000 }
---
```

Validation: `E869` (required), `E870` (TRD-* id), `E871`–`E873` (criteria), `E874`/`E875`
(alternatives), `E876`/`E877` (scores), `W061`–`W064` (advisories). Command: `trade-study [<TRD-id>]`.
Template: `template TradeStudy`.

---

## Part 6e — PlanningItem (`type: PlanningItem`)

A `PlanningItem` (id `PI-*`) is a durable work item — epic/story/task — on the way from a
`Requirement` to satisfied/verified. Items form a strict **single-parent tree** (`parent:`); a
top-level item (no `parent:`) must name the Requirement(s) it `achieves:`.

<!-- syscribe-example: expect W334 reason="the repo: entry names a repository that is not checked out in the example" -->
```yaml
---
type: PlanningItem
id: PI-BRAKE-001
name: Implement brake-pressure monitor
status: in_progress          # todo | in_progress | blocked | done
itemType: feature            # bug | task | feature (optional)
priority: high               # urgent | high | medium | low (optional; absent = medium)
achieves: [REQ-BRAKE-001]    # top-level only; a child sets parent: PI-… instead
assignedTo: jdoe             # optional Unix-style username
evidence:                    # a leaf claiming status: done needs ≥1 resolving entry (E719)
  - ref: TC-BRAKE-001
  - commit: "3f9c2a1e7b"     # optional: the commit that delivered it (7-40 hex, checked against git, E728)
  - commit: "8d41b0c2"
    repo: code               # optional: the git repository holding it (a submodule or sibling dir under repo_root)
---
```

Validation: `E708`/`E709`/`E729` (status / itemType / priority enums), `E712` (parent cycle), `E713`–`E715`
(`achieves:` missing / unresolved / not a Requirement), `E719` (done leaf without evidence),
`E720`/`E721` (`blockedBy:` dangling / cycle; an entry may cite a question `PI-X#Q1`), `W308` (an element `blockedBy:` entry set but not `blocked`; a cited question never raises it),
`W310` (done, but the achieved Requirement lacks the required TestCase), `W311` (two active items
overlap). `next` offers the most pressing item first: the open work an item waits on (its
`blockedBy:` items, a composite's open steps, the item that `achieves:` an unmet ADR blocker) inherits
its priority, computed and never written — set `priority:` only on the item that matters, never copy it
down onto its blockers. Mark progress with `set <PI-id> status=done` / `set <PI-id> evidence.add ref=<TC-id>`.
If `.syscribe.toml` has `[planning] require_testcase_evidence = true`, every `active` TestCase you
deliver must be named by some item's `evidence: - ref:` (`W319`; `coverage --json` lists the
unplanned ones as `testCasesWithoutPlanningEvidence`). Record the commit that delivered an item with
`set <PI-id> evidence.add commit=<sha>` (never invent a hash: `E728` flags one git does not know; for code in
another git repository add `repo=<dir>`, the directory of that repository relative to the repository root;
a `repo:` that is not checked out is the warning `W334`, and `set` refuses it until it is);
`[planning] require_commit_evidence = true` makes it required on a done leaf (`W321`) and
`check_commit_paths = true` checks it touches the item's paths (`W320`). `log --item <PI-id>` lists them.
When several agents share one model, `claim <PI-id> --by <agent-id>` before starting and
`release <PI-id>` when finished (advisory `claimedBy:`/`claimedAt:` — never hand-edit them). A claim
expires `[agents] claim_ttl` (default 24h) after `claimedAt`; re-claim to keep a longer task.
A recurring chore carries `recurs:` (`P1M`, `weekly`, `every 6 weeks`, or `{every, on, since, grace, lead,
until}`; `E780` malformed): log each occurrence with `set <PI-id> completion.add [date=…] [note=…]
[evidence.path=…] --by <you>` (a `completions:` entry, `E781` malformed) and never set it `done` for an
occurrence — `status: done` ends the recurrence. A TestCase with `recurs:` falls due a period after its
latest pass; a ReviewRecord recurs through `repeats:` chains (`E782`). Ask `syscribe -m model/ due` what is
due; never compute a date yourself.
Template: `template PlanningItem`.

---

## Part 7 — Allocation (`type: Allocation`)

Allocations link a `software` or `system` element to a `hardware` element. Use them for cross-domain integration; never use `supertype:` across domain boundaries.

Required: `allocatedFrom` and `allocatedTo` must both resolve to known elements (errors E502, E503).

**Template:** `syscribe -m model/ template Allocation`

---

## Part 7b — Closing the Architecture: Resolving Leaf PartDefs

A **leaf PartDef** is a `PartDef` or `Part` that has no sub-part children in the model — it represents the lowest-level component that actually implements requirements. The closure pass ensures every leaf PartDef is assigned to at least one leaf requirement, and every leaf requirement at `approved` or higher is assigned to at least one element.

### Step 1 — Find unassigned leaf requirements

```bash
syscribe -m model/ validate 2>&1 | grep W300
```

W300 fires for every leaf `Requirement` at `status: approved` or `implemented` that has no element with `satisfies:` pointing to it. This is your work list.

### Step 2 — Find under-specified PartDefs

```bash
syscribe -m model/ list PartDef
```

For each PartDef, check what requirements it already covers:

```bash
syscribe -m model/ why <qname>          # requirements this element satisfies
syscribe -m model/ links <qname>        # all outbound and inbound relationships
```

### Step 3 — Assign requirements

For each unassigned leaf requirement:
1. Identify the PartDef responsible for implementing it.
2. Add the requirement `id` to that PartDef's `satisfies:` list.
3. Verify domain compatibility: `domain:` on the PartDef must match `reqDomain:` on the requirement (or one of them is `system`). Error E313 if they differ.
4. Verify the requirement is truly a leaf (no `derivedChildren`). Error E312 if you try to satisfy a parent requirement.

```yaml
# example update to a PartDef
satisfies:
  - REQ-AID-FC-001    # existing
  - REQ-AID-FC-002    # newly assigned
```

### Step 4 — Requirements satisfied by several elements

A leaf requirement may be satisfied by more than one element — a `PartDef` plus the `StateDef` that gives it its behaviour, redundant channels, a component plus its interface. This is legitimate and raises no finding (W301 is retired). Do **not** invent child requirements just to get one satisfier per leaf; decompose only when the children say something new. Never satisfy a *parent* requirement (E312).

### Step 5 — Handle deployment packages

Any `PartDef` with `isDeploymentPackage: true` must have at least one `Allocation` linking it to a `hardware` element (error E314). Create an `Allocation` element or add `allocatedTo:` directly:

```yaml
# In Allocations/SWtoHW.md
type: Allocation
allocatedFrom: Software::MyModule
allocatedTo: Hardware::TargetBoard
```

### Step 6 — Final validation

```bash
syscribe -m model/ validate
```

Target state at end of closure pass:
- **0 errors**
- **0 × W300** — every leaf requirement at `approved`/`implemented` has a satisfying element
- **0 × E314** — every deployment package has an allocation to hardware

Remaining acceptable warnings after closure: W007 (unused definition types), W305 (parent requirement without system-integration TestCase), W008 (README file).

### Summary checklist for each leaf PartDef

- [ ] `domain:` is set (`system`, `hardware`, or `software`)
- [ ] `satisfies:` lists only leaf requirement IDs (no parents — E312)
- [ ] Every listed requirement's `reqDomain:` is compatible with this element's `domain:` (E313)
- [ ] If `isDeploymentPackage: true` → at least one `Allocation` to a `hardware` element exists (E314)
- [ ] If `asilLevel:`/`silLevel:` is set on any satisfied requirement → the same field is set on this PartDef (E843)

---

## Part 8 — Ports & Interfaces

**Data records vs flowing items (`E123`).** A usage is typed by a definition of the matching kind: `Attribute` ← `AttributeDef`/`EnumerationDef`; `Item`/`Part` ← `ItemDef`/`PartDef`/…; `Port` ← `PortDef`; `Connection` ← `ConnectionDef`/`InterfaceDef`; `Interface` ← `InterfaceDef`; `Action` ← `ActionDef`; `State` ← `StateDef` (other usage kinds follow the same pairing; `Constraint`/`Calculation` also accept a `PartDef`/`ItemDef` context). Pick: a **data record or value type** (a CRC record, a decision, a request's fields) → `AttributeDef` + `type: Attribute`; something that **flows** between parts or is sent/received (signals, messages, material, a `send:`/`accept:` payload, a flow's type) → `ItemDef` + `type: Item`; a fixed set of literals → `EnumerationDef`. Do not "fix" `E123` on an `Attribute` typed by an `ItemDef` by changing the usage to `type: Item` unless the thing really flows — define the record as an `AttributeDef` instead.

**Decision guide (model this right).** A `PortDef` is a reusable *kind* of connection point with directed features (`in`/`out`/`inout`); a `Port` is a usage of one on a part (in `features:`, `type: Port`, `typedBy:` the PortDef). An **`InterfaceDef` is a kind of `ConnectionDef` whose ends are ports** — use it for a reusable compatible pairing; a `ConnectionDef` connects arbitrary features/parts. Pick: expose a point → `Port`; reusable port pairing → `InterfaceDef`; arbitrary connection → `ConnectionDef`; wire two ports → a connection usage (`connections:` `from`/`to` feature chains, `typedBy:` the interface); move items → `flowConnections:`; equate features → `bindingConnections:`. Say what a connection carries with `flowKind:` (`power`, `signal`, `command`, `data`, `protection`, `mechanical`) on the `PortDef`, the port or the `connections:` entry, so diagrams draw power, commands and trips differently (§8.16.9); any other value is `W419`.

**Conjugation:** the receiver is the **conjugate** of the sender — directions flip (`in`↔`out`; `inout` self-conjugate). Use a conjugate `PortDef` (`conjugates:`) for reuse, or `isConjugated: true` on the usage. Full guide: `syscribe spec types` and format spec §8.3.

### PortDef with Operations (`type: PortDef`)

Operations on a PortDef:
- `isAsync: true` and `returnType:` are mutually exclusive.
- `direction:` values: `in` · `out` · `inout`.
- `typedBy:` and `returnType:` trigger W404 if they resolve neither to a model element nor to a standard-library type — `ScalarValues::Real`, `ISQ::MassValue` etc. are recognised built-in and raise nothing.

**Template:** `syscribe -m model/ template PortDef`

---

## Part 9 — Diagrams

Every diagram is a `type: Diagram` element in `Diagrams/`. Five authoring approaches:

- **Derived** (`BDD`, `IBD`) — **preferred for these two kinds.** Declare only `diagramKind:` and `subject:` (BDD: a `Package`, `PartDef` or `ItemDef`; IBD: a `PartDef` or `Part`) and no `shapes:`; the blocks, compartments, ports, inheritance, composition and connections are derived from the model and follow it. `include:`/`exclude:` (qualified names or names relative to the subject) narrow the view. A `shapes:` block switches the diagram to the hand-listed manifest form below. `diagramKind: Deployment` (subject: a Package or a part with `deploymentKind:`) is derived only: deployment nodes nested by composition, each holding the software allocated to it with its ASIL/SIL and `replicated` badge; software deployed on no node is W734. `diagramKind: Component` (subject: a Package or a PartDef/Part) is derived only: parts as components, a port typed by a `PortDef`/`InterfaceDef` drawn as a lollipop when provided and a socket when required — required means conjugated (`isConjugated: true`, `~Type`, or a `conjugates:` PortDef) or, unconjugated, `direction: in`; connections are labelled with the interface; a socket nothing provides is W422. `diagramKind: Class` (subject: a Package or one definition) is derived only: definitions and data types as classes with `name: Type [unit] {range}` attribute lines, enumeration literals and `operations:`; specialisation, composition (a part usage), aggregation (`isReference: true`) and association (a `ConnectionDef`) with the multiplicity at each end.
- **PlantUML companion** (`pumlMode: companion`) — **preferred** for StateMachine, Sequence, and Requirement diagrams (and the manifest form of BDD/IBD). Syscribe generates a `.puml` source file; PlantUML renders it to SVG. Each shape carries a clickable hyperlink back to its element in the web browser. Set `pumlMode: companion`, `pumlFile:`, and add an `<img>` tag in the body referencing the anticipated SVG. Run `syscribe -m model/ plantuml` then `syscribe -m model/ plantuml render`.
- **Mermaid** — for traceability trees, flow diagrams, simple state machines. Set `diagramKind: Mermaid`. Include a fenced ` ```mermaid ` block (error E400 if absent).
- **Companion SVG** (`svgMode: companion`) — an SVG file next to the `.md`, saved from the browser (Save companion SVG) or rendered by `syscribe -m model/ plantuml render`. Commit the SVG as a companion file.
- **Embedded SVG** — hand-coded SVG using the symbol library, for precise SysML notation.

### Diagram element frontmatter

```yaml
---
type: Diagram
name: UAVSystemBDD
diagramKind: BDD            # BDD | IBD | StateMachine | Sequence | Requirement | Mermaid
subject: UAV::UAVSystem     # element this diagram depicts (W401 if it doesn't resolve)
pumlMode: companion         # generate .puml via `syscribe -m model/ plantuml`; render SVG via `… plantuml render`
pumlFile: ./UAVSystemBDD.puml
# svgMode: inline           # alternative: embed SVG directly in body
shapes:                     # shape-id → descriptor
  s-uav: {ref: "UAV::UAVSystem", kind: PartDef}
  s-fc:  {ref: "UAV::Avionics::FlightController", kind: Part, parent: s-uav}
edges:
  e-comp: {source: s-uav, target: s-fc, kind: composition}
---

![UAVSystemBDD](./UAVSystemBDD.svg)
```

Shape `ref:` triggers W402 if it doesn't resolve. Edge `source`/`target` trigger W403 if they don't match a defined shape-id.

### Annotating Mermaid nodes with model element references (`%% ref:`)

Place `%% ref: QualifiedName` immediately before the node or edge it annotates. W408 fires on an unresolved annotation; W409 fires when a Mermaid diagram has no annotations at all.

````markdown
```mermaid
graph TD
  %% ref: AID::Avionics::FlightController
  FC["FlightController"]

  %% ref: Requirements::FaultDetection::REQ-AID-FC-001
  REQ["REQ-AID-FC-001"]

  FC --> REQ
```
````

### Embedded SVG — available symbols

| Symbol id | Use for |
|---|---|
| `#sym-PartDef` | PartDef or Part blocks |
| `#sym-ItemDef` | ItemDef blocks |
| `#sym-ActionDef` | ActionDef blocks |
| `#sym-RequirementDef` | RequirementDef blocks |
| `#sym-requirement` | Native Requirement blocks |
| `#sym-testcase` | TestCase blocks |
| `#sym-boundary` | IBD system boundary frame |
| `#sym-port` | Port squares on block borders |
| `#sym-state` | State nodes |
| `#sym-initial` | Initial pseudostate |
| `#sym-actor` | Actor (stick figure) |
| `#sym-usecase` | Use-case ellipse |

**Arrow markers:** `#arrow-open` · `#arrow-filled` · `#arrow-inherit` · `#arrow-composition` · `#arrow-aggregation` · `#arrow-flow`

SVG conventions: root `<svg>` uses `xmlns:sysml="urn:syscribe:1.0"`. Each shape is a `<g id="<shape-id>" sysml:ref="<qname>" transform="translate(x,y)">`. Shape `id` must match the `shapes:` frontmatter key; `sysml:ref` must match the `ref:` value.

### Diagram validation rules

| Code | Condition |
|---|---|
| E400 | `diagramKind: Mermaid` but no ` ```mermaid ` block |
| E403 | `pumlMode` has an unrecognized value |
| E404 | `pumlMode: companion` set but `diagramKind` is absent |
| W400 | Diagram has no `diagramKind` |
| W401 | `subject:` does not resolve |
| W402 | Shape `ref:` does not resolve |
| W403 | Edge `source`/`target` is not a defined shape-id |
| W408 | Mermaid `%% ref:` annotation doesn't resolve |
| W409 | Mermaid diagram has no `%% ref:` annotations |
| W413 | `pumlMode: companion` but body has no `<img` tag |
| W414 | `pumlMode: companion` but the `.puml` file does not exist yet |
| W417 | `include:`/`exclude:` on a manifest diagram (ignored), or an entry naming no member of the subject |
| W418 | Derived diagram's `subject:` type is not valid for its `diagramKind:` — drawn empty |
| W419 | A `flowKind:` or port `side:` that is not known, or set where it is not read |
| W420 | `groupBy:` other than `domain` (Component: `domain`/`package`), or not on a derived IBD or Component diagram — ignored |
| W421 | A view (`include:` mapping, `style:`, `layout:` hint) that is malformed or names nothing — ignored |
| W422 | A Component diagram's socket (required interface) that nothing connects to and nothing on the diagram provides |

---

## Part 9b — Variability (Product Lines, §9)

**Opt-in.** Skip this entirely for single-product models. The variability dimension is dormant — and changes nothing about validation — unless the model has at least one `FeatureDef` *and* something links to it. Add it only when modelling a product line.

Three building blocks:

| Element / field | Role |
|---|---|
| `type: FeatureDef` | A node in the feature model (a selectable characteristic). **Requires a mandatory `id:` matching `FEAT-*`** (`E201` if missing); labelled by `name`. `groupKind:` (`optional`/`alternative`/`or`) groups its children; `mandatory: true` makes it a mandatory member of its parent (combine with `groupKind: alternative` for a mandatory XOR group). |
| `type: Configuration` | A named product variant. `id:` matches `CONF-*`; `name:` and `status:` are required (`E201`); `featureModel:` names the feature package; `features:` is a **map** of `<FeatureDef QName>: true/false` naming the product's **choices** and must be a valid product: one child of an `alternative`, a count within an `or` group's `cardinality:`, and honour `requires:`/`excludes:` — `validate` reports `E217`/`E218`/`E219`/`E220` otherwise. Do not spell out what the feature tree implies: a parent of a selected feature and a `mandatory: true` member of a selected parent (or a mandatory top-level feature) are selected without being named (`show <CONF>` lists them as `implied by …`/`mandatory`); only setting a mandatory feature to `false` is `E216`, and a selected feature whose parent is set to `false` is `E244`. A `draft` Configuration is reported only for what is already wrong. There is no `defaultValue:` on a feature — use `mandatory: true` or an entry per Configuration. Optional `subConfigurations:` consolidates other, already-configured `Configuration`s — see below. |
| `appliesWhen:` | On *any* element (including a `TestCase`): conditions it on a boolean expression over `FeatureDef` QNames. |

**Single-file alternative — `type: FeatureModel` (§9.6a).** A `FeatureDef`-per-file layout doesn't scale to a large feature tree. Prefer one `type: FeatureModel` sheet with a **flat**, dot-named `featureTree:` list instead — it's exploded into ordinary `FeatureDef` elements before validation, so every other rule/command treats it identically:

```yaml
# Features/_index.md
---
type: FeatureModel
name: Features
featureTree:
  - name: Platform
    mandatory: true
    groupKind: alternative
  - name: Platform.CortexM      # dotted path relative to this sheet → Features::Platform::CortexM
    groupKind: optional
  - name: Wdt
    groupKind: optional
crossTreeConstraints:           # requires:/excludes: as one section (inline requires:/excludes: on an entry still works too)
  - feature: Wdt
    requires: [Platform.CortexM]
parameterConstraints:           # §9.7 cross-feature numeric constraints belong directly on this sheet too
  - id: PC-EXAMPLE
    expression: "Features::Wdt.timeoutMs <= 5000"
    severity: error
---
```

An entry's `name:` is a dotted path, **not** a single basic name — the synthesized `FeatureDef`'s own `name:` becomes just the last segment. `id:` is optional here (unlike a plain per-file `FeatureDef`, where it's still mandatory) — omitted, it's derived from the entry's own dotted path (`Platform.CortexM` → `FEAT-PLATFORM-CORTEXM`); an explicit `id:` always wins. An entry with no `name:` (or an empty path segment) is `E231`; a duplicate resolved qname is `E232`; a derived (or hand-typed) id that collides with another id in the model is `E101`, and one that fails the `FEAT-*` pattern is `E006` — the same codes a hand-authored `FeatureDef` would get; a `crossTreeConstraints:` entry whose `feature:` isn't defined in this same sheet's `featureTree:` is `E233`; `featureTree:` on anything but `type: FeatureModel` is `W048`. `Configuration` needs no equivalent — it's already one file.

**`appliesWhen:` forms** — a bare QName, a list (AND), or an expression with `and`/`or`/`not`/parentheses:

```yaml
appliesWhen: Features::Wdt
appliesWhen: "Features::CortexM and Features::Mpu"
appliesWhen: "(Features::A or Features::B) and not Features::A"
```

Every operand must resolve to a `FeatureDef` (else `E209`).

**Behaviour that only some products have stays in one state machine.** A `subStates:` entry and a `transitions:` entry take `appliesWhen:` like a `features:` or `connections:` entry. A sub-state that is left out takes its nested entries with it, but a transition is never removed for you: put the same condition on every transition that enters or leaves a gated sub-state, or the product without the feature gets `W076`. Check each product with `validate --all-configs`, and run `simulate` with `--config`.

**A value that differs between products stays in one element (GH #601).** Never copy an element per variant. If the value follows a feature *selection*, write same-name `features:` entries gated by `appliesWhen:` (each is in a product only where its own condition, its enclosing entries' and the element's hold; `E209` checks the operands). If it is a product *parameter*, bind it once: `value: "{{Features::F.p}}"` (a whole quoted placeholder; also an `Attribute`'s `value:` and an `AttributeDef`'s `default:`), substituted per `Configuration`; omit `unit:` to take the parameter's (a different one is `E254`; a parameter with no unit takes the entry's). To read one product's values run `show <elem> --config <CONF>` (MCP `get_element` with `config`); `diff --config A --config B` lists the entries whose values differ.

```yaml
features:
  - {name: maxV, value: 253, unit: V, appliesWhen: Features::Grid::EU}
  - {name: maxV, value: 132, unit: V, appliesWhen: Features::Grid::US}
  - {name: limit, value: "{{Features::Inverter.limitV}}"}
```

Same-name entries must be exclusive: two active in a stored `Configuration` (one at least gated) is `E252`; an ungated duplicate is `W252`; `feature-check --deep` reports `W253` for any product with two or none. `{{Elem.maxV}}` in prose then reads the product's value under `--config` and stays as written without it; `refs Elem.maxV` lists every alternative.

**Test coverage is variant-aware — there is no `runsIn` field.** A `TestCase` *runs in* a `Configuration` iff its `appliesWhen:` is satisfied by that configuration's `features:` selections; a `TestCase` with no `appliesWhen:` runs in every configuration. To check coverage per variant:

- `syscribe -m model/ matrix` — Requirement × Configuration grid (cells: covered / gap / N-A). Use `--json` for structured output, `--tag` to filter rows.
- Validation emits **W015** when a requirement is active in a `Configuration` but no non-draft `TestCase` running there verifies it. Gate it with `validate --deny W015`.

If two configurations would have identical `features:` (e.g. emulator vs physical rig), model the distinguishing axis as its own feature (e.g. an `ExecEnv` alternative group) rather than reaching for a separate field.

**Feature lifecycle (`ADR-SYS-FEATLIFE-001`).** A `FeatureDef` (or `featureTree:` entry) may carry `status: proposed | active | deprecated | retired` (absent = `active`; another value is `E007`) and, only when `deprecated` or `retired`, `replacedBy:` naming the successor feature(s) (`E258` otherwise). Never delete a feature that products still select: deprecate it with a `replacedBy:` (review/approved/released Configurations that still select it get `W236`, which names the replacement), migrate them, then set `status: retired` (any Configuration still selecting it is `E246`; every analysis deselects it; whatever that leaves in no product — its children, features whose `requires:` names it, elements it gates — is `W241`). Children do not inherit the status. A `proposed` feature in an approved/released Configuration is `W237`.

**Feature parameters (quantitative variability, §9.7).** A `FeatureDef` may declare typed `parameters:` (each `{name, type, range: "min..max" or "min..=max", enumValues, default, isFixed, isRequired, bindingTime, buildVar, drives}`); a `Configuration` binds them under `parameterBindings:` keyed by the dotted reference `<FeatureDef QName>.<param>`. Bindings are validated by `validate`: a binding for an unselected feature (`E203`; a staged Configuration may bind a parameter of a feature a later stage can still select), of a fixed parameter (`E204`), out of `range:` (`E205`), not in `enumValues:` (`E206`), or to an undeclared/legacy-`::` path (`E222`) is an error; a selected feature's required, default-less parameter left unbound warns (`W017`). Cross-feature `parameterConstraints` (on a package `_index.md`) are evaluated by `feature-check`: a violated comparison is `E221` (or `W025` if `severity: warning`). The optional `bindingTime:` records *when* a parameter is resolved — `compile` < `load` < `runtime` (ordered); an unknown value is `E230`, a parameter bound earlier than a `derivedFrom` source or driver it depends on is `E229` (`feature-check`), binding a `runtime` parameter in a `Configuration` warns `W027`, and `W017` is suppressed for unbound `runtime` parameters. Never write `bindingTime:` on a `features:` entry (`W047`), an `Attribute` or an `AttributeDef`: an entry takes its binding time from the parameter it is bound to and the features that gate it; read it with `show <Elem> --config <CONF>` (open values are marked) and `refs <Elem>.<attr>`. **When code can take a decision (`realisedAt:`, §9.10a).** On the design element whose code realises a variability decision, state the latest stage that code still accepts it: `realisedAt: compile` for an `#ifdef`, `load` for a value read from a parameter file at boot, `runtime` for one read while running. A `Part` inherits it from its `typedBy:` definition. A build variable (`buildExports:`/`buildVar:`) is read at the build stage, `[variability] build_stage` (default `compile`). Give what such an element consumes — its `appliesWhen:` features, its `{{Feature.param}}` placeholders, a parameter whose `consumedBy:` names it — a window that opens by that stage (`E765` otherwise) and, preferably, closes by it (`W758`); a staged Configuration must decide it by then (`E766`).

**Passing a value down a catalogue — `drives:` (§9.7, `ADR-SYS-HPLE-002`).** Every variability link points from the user to the used: a system feature names the component feature it needs with `requires:`, and a system parameter names the component parameters that take its value with `drives: [<FeatureDef>.<param>, …]` on the driving parameter entry (the `FeatureDef` by qualified name or `FEAT-*` id, same model only). The driven parameter takes the driver's value after its own binding and fixed `value:`, before its `default:`; its own `range:` narrows it (`E202`), and `show`/`configure` report the source as `drives <driver>`. `E256` is a malformed or unresolved entry, `E257` a parameter with two drivers, a fixed or derived driven parameter, a self-drive or a cycle. **Never write `bindTo:`** on the component parameter: it points upwards, still works for old models, and is `W256` naming the `drives:` entry to write instead. A component package names no system feature and no system parameter; `contributesTo:` and `satisfies:` on a `Configuration` are retired (`W047`).

**Build-system integration (§9.10a, `build-config`).** Add `buildExports:` to a `FeatureDef` to declare which build variables it contributes and what value to assign when the feature is selected or deselected. Add `buildVar:` to a parameter to map its bound value directly into a build variable. Use `buildOverrides:` on a `Configuration` to set a variable unconditionally (last-writer-wins, resolves `E050` conflicts). Run `syscribe -m model/ build-config --config CONF-X --format cmake` (or `c-header`/`makefile`/`env`/`json`/`kconfig`) to generate the artifact; `--all-configs` produces a JSON array for CI matrix use. Example:

```yaml
# Features/ABS.md
type: FeatureDef
id: FEAT-ABS
name: ABS
buildExports:
  - var: ENABLE_ABS
    whenSelected: 1
    whenDeselected: 0
parameters:
  - name: threshold
    type: ScalarValues::Real
    range: "0..100"
    default: 30
    buildVar: ABS_THRESHOLD
```

```yaml
# Configs/CONF-PREMIUM-001.md
type: Configuration
id: CONF-PREMIUM-001
name: Premium
status: approved               # required (E201); a derivedFrom base must be approved or released
featureModel: Features
features:
  Features::Platform::CortexM: true  # Platform is a mandatory alternative group: one child; Platform itself is implied
  Features::ABS: true
parameterBindings:
  Features::ABS.threshold: 45
buildOverrides:
  DEBUG_BUILD: 0
```

**Configuration inheritance.** A `Configuration` may set `derivedFrom: <CONF-id or qname>` naming **one** local base `Configuration` (which must be `approved`/`released`, else `E215`) and then list only the `features:`/`parameterBindings:` entries it adds or changes; the base's other selections and bindings are inherited (a base binding for a feature the child's effective selection deselects is dropped). Nothing else is inherited. Errors: unresolved base `E234`, non-Configuration base `E235`, inheritance cycle `E236`, more than one base `E237`. **Overrides:** an entry that gives a key a different value than the nearest ancestor naming it changes an inherited decision — list every such key in the child's own `overrides:` (`overrides: [Features::X, Features::Y.param]`, not inherited), or it is `W234`; never list a key you only restate or that no ancestor names (`W235`); a malformed list is `E245`. A **staged** ancestor's decision (`bindingStage:`) cannot be overridden at all, staged child or not, listed or not (`E754`): derive from an earlier, less decided stage instead. Never use `derivedFrom:` to consolidate a peer product line — that is `subConfigurations:`.

**Holistic checks — run `feature-check` (not part of `validate`).** `syscribe -m model/ feature-check` validates the feature model as a whole: `requires:`/`excludes:` resolution (`E212`), configuration validity per configuration (`E216`–`E220`, `E244`; also reported by plain `validate`), dead/always-on optional features (`W011`/`W012`), circular `derivedFrom:` (`E207`), a driven value (`drives:`) outside the driven parameter's `range:` (`E202`), and cross-feature `parameterConstraints` declared on a package `_index.md` — unresolved paths (`E213`) and `appliesWhen:` features used in no configuration (`W014`).

**Whole-space analysis — `feature-check --deep`.** Adds SAT-backed reasoning over a propositional encoding of the feature model (Boolean layer only; deterministic, no external solver; comfortably ~500 features): **void** models (`E223`), **dead** features (`E224`), **false-optional** features (`W018`), **invalid configurations** under full group/cardinality semantics (`E225`, only where `validate`'s `E216`/`E217`/`E218`/`E244` do not already say so), **core** features, a minimal conflict-set explanation, and **diagnoses** (minimal correction sets) for void models. Companion commands: `--count`/`--enumerate` report the valid-configuration space, and `configure <Configuration>` completes a partial selection (forced/free features). Use these to prove the feature model itself is sound and to drive configuration, beyond linting authored configs. (Numeric/parameter SMT reasoning and DRAT proofs are not yet implemented.)

**Configuration lens (`--config`).** The model is a 150% superset; `--config <CONF|features>` projects it onto one variant and runs `validate`/`list`/`export` — and the single-element queries `trace`/`why`/`who-verifies`/`refs`/`links` — over the active elements only (a query whose start element is inactive in the variant exits 1). `validate --config` certifies a variant and flags **escaping references** (an active element pointing at one inactive in that variant: structural `E226` / traceability `W019`); `feature-check --deep` additionally proves no structural reference can escape in *any* valid configuration (`E227`). `validate --all-configs` gates every stored variant; `diff --config A --config B` shows what differs. On a model with no feature model, `--config` must name a stored `Configuration` (check `syscribe -m model/ list Configuration`); anything else is a usage error (exit 1).

**Hierarchical product-line composition — `subConfigurations:` (§14.7, `ADR-SYS-HPLE-001`).** A `Configuration` may consolidate one or more other, already-configured `Configuration`s — reachable locally or, in the common case, via a `[repos]`-mounted lower-tier product-line repo (§14) — into a single higher-tier product (an OEM vehicle line built from a battery-pack line, itself built from a cell-chemistry line). Each `subConfigurations:` entry must resolve to a real `Configuration` (`E516` dangling, `E517` wrong-type) that is itself internally valid before it can be consolidated (`E518`). `parameterBindings:` is reused unchanged — a dotted key resolves transitively through the consolidated subtree at any depth, using the parameter's ordinary, already-mounted qname (peer-native, or a `repoImports:` mount path `<package>::<as>::X` — which `subConfigurations:` entries accept too), no new addressing syntax — but must target a parameter that's genuinely open: selected by the tier that owns it (`E519`, the cross-tier form of `E203`) and not already closed by a nearer tier on the path (`E523`, no double-binding). A parameter left open at an intermediate tier is not a defect — it is exactly how staged, multi-party configuration works — so a still-open required parameter anywhere in the subtree is only ever the opt-in, `--deny`-gateable `W513`, never a hard error. **A lower tier carries zero awareness of whoever might consolidate it** — a descendant `FeatureDef` parameter that needs an external value declares this exactly as it would in an ordinary single-model `Configuration` (`isRequired: true`, no `default`), with no field naming its consolidator; `drives:` stays within one model and never crosses a `subConfigurations:` boundary. **The upper tier may constrain the lower one** (`ADR-SYS-HPLE-002`): an upper `FeatureDef`'s `requires:`/`excludes:` (or a `crossTreeConstraints:` entry) may name a lower-tier `FeatureDef` by its peer qname, `FEAT-*` id or mount path; it is judged against the selections of the consolidated `Configuration`s — `requires:` met when any of them selects it, else `E219`; `excludes:` violated when any does, `E220` — and `feature-check --deep` reports it as `E225`. A lower tier may publish an interface with `exports:` on its catalogue `Package` `_index.md` (features and dotted parameters); an upper tier naming anything else is `E524`, a bad entry `E525`. See `examples/hple-multitier/` for a complete 3-tier worked example.

---

## Part 9c — MagicGrid Overlay (opt-in)

**Opt-in overlay.** The MagicGrid MBSE method (problem black-box **B** / white-box **W** / solution **S** rows × Requirements **1** / Behaviour **2** / Structure **3** / Parameters **4** columns) is supported with **no change to the base format**: all data rides on **`mg_`-prefixed `custom_fields:`** (flat scalars) plus the base `actors:` field, and all MagicGrid-specific validation is **gated behind a profile**. Skip this entirely unless building a MagicGrid model.

**Profile gate.** Declare the profile once in `<model_root>/.syscribe.toml`, then run `validate --profile magicgrid`:

```toml
[profiles.magicgrid]
magicgrid = true
promote = ["W307"]   # optional: gate "use case with no refines:"
```

The `MG###` checks fire only under that profile. The reports (`magicgrid`, `trade-study`, `matrix --allocations`) are read-only and work regardless of profile.

**Overlay fields** (all on `custom_fields:`):

| Field | On | Meaning |
|---|---|---|
| `mg_cell: <coord>` | any element | grid coordinate, one of `B1`–`B4`/`W1`–`W4`/`S1`–`S4`; pillar must match the element type (`MG020`/`MG021`) |
| `mg_external: true` | `Part`/`PartDef` | an actor outside the system boundary (B3) |
| `mg_soi: true` | `Part`/`PartDef` | the single System of Interest block (B3); at most one (`MG060`–`MG062`) |
| `mg_moe: true` + `mg_moe_measures`/`mg_moe_direction` (`maximize`/`minimize`)/`mg_moe_threshold`/`mg_moe_objective`/`mg_moe_weight`/`mg_moe_unit`, and `mg_moe_source` (`expression`\|`measurement`)/`mg_moe_measurement`/`mg_moe_aggregate` to rank on recorded measurements | `CalculationDef`/`AnalysisCase` | a Measure of Effectiveness (B4) (`MG030`–`MG033`) |
| `mg_mop: true` + `mg_mop_refines` (the MoE it refines)/`mg_mop_unit` | `CalculationDef`/`ConstraintDef`/`AnalysisCase` | a Measure of Performance (W4/S4); inverse index `mopRefinedBy` on the MoE (`MG050`–`MG052`) |
| `mg_layer: logical \| physical` | `Part`/`PartDef` | W3 logical vs S3 physical; bridge them only with an `Allocation` (`MG040`–`MG042`) |
| `mg_variant: true` | `Configuration` | a parametric variant — relaxes the `featureModel:` requirement (`E201`); differentiated by `parameterBindings:` alone (`MG070`) |

**Base-format `refines:`.** A `UseCaseDef`/`UseCase` (or `ActionDef`/`Action`/`StateDef`/`State`) declares `refines:` pointing at the `Requirement`/`RequirementDef` it elaborates — an unresolved/wrong-type operand is `E316` (always checked, no profile needed); a non-`draft` `UseCaseDef` with no `refines:` warns `W307`. The reverse index `refinedBy` is computed on each requirement. A case, analysis, verification or use case may also describe its steps with the `ActionDef` fields `subActions:`/`controlNodes:`/`successionConnections:` (checked as on an `ActionDef`, never executable).

**Reports** (read-only): `syscribe -m model/ magicgrid` (B/W/S × 1-4 cell grid, empty-cell hints, plus a `System of interest:` line when one `mg_soi` is set); `syscribe -m model/ trade-study` (MoE-weighted scoring of every `Configuration`, WINNER/FAIL rollup); `syscribe -m model/ matrix --allocations` (allocation source × target matrix with a logical→physical partition when `mg_layer` is present).

---

## Part 9d — Multi-Repository Composition (opt-in, §14)

Large programs split a model across repositories. Declare peer repos in the model-root `.syscribe.toml` `[repos]` table and import their namespaces. **Single-repo models need none of this** — the whole feature is inert without `[repos]`.

```toml
# .syscribe.toml
[repos]
avionics = { path = "../avionics-model", root = "model/" }        # ⇒ W510 (no ref pin)
brakes   = { path = "../brakes-subsystem", root = "model/", ref = "v2.1.0" }
```

A package `_index.md` mounts a peer sub-tree:

```yaml
type: Package
name: Integration
repoImports:
  - repo: brakes        # alias from [repos]   (else E513)
    qname: BrakeSystem  # element/package in that repo (else E514)
    as: Brakes          # local mount name (defaults to last qname segment)
```

Cross-repo `verifies:`/`derivedFrom:`/`satisfies:`/`allocatedTo:` references resolve against the local model first, then each repo in declaration order — by **global stable ID** (`REQ-*`, `TC-*`, …, unique across the whole composition) or qualified name — peer-native, or through the mount point (`Integration::Brakes::REQ-BRK-001` reaches the peer's `BrakeSystem::REQ-BRK-001`). Rules: `E510` circular import, `E511` missing path (no ref), `E512` dangling cross-repo ref, `E513` unknown alias, `E514` unresolved import qname, `E515` duplicate stable ID (local vs peer or peer vs peer), `W510` unpinned repo, `W511` peer `HEAD` drifted from its pinned `ref:`, `W512` submodule peer whose `ref:` disagrees with the parent's `.gitmodules` gitlink (gate a reproducible composition with `validate --deny W511 --deny W512`). Git submodules and `[repos]` are complementary — the submodule pins the checkout, `[repos]` adds cross-ref resolution and the drift/gitlink gates. CLI: `repos list|status|sync`.


A cross-repo reference names a real, **read-only** peer element: `connections:` endpoints are checked against the peer type's ports (`W056`/`E127`), and target checks (`E104`, `E105`, `E312`, `E313`, `E315`, `E316`, …) apply to peer targets with the finding on your file. Never edit a peer file from the composing model. Look a peer element up with `check-ref`/`show` (tagged `[repo <alias>]`), and prefer a mount path, the peer qname or a stable id over bare trailing segments, which name a peer element only when unambiguous.
---

## Part 9e — Executable Behaviour, Evidence and Context (opt-in)

Nothing here changes a model that does not use it. Detail is in `syscribe spec behaviour|evidence|diagrams|variability` and `syscribe help <command>`; this part is only the map.

**Executable behaviour.** A `StateDef` (substates, `transitions:` with `accept`/`guard`/`effect`, `entryAction`/`doAction`/`exitAction`, optional `variables:`) or an `ActionDef` flow is *executable* when its guards and effects are written in the engine's typed, unit-aware expression language (`syscribe eval` tries one). A `Part` joins a machine with `exhibitsStates:`. A physical environment is a `PlantDef` (`parameters`, `inputs`, `outputs`, `states`, equations such as `der(x) = …`, `y := …`), or an FMU on a `Part` with the optional `fmi` build feature. `syscribe compile <StateDef>` type-checks a machine (`E935`). An `ActionDef` is executable when it declares `variables:`, uses `assign:` or contains a `SendAction`. A `SendAction` inside an activity a machine runs is emitted as a message of that machine, like its own `send:` effect. A parameter with no `typedBy:` or `unit:` is a plain number, so declare `unit: SI::m` on one whose value carries a unit. `simulate --strict` reports ties that only document order would resolve.

**Scenarios and verdicts.** A `TestCase` whose `subject:` is a machine, an executable action or a composite carries Gherkin `Scenario`s in its body; `syscribe simulate <TC>` runs them, `--record` keeps the verdict as evidence. Tag a scenario `@verifies REQ-X` to say which requirement it is evidence for (without a tag it claims every requirement of the TestCase), and `@invariant` for a safety property checked under `inject`. `syscribe inject` runs a composite under injected faults and fault-tree cut sets; `syscribe mutate` judges whether the scenarios would notice a seeded bug. To check that a machine ran an effect, entry, exit or do action, write `Then action <A> ran` (also `did not run`, `ran <n> times`, `the actions <A>, <B> ran in this order`), judged since the latest `When` group or, with `since the start`, over the whole run; in a composite scenario name the part, `Then <part> ran action <A>` (also `did not run action <A>`, `ran action <A> <n> times`, `ran the actions <A>, <B> in this order`); never add a counter variable to the machine for a test (`syscribe help simulate`).

**Linking behaviour to architecture.** `models: [<architecture element>]` on the executable part names the `domain:` architecture element it is a behavioural model of; `portMap:` maps ports, `abstracts:` says what the model leaves out, `fidelity:` is prose (`E990`/`E991`, `W990`–`W993`). A part used only to set up a test is `role: environment`; a part outside the product in a context diagram is `role: external`. Then `requirement-coverage` and `exec-coverage` report which requirements and which architecture elements have *executable* evidence, as opposed to test cases that only describe.

**Typed ports.** A port `typedBy:` a `PortDef` whose items are `ItemDef`s lets machine events and payloads be checked against the architecture's interface (`direction:` per item).

**Diagrams generated from the model.** A `Diagram` with `diagramKind:` derives its content (block definition, internal block, context, safety and traceability graphs). Narrow or style it with `include:` (kinds, domains, tags, features), `depth:`, `style:` (a `[diagram.style.<name>]` table in `.syscribe.toml`) and `layout:` hints; `flowKind:` on a port or connection colours power/signal/command flows. `syscribe diagram export --all --check` gates committed renders in CI.

**Feature parameters in text.** `{{Features::Group::Leaf.param}}` (or `{{FEAT-….param}}`) in a string, a body or a state-machine guard/assignment/duration is replaced per `Configuration` (`syscribe spec variability`); `--config <C>` on `compile`, `simulate`, `mutate` and `inject` picks the variant.

**Always look up before authoring**: `syscribe template StateDef`, `template PlantDef`, `template TestCase`, then `syscribe help simulate`.

---

## Part 10 — §12 Traceability Rules

### §12.1 — Link direction
Links always point **upstream**. The child holds `derivedFrom:`, the TestCase holds `verifies:`, architecture elements hold `satisfies:`. Never put backward links on a parent.

### §12.2 — Breakdown ADR required
Every Requirement with `derivedFrom:` **must also have `breakdownAdr:`** pointing to an `accepted` ADR (error E310). Create the ADR *before* the child requirements.

### §12.3 — Leaf assignment
Every leaf Requirement at `status: approved` or `implemented` should be assigned to at least one architecture element via `satisfies:` (warning W300 if none); several elements may jointly satisfy it (W301 is retired).

### §12.4 — No parent assignment
A Requirement from which others derive must **never** appear in any `satisfies:` list (error E312).

### §12.5 — Domain match
The `reqDomain:` of the leaf Requirement must match the `domain:` of the element that satisfies it, unless either is `system` (error E313).

### §12.6 — HW/SW independence
Do not use `supertype:` or `typedBy:` across the `hardware`/`software` boundary (error E315). Use `Allocation` elements for cross-domain binding.

### §12.7 — Integrity level propagation
Once a `SafetyGoal` carries `asilLevel:`, `silLevel:`, or `plLevel:`, every downstream element in the traceability chain must also carry the same field:

| Link | Error if field missing | Warning if lower without ADR |
|---|---|---|
| `derivedFromSafetyGoal:` → SafetyGoal | E841 | W808 |
| `derivedFrom:` → parent Requirement | E842 | W808 |
| `satisfies:` → Requirement | E843 | W808 |

A lower level (ASIL decomposition per ISO 26262-9) is valid only when `breakdownAdr:` references an `accepted` ADR documenting the decomposition rationale.

### §12.8 — Implementation trace, and design before code
A `Part`/`PartDef`/`Interface`/`InterfaceDef` names the code that realises it with `implementedBy:`; a `TestCase` names its test with `sourceFile:` (both resolved like `repo:crates/x/src/lib.rs`; `W023` for a missing local path). Write the design element or TestCase **before** the code it names: when you add a crate, module, script or test file, add (or extend) the element whose `implementedBy:` or `sourceFile:` names it — a path inside the unit or a directory above it counts. If `.syscribe.toml` has a `[traceCode]` table, `syscribe -m model/ trace-code` lists every code unit nothing names and fails (exit 2) on one that the trace-code baseline does not list or on a baseline entry that is now traced; never add a new path to the baseline to silence it unless a person agreed, and give a real reason instead of `TODO`. With `[traceCode] validate = true`, `validate` raises the same as `W326` (new untraced code) / `W327` (stale baseline entry).

### §12.10 — User-defined link types (`links:`)
Some projects declare their own relationships (`mitigates`, `conflictsWith`, `partiallySatisfies`, …) as `[linkTypes.<name>]` tables in `.syscribe.toml`. Elements hold instances under **one** field, `links:` — a map from a declared link-type name to a ref or list of refs (id or qname, resolved like `satisfies:`):

```yaml
links:
  mitigates: [REQ-BRK-002, REQ-BRK-003]
  partiallySatisfies: REQ-BRK-005
```

- **Link types are project-specific — you MUST discover them first.** Before writing any `links:` entry run `syscribe -m <root> link-types` (or call the MCP `link_types` tool), or read the **"Project link types"** section that `syscribe -m <root> --agent-instructions` appends when the model declares any. Each entry gives the description, inverse, source → target types, cardinality and any `extends`/`relax`.
- **MUST NOT invent an undeclared link type**, and never put a custom relationship at the top level (`W047`) or in `custom_fields:` (unresolved). If nothing fits, use the built-in field or ask for a type to be declared. An undeclared key is `E630`, and its message lists the declared types — pick from that list.
- **Direction (§12.1):** the element holding `links:` is the source; the ref is the target. Never write the `inverse` name in `links:` — it is computed. Use `follow <elem> <inverse>` to read the reverse side.
- **Respect the declaration:** source type in `sourceTypes` (`E633`), each target's type in `targetTypes` (`E634`), target count within `cardinality` (`E635` over; `W631` under the lower bound on a non-draft source), no cycles in an `acyclic` type (`E636`). Every ref must resolve (`E632`); the value must be a ref or list of refs (`E631`).
- **`extends` types are variants of a built-in link** (`satisfies`/`verifies`/`derivedFrom`/`refines`): every base rule applies except the codes in `relax`. A `partiallySatisfies` that relaxes `E313` does **not** make a plain `satisfies:` cross-domain assignment legal. With `coverage = false` the link earns no coverage credit, so the target still needs a real `satisfies:`/`verifies:`.
- Malformed `[linkTypes]` entries are `W630` and ignored — do not edit `.syscribe.toml` unless asked.

### §12.10a — Project element types (`[types]`)
Some projects declare their own element types (`Habit`, `Supplier`, `ChangeRequest`, …) as `[types.<Name>]` tables in `.syscribe.toml`. An element of one is an ordinary `.md` file with that `type:`:

<!-- syscribe-example: skip reason="needs the [types] and [linkTypes] of examples/life/model and its People/Goals elements; that model is validated by TC-TRS-USERTYPE-010" -->
```yaml
---
type: Habit
id: HAB-001            # only when the type declares an idPrefix: next-id HAB-<AREA>
name: Morning run
status: active         # one of the type's statuses
custom_fields:         # the type's declared fields, typed
  cadence: daily
  target: 30           # a number in the declared unit (min); "0.5 h" converts
links:
  keptBy: People::Ana  # only link types the declaration admits
---
```

- **Types are project-specific — you MUST discover them first.** Run `syscribe -m <root> types` (or call the MCP `element_types` tool), or read the **"Project element types"** section that `syscribe -m <root> --agent-instructions` appends; `syscribe -m <root> help <Type>` and `template <Type>` describe one. **Use only a listed type and never invent one** — an unknown `type:` is `E005`, and its message lists the declared types.
- Put the type's data under `custom_fields:` with the declared names and types (`E770` ill-typed, `E004` a required field missing, `W771` an undeclared key or a top-level field the type does not take). Change a value with `set <id> custom.<field>=<value>`, which checks it first.
- Use only the declared statuses (`E007`), the `links:` the declaration admits and the relationship fields in its `traceLinks` (`E771`). A declared type inherits no built-in rule: to make a stricter `Requirement`, apply a stereotype (`metadata:`) instead.
- A former type, field or status name is `W772`; `types migrate` rewrites it. Malformed `[types]` entries are `W770` and ignored — do not edit `.syscribe.toml` unless asked.

---

## Part 10b — Safety and Security Analysis Workflow

### HARA (ISO 26262 / IEC 61508)

**Authoring order:**
1. Create `HazardousEvent` elements — one per identified hazard/operating-situation combination.
2. Create `SafetyGoal` elements — each references one or more `HazardousEvent`s via `hazardousEvents:` and carries an integrity level.
3. Create `Requirement` elements with `derivedFromSafetyGoal:` — these inherit the integrity level (§12.7).
4. Create `TestCase` elements verifying those requirements.

**Key validation rules:**
- W800 — `HazardousEvent` not covered by any `SafetyGoal`
- W801 — `SafetyGoal` has no integrity level
- W806 — `SafetyGoal` has no `hazardousEvents:` (not grounded in HARA)
- E841 — `Requirement` missing integrity level when `SafetyGoal` has one

**Templates:** `syscribe -m model/ template HazardousEvent`, `template SafetyGoal`

### TARA (ISO/SAE 21434) — TARASheet (recommended)

Use a single `TARASheet` file. The parser explodes it into individual `DamageScenario`, `ThreatScenario`, `CybersecurityGoal`, and `SecurityControl` elements.

<!-- syscribe-example: skip reason="row fields elided with ...; the full sheet is in docs/model-guide/safety-analysis.md" -->
```yaml
type: TARASheet
id: TARA-SYS-001
name: "TARA — CAN bus"
status: draft
damageTable:
  - id: DS-SYS-001
    name: "..."
    damageSeverity: severe
    impactCategories: [safety]
threatTable:
  - id: TS-SYS-001
    ...
    damageScenarios: [DS-SYS-001]
goalTable:
  - id: CSG-SYS-001
    ...
    threatScenarios: [TS-SYS-001]
controlTable:
  - id: SC-SYS-001
    ...
    implementsGoals: [CSG-SYS-001]
```

**Template:** `syscribe -m model/ template TARASheet`

After the TARASheet is in place, create `Requirement` elements with `derivedFromCybersecurityGoal: CSG-SYS-001` and set `verificationMethod:`.

**Binding a SecurityControl to the architecture element that implements it** — an allocation from the control (source) to the element (target). `SC-*` controls live inside the TARA sheet's `controlTable:`, so use a standalone `Allocation` element (§12.9 form 2); never author `allocatedFrom:` on the architecture element (it is the derived reverse index):

```yaml
# In Allocations/SC-SYS-001-to-ECU.md
type: Allocation
name: SecureBootOnEcu
allocatedFrom: SC-SYS-001       # the security control
allocatedTo: Hardware::ECU      # the component that implements it
```

### FTA (Fault Tree Analysis)

**Directory layout:** `FaultTreeGate` and `FaultTreeEvent` must be nested **inside a subdirectory named after the FaultTree file** (W900 fires if flat):

```
Safety/FTA/
  FT-SYS-001.md               ← FaultTree
  FT-SYS-001/
    FTG-SYS-001.md            ← top gate
    FTE-SYS-001.md            ← basic event
```

```bash
syscribe -m model/ template FaultTree      > Safety/FTA/FT-SYS-001.md
mkdir -p Safety/FTA/FT-SYS-001
syscribe -m model/ template FaultTreeGate  > Safety/FTA/FT-SYS-001/FTG-SYS-001.md
syscribe -m model/ template FaultTreeEvent > Safety/FTA/FT-SYS-001/FTE-SYS-001.md
```

### FMEA

Use a single `FMEASheet` file with an `entries:` list. Each entry becomes a virtual `FMEAEntry` element at parse time.

**Template:** `syscribe -m model/ template FMEASheet`

---

## Part 11 — Change Request Patterns

### Pattern A — Add a new stakeholder goal
Top-level requirement, no `derivedFrom:`, no `breakdownAdr:`, no `reqDomain:` required. **Create:** one new `Requirement` file.

### Pattern B — Add derived requirements under an existing parent
**Create (in order):** 1) accepted ADR, 2) child Requirements with `derivedFrom:` and `breakdownAdr:`, 3) one TestCase per leaf.
**Update:** architecture elements — add new IDs to `satisfies:`.
**Check:** parent must NOT appear in any `satisfies:`; if it had a TestCase, set it `retired`.

### Pattern C — Decompose an existing leaf requirement
**Create (in order):** 1) accepted ADR, 2) child Requirements, 3) new TestCases for each leaf.
**Update:** remove former leaf ID from all `satisfies:` lists; retire its TestCase; add new leaf IDs to appropriate elements.

### Pattern D — Status progression

```
draft → review → approved → implemented → verified
```

| Transition | What else to check |
|---|---|
| `draft` → `review` | Normative text contains `shall`; `reqDomain:` set on leaf |
| `review` → `approved` | An active TestCase exists (W002) |
| `approved` → `implemented` | A satisfying element has this ID in `satisfies:` (W300) |
| `implemented` → `verified` | At least one `active` TestCase verifies it (W003) |

### Pattern E — Replace a requirement
**Create:** new `Requirement` with a new ID; new TestCase.
**Update:** old Requirement — leave the file, do not change the ID; update `satisfies:` in architecture elements; retire old TestCase.

### Pattern E2 — Amend an accepted ADR or approved Requirement
**Edit:** the decision/requirement text. **Record:** `syscribe -m model/ set <id> amendment.add kind=clarification|scope-change reason="…" [ref=<PI-X#Qn | RR-id>] --by <you>` — a `scope-change` needs the owner's answered question or ReviewRecord as `ref` (`W325`). Keep `status:` as it is. Links to it go suspect only through the text edit (`W090`), never through the amendment entry.

### Pattern E3 — Say that you asserted a trace link
When you add a `satisfies:`, `verifies:`, `derivedFrom:` or `refines:`, it is your judgement until a person reviews it. Record it on the same element, keyed by the target as written on the link: `linkProvenance: {REQ-X-001: {method: agent, by: <you>, date: <today>}}` (or run `link-review record`; for an element with no `.md` of its own — a plugin's, an annotated-source marker, a SysML v2 submodel element — it goes on its anchor `_index.md` as `elementLinkProvenance: {<element qname>: {<target>: {…}}}`, which `link-review record` writes for you). Never write `reviewedBy`, and never relabel your link `manual`. With `[traceability] require_reviewed_links = true` the link gives no coverage credit until a person runs `link-review accept`; leave that `W002`/`W300` standing and say so, rather than working around it.

### Pattern F — Supersede an ADR
**Create:** new ADR (`status: accepted`) with `supersedes: <old ADR>` (one reference or a list). **Deprecate:** old ADR (`status: superseded`; `W313` if you forget). The reverse `supersededBy` is computed and shown by `show`/`links`; `E320` unresolved/non-ADR target, `E321` cycle, `W314` a `breakdownAdr:` that still cites the superseded ADR. **Update:** any Requirement with `breakdownAdr:` pointing to the old ADR — update to the new one.

### Pattern H — Annotate an imported requirement
**Never edit** the file under the `importedFrom:` package. **Write the overlay through the CLI:** `syscribe -m model/ set <id> status=approved`, `set <id> derivedFrom.add <REQ-PARENT>`, `set <id> breakdownAdr=<ADR>`, `applies-when <id> --set <FEAT-X>`. **Satisfy/verify it** from your own elements as usual (`satisfies: [<id>]`, `verifies: [<id>]`). **After a re-import** that changed its text (`W570`): `overlay show <id>`, re-check the local fields, then `overlay accept <id>`. To bring an earlier import (plain `Requirement` files) under this scheme once: `import-reqif --adopt <package> --dry-run`, then without `--dry-run`.

### Pattern G — Add a new architecture element
**Create:** new PartDef/Part with correct `domain:` and `satisfies:`. **Check:** domain matches `reqDomain:` on satisfied requirements; add `Allocation` if it's software running on hardware.

---

## Part 12 — Validation Error Quick Reference

| Code | Cause | Fix |
|---|---|---|
| E004 | TestCase missing `id`, `name`, `status`, or `testLevel` | Add all four fields |
| E004 | Requirement missing `name` or `status` | Add both fields |
| E006 | `id` does not match the pattern for its type | Check regex: `REQ(-[A-Z0-9]{2,12})*-[0-9]{3,8}` |
| E007 | `status` value not in allowed enum | Check status table for each type |
| E008 | `testLevel` not `L1`–`L5` | Use exactly `L1`–`L5` |
| E009 | `silLevel` outside 1–4 | Use integer 1–4 |
| E010 | `asilLevel` not `A`–`D` | Use exactly `A`–`D` |
| E011 | TestCase body has no ` ```gherkin ` block | Add a gherkin fenced block |
| E012 | Requirement normative text is empty | Write the `shall` statement before any `##` heading |
| E013 | `verifies:` absent or empty on TestCase | Add at least one `REQ-*` ID |
| E014 | `Scenario Outline:` has no `Examples:` table | Add `Examples:` table |
| E015 | First gherkin block has no `Feature:` line | Start the block with `Feature: <name>` |
| E016 | Supertype cycle | Break the inheritance loop |
| E017 | DerivedFrom cycle | Break the requirement hierarchy loop |
| E018 | Subsets cycle | Break the subsetting loop |
| E101 | Duplicate `id` | Each `REQ-*`, `TC-*`, `ADR-*` must be globally unique — use `next-id` |
| E102 | `verifies:` ID does not resolve | Check the ID matches a Requirement file |
| E103 | `derivedFrom:` ID does not resolve | Check parent Requirement ID |
| E104 | `verifies:` target is not a native Requirement | Only point `verifies:` at `type: Requirement` |
| E105 | `derivedFrom:` target is not a native Requirement | Only point `derivedFrom:` at `type: Requirement` |
| E110 | `supertype:` does not resolve | Use the full qualified name from the model root (no root-package prefix), or a standard-library name such as `Parts::Part` |
| E111 | `typedBy:` (element or inline feature) does not resolve | Point it at an existing definition, or a library type such as `ScalarValues::Real` / `ISQ::MassValue` |
| E112 | `subsets:` does not resolve | Name an existing usage or inline feature (`Owner::feature`) |
| E113 | `redefines:` does not resolve, or names no feature the owner inherits | Name a feature the owner inherits (`Owner::feature`, or the bare feature name); check its spelling against the base — a feature never redefines itself |
| E114 | `satisfies:` does not resolve | Check the `REQ-*` ID matches a Requirement file |
| E300 | ADR `id` does not match `ADR-*` pattern | Fix the ID |
| E301 | ADR missing `id`, `name`, or `status` | Add all three fields |
| E302 | `reqDomain` not `system`/`hardware`/`software` | Use one of the three values |
| E303 | `domain` not `system`/`hardware`/`software` | Use one of the three values |
| E304 | ADR `status` not valid | Use `proposed`, `accepted`, `deprecated`, or `superseded` |
| E310 | `derivedFrom:` present but `breakdownAdr:` absent | Add `breakdownAdr:` |
| E311 | `breakdownAdr:` does not resolve or is not an ADR | Use the qualified name of an `ADR` element |
| E312 | Parent requirement in a `satisfies:` list | Only leaf requirements may be satisfied |
| E313 | Domain mismatch between element and requirement | Match `domain:` to `reqDomain:` |
| E314 | `isDeploymentPackage: true` with no `Allocation` | Add an Allocation to a hardware element |
| E315 | Cross-domain `supertype:` or `typedBy:` | Use Allocation for HW↔SW binding |
| E630 | `links:` key is not a declared link type | Use a type listed in the message / by `link-types`; never invent one |
| E631 | `links:` not a map, or a value not a ref / list of refs | `links: { <type>: <ref> }` or `<type>: [<ref>, …]` |
| E632 | `links:` ref does not resolve | `check-ref` the id or qname |
| E770 | A declared field's value is not of its declared type | Use the type, unit, values or range `help <Type>` shows |
| E771 | A link or relationship field the project type does not admit | Use one its declaration lists (`types`) |
| W092 | Body cites a missing item/question (`REQ-X#slug`, `REQ-X#5`, `PI-X#Q3`) or a requirement repeats an anchor | Fix the citation (`check-ref REQ-X#slug`) or add/rename the `{#slug}` anchor |
| W093 | A non-draft element cites a question that is still `open` | Answer the question (`set PI-X question.answer Q3 text=…`) or keep the element `draft` |
| W094 | An answered question is cited with "to confirm"-style wording | Rewrite the sentence to state the answer |
| E331 | A value reference `{{Elem.attr}}` does not resolve (unknown element or attribute, or no scalar value) | Pick an attribute from the list in the message; name the element by id or full qualified name |
| W095 | (opt-in `[references] copied_values`) A literal equals the current value of an attribute of a linked element | Replace the number with the suggested `{{Elem.attr}}` |
| W096 | A literal equals a previous value of an attribute of a linked element (a stale copy, from git history) | Replace it with the suggested `{{Elem.attr}}`, or update it |
| W333 | (opt-in `[references] knockout`) A cited value or bound parameter that no check notices when it changes (knockout screen) | Add a constraint, budget check, parameter constraint or scenario that reads it; or `knockout --config <C> --record` |
| W110 | Vague term in a requirement statement (`req-lint`; in validate with `[reqLint] validate`) | State the observable property, define the word as a `Term`, or waive with a reason |
| W111 | Escape or open-ended clause (`if possible`, `etc.`, `and/or`) | State the condition or list the cases |
| W112 | Placeholder (`TBD`, `to be confirmed`) | Complete the statement |
| W113 | `must`/`should` as the modal | Use `shall` |
| W115 | A bound with no unit | Add the unit, or use a value reference `{{Elem.attr}}` |
| W117 | A word a Term lists under `avoid:` | Use the preferred term the message names |
| W118 | A sentence's EARS class differs from `earsPattern:` | Reword it to the declared pattern, or change `earsPattern:` |
| W119 | Malformed `[reqLint]`/`lintWaivers:`, or a stale waiver | Fix the entry; drop a waiver that waives nothing |
| E130 | Malformed `Term` or `Glossary` entry | Give it a name and a definition; fix the field the message names |
| E131 | A word defined by two Terms | Keep one; make the other a synonym or drop it |
| E633 | Element type not in the link type's `sourceTypes` | Hold the link on a permitted source type (see `link-types`) |
| E634 | Target type not in the link type's `targetTypes` | Point at a permitted target type |
| E635 | More targets than the `cardinality` upper bound | Remove targets or split across elements |
| E636 | Cycle in an `acyclic` link type | Break the loop |
| W630 | Malformed `[linkTypes]` entry (ignored) or unknown key | Fix `.syscribe.toml` only if asked; report it |
| W631 | Non-draft source below the link type's lower cardinality bound | Add the required link(s) |
| E500–E503 | `allocatedFrom`/`allocatedTo` does not resolve | Use correct qualified names |
| E504 | `derive:` fields depend on each other in a cycle | Break the cycle (one field must not read itself, directly or via other derived fields) |
| E505 | `derive:` formula does not parse (or the block is not a mapping / a formula is not a string) | Fix the formula syntax |
| E506 | `derive:` formula's `elements["QName"]` names no element | Use an existing qualified name |
| E570 | An overlay's `overlays:` is missing or names nothing (e.g. a requirement pruned from the source) | Decide what happens to the local decisions; delete the overlay or point it at the right id |
| E572 | An overlay sets a source-owned field (`name`, `id`, `extRef`, …) | Remove it; change it in the source and re-import |
| E574 | A local field (`status`, `appliesWhen`, …) written into an imported base file | Move it to the overlay (`set` writes it there); never edit the base |
| W570 | Stale overlay: the imported text changed since `baseHash` | Re-review with `overlay show <id>`, then `overlay accept <id>` |
| E332 | Malformed `linkProvenance:` entry | Use `{method: manual\|agent\|imported\|inferred\|unknown, by, date}` keyed by the link target |
| W332 | An external check rejected this trace link | Correct or remove the link, or have a person run `link-review accept` |
| E841 | `derivedFromSafetyGoal` source has an `asilLevel`/`silLevel`; this element has neither | Add `asilLevel` or `silLevel` (`plLevel` does not satisfy the check) |
| E842 | `derivedFrom` parent has integrity level; this element has none | Add the same integrity level field |
| E843 | `satisfies` target has integrity level; this element has none | Add the same integrity level field |
| W006 | Both `silLevel` and `asilLevel` set on the same element (`plLevel` is not part of this check) | Use only one — they are incompatible standards |
| W806 | `SafetyGoal` has no `hazardousEvents:` | Add `hazardousEvents:` referencing the relevant `HE-*` IDs |
| W808 | Integrity level is lower than source but no `breakdownAdr:` | Add `breakdownAdr:` documenting the ASIL/SIL decomposition |
| E209 | `appliesWhen:` malformed or an operand is not a `FeatureDef` (also on a `features:`/connection entry) | Fix the expression; every operand must be a `FeatureDef` QName |
| E252 | Two same-name `features:` entries (one at least gated) are active in a stored `Configuration` | Make their `appliesWhen:` conditions exclusive |
| W252 | Two same-name `features:` entries, none gated (a plain duplicate) | Rename one, or gate them as exclusive alternatives |
| W253 | (`feature-check --deep`) some valid product has two active entries of an alternative group, or none | Make the conditions exclusive and exhaustive, or add an ungated default |
| E254 | A value bound to a parameter (`value: "{{Features::F.p}}"`) has a `unit:` other than the parameter's (both declare one) | Use the parameter's unit, or omit `unit:` |
| W015 | Requirement active in a `Configuration` with no covering in-config TestCase | Add a `TestCase` whose `appliesWhen:` holds in that config and `verifies:` the requirement (see Part 9b) |
| W016 | `Configuration` parsed no feature selections (e.g. used `selections:`) | Use a `features:` map of `<FeatureDef>: true/false` (run `template Configuration`) |
| E203–E206 / E222 | Bad `parameterBindings`: unselected feature / fixed param / out of range / not in enum / undeclared (or legacy-`::`) path | Bind only selected, configurable params with in-range, in-enum values keyed `<FeatureDef>.<param>` (dotted) |
| W017 | Selected feature's required parameter left unbound | Bind it in `parameterBindings:` or give the parameter a `default:` |
| E050 | Two selected features export the same `buildExports:` variable with conflicting values | Add a `buildOverrides:` entry on the `Configuration` to resolve the conflict |
| W050 | Selected feature contributes no build variable (catalogued, not currently emitted) | Add `buildExports:` or a parameter with `buildVar:` |

---

## Part 13 — Minimum Viable Model Skeleton (Mode A)

```
model/
  _index.md                    (Package)
  <System>/
    _index.md                  (Package)
    <TopLevel>.md              (PartDef, domain: system)
    Hardware/
      _index.md                (Package)
      <HWElement>.md           (PartDef, domain: hardware, satisfies: [REQ-*-HW-*])
    Software/
      _index.md                (Package)
      <SWElement>.md           (PartDef, domain: software, satisfies: [REQ-*-SW-*])
  Requirements/
    _index.md                  (Package)
    <ParentReq>.md             (Requirement, no derivedFrom, no reqDomain required)
    <LeafHWReq>.md             (Requirement, derivedFrom, breakdownAdr, reqDomain: hardware)
    <LeafSWReq>.md             (Requirement, derivedFrom, breakdownAdr, reqDomain: software)
  Decisions/
    _index.md                  (Package)
    <DecompADR>.md             (ADR, status: accepted — created before the child Requirements)
  Verification/
    _index.md                  (Package)
    <TC-for-HW-Req>.md         (TestCase, verifies: [REQ-*-HW-*], gherkin block)
    <TC-for-SW-Req>.md         (TestCase, verifies: [REQ-*-SW-*], gherkin block)
  Allocations/
    _index.md                  (Package)
    <SWtoHW>.md                (Allocation, allocatedFrom: SW element, allocatedTo: HW element)
```

---

## Part 14 — Final Checklist

### For every Requirement (new or updated)

- [ ] `id:` is globally unique (verified with `next-id`) and matches `^REQ(-[A-Z0-9]{2,12})*-[0-9]{3,8}$`
- [ ] `name:` and `status:` are present
- [ ] Normative body is non-empty and contains `shall`
- [ ] If `derivedFrom:` is set → `breakdownAdr:` is also set, pointing to an `accepted` ADR
- [ ] If it is a leaf at `approved`/`implemented` → at least one architecture element has it in `satisfies:`
- [ ] If it has children deriving from it → it does NOT appear in any `satisfies:` list
- [ ] `reqDomain:` matches `domain:` of the satisfying element (or one of them is `system`)

### For every TestCase (new or updated)

- [ ] `id:` is globally unique and matches `^TC(-[A-Z0-9]{2,12})*-[0-9]{3,8}$`
- [ ] `name:`, `status:`, `testLevel:` are present
- [ ] `verifies:` is non-empty and every ID resolves to a `type: Requirement` element (use `check-ref`)
- [ ] Body contains a ` ```gherkin ` block whose first line is `Feature:`
- [ ] Every `Scenario Outline:` has an `Examples:` table

### For every ADR (new or updated)

- [ ] `id:` is globally unique and matches `^ADR(-[A-Z0-9]{2,12})*-[0-9]{3,8}$`
- [ ] `name:` and `status:` are present
- [ ] `status: accepted` before any Requirement cites it in `breakdownAdr:`

### Cross-cutting (Mode B only)

- [ ] No new ID collides with existing ones — use `next-id <prefix>` to generate IDs
- [ ] Any requirement promoted to a parent has been removed from all `satisfies:` lists
- [ ] Any retired TestCase has `status: retired` — do not delete it
- [ ] Any superseded ADR has `status: superseded` — do not delete it
- [ ] All `breakdownAdr:` references on child requirements point to the current ADR
- [ ] No file under an `importedFrom:` package was edited or created — local fields went to the overlay via `set`/`applies-when`, and every `W570` overlay was re-reviewed and `overlay accept`ed

### For every SafetyGoal (new or updated)

- [ ] `id:` matches `^SG(-[A-Z0-9]{2,12})+-[0-9]{3,8}$`
- [ ] `hazardousEvents:` references at least one `HE-*` element (W806)
- [ ] One integrity level is set: `asilLevel:`, `silLevel:`, or `plLevel:` (W801 if none); never both `asilLevel:` and `silLevel:` (W006)

### For every safety/security Requirement

- [ ] If `derivedFromSafetyGoal:` is set → the same integrity level field is set on this element (E841)
- [ ] If `derivedFromCybersecurityGoal:` is set → `verificationMethod:` is also set (W807)
- [ ] If integrity level is lower than the source SafetyGoal/parent → `breakdownAdr:` is set (W808)
- [ ] Do not set both `silLevel:` and `asilLevel:` — use one standard per element (W006)

### Cross-references

- [ ] Every cross-reference verified with `check-ref <qname>` before writing the file
- [ ] Every directory referenced by a new file has an `_index.md`
- [ ] All qualified name cross-references use `::` and resolve to actual files
- [ ] No `supertype:` or `typedBy:` crosses the `hardware`/`software` domain boundary
- [ ] Every `links:` key is a type listed by `link-types` (no invented types), held on the source end

Now generate the output.
