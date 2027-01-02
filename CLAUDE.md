# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

- **Working directory**: `/home/sjames/playground/syscribe`
- **Rust crates**: `syscribe` (CLI binary), `syscribe-model` (library), `syscribe-server` (web server)

## Project Overview

This repository has two components:

1. **Syscribe Format** — a human- and LLM-friendly format for systems models that replicates the semantics of SysMLv2, using Markdown files with YAML frontmatter and directory hierarchy as structural elements of the model.
2. **Web Browser + Validator** — a Rust/Axum server that parses and serves the model with a browser-based UI, and a CLI validation tool.

Reference material: `temp/sysml2_spec.pdf` (SysMLv2 language spec) and `temp/formal-26-03-04.pdf`.

## Common Commands

```bash
# Build everything (produces syscribe and syscribe-server binaries)
cargo build --workspace

# Validate the demo model (prints Markdown report to stdout)
cargo run --package syscribe -- -m model/
# or after build: ./target/debug/syscribe -m model/

# Print the LLM model generation prompt
cargo run --package syscribe -- --agent-instructions

# Print the tool version (also -V, or `version`)
cargo run --package syscribe -- --version

# Start the web server
cargo run --package syscribe-server -- -m model/

# PlantUML companion diagrams
./target/debug/syscribe -m model/ plantuml               # generate all .puml companion files
./target/debug/syscribe -m model/ plantuml render        # render .puml → .svg (needs plantuml on PATH or PLANTUML_JAR set)
./target/debug/syscribe -m model/ plantuml render --jar /path/to/plantuml.jar
./target/debug/syscribe -m model/ plantuml render --dry-run   # preview which files would be rendered

# Executable evidence (GH #333/#344; see docs/model-guide/executable-evidence.md)
./target/debug/syscribe -m model_gti/ requirement-coverage --config CONF-GTI-US-M3-001   # verdict per requirement
./target/debug/syscribe -m model_gti/ exec-coverage --config CONF-GTI-US-M3-001          # modelled/exercised per element

# Variability / product-line commands (opt-in; see docs/model-guide/variability.md)
./target/debug/syscribe -m model/ matrix                 # Requirement × Configuration coverage grid
./target/debug/syscribe -m model/ feature-check          # holistic feature-model validation
./target/debug/syscribe -m model/ feature-check --deep   # SAT-backed: void/dead/core/false-optional, config validity, diagnoses
./target/debug/syscribe -m model/ configure CONF-X       # assisted configuration (forced/free features)
./target/debug/syscribe -m model/ validate --config CONF-X     # validate one projected variant
./target/debug/syscribe -m model/ validate --all-configs       # CI gate over every Configuration
./target/debug/syscribe -m model/ diff --config CONF-A --config CONF-B

# Multi-repository composition (opt-in; see docs/model-guide/multi-repo.md)
./target/debug/syscribe -m model/ repos list             # configured peer repos + on-disk/sync status
./target/debug/syscribe -m model/ repos status           # whether each pinned repo is at its ref (exit 2 on drift)
./target/debug/syscribe -m model/ repos sync --all       # git fetch + checkout <ref> for pinned repos
./target/debug/syscribe -m model/ validate --deny W511 --deny W512   # gate CI on ref drift / submodule gitlink

# Suspect links (opt-in content baselines; see docs/design/suspect-links.md)
./target/debug/syscribe -m model/ suspect list                       # suspect + unbaselined trace links
./target/debug/syscribe -m model/ suspect accept <src> <tgt>         # baseline one reviewed link
./target/debug/syscribe -m model/ suspect accept --all               # re-baseline every suspect link (review)
./target/debug/syscribe -m model/ suspect accept --all-unbaselined   # onboarding: baseline every un-baselined link
./target/debug/syscribe -m model/ validate --deny W090               # gate CI on suspect (stale) links

# User-defined link types (opt-in; see docs/model-guide/link-types.md)
./target/debug/syscribe -m model/ link-types                         # declared [linkTypes] vocabulary (--json)
./target/debug/syscribe -m model/ follow REQ-X mitigatedBy           # walk one link type (custom, inverse, or built-in)
./target/debug/syscribe -m model/ follow REQ-X derivedChildren --transitive --format dot

# Code no design element or TestCase names (opt-in [traceCode]; see syscribe help trace-code)
./target/debug/syscribe -m model/ trace-code                         # untraced code units vs the shrink-only baseline (exit 2 on new/stale)
./target/debug/syscribe -m model/ trace-code --write-baseline        # refresh model/trace-code-baseline.toml (reasons kept, new = TODO)
```

The feature-model SAT engine is `batsat` (vendored, MIT, pure Rust — `ADR-FM-002` in the tool-qualification model, `qual/ADRs/ADR-FM-002.md`); the in-tree clause IR + brute-force oracle live in `crates/syscribe-model/src/{solver,projection,feature_model}.rs`.

Single-file feature-model authoring (§9.6a, `REQ-TRS-FM-005`) is an additive alternative to the `FeatureDef`-per-file/directory layout: a `type: FeatureModel` sheet carries the whole tree as a **flat** `featureTree:` list, exploded by the walker (`crates/syscribe-model/src/walker.rs`'s `explode_feature_model_trees`) into ordinary `FeatureDef` `RawElement`s before validation — every downstream consumer sees the same kind of element either way, and the two forms may be mixed within one model. An entry's `name:` is a **dot-separated path relative to the sheet** (`Platform.CortexM`), not a single basic name; splitting on `.` and joining with `::` under the sheet's qname reproduces exactly the qname a directory layout would produce, and the synthesized element's own `name:` is rewritten to just the leaf segment. There is no nesting/recursion in the YAML shape — the list is flat, and an ancestor path prefix needs no entry of its own. An optional `crossTreeConstraints:` list on the same sheet keeps `requires:`/`excludes:` edges in one reviewable section instead of scattered across entries (inline `requires:`/`excludes:` still works too); `parameterConstraints:` (§9.7) is also accepted directly on a `FeatureModel` sheet, not only on a `Package`/`LibraryPackage`/`Namespace` `_index.md`. New codes: `E231` (entry has no `name:`/malformed path), `E232` (duplicate resolved qname), `E233` (`crossTreeConstraints:` malformed or its `feature:` doesn't resolve within the sheet), `W048` (`featureTree:`/`crossTreeConstraints:` on a non-`FeatureModel` type, or `parameterConstraints:` on a type that doesn't support it). `Configuration` needs no equivalent — already one file, addressing features purely by qname/id. `id:` on a `featureTree:` entry is optional (`REQ-TRS-FM-006`, unlike a plain per-file `FeatureDef`, where `E201` still requires one): omitted, it's derived from the entry's own dotted `name:` (segments uppercased, non-`[A-Z0-9]` stripped, joined `-`, prefixed `FEAT-` — `Platform.CortexM` → `FEAT-PLATFORM-CORTEXM`), assigned exactly as if hand-typed so `E006`/`E101` already cover a grammar-invalid or colliding derived id with no new code; an explicit `id:` always wins.

Multi-repo composition (§14) is config-driven: `[repos]` in `.syscribe.toml` + `repoImports:` on a package `_index.md`. The loader (`crates/syscribe-model/src/config.rs`) walks each peer, indexes qnames/stable-IDs, and precomputes git ref/gitlink state (`RefState`); the validator emits `E510`–`E515`/`W510`–`W512` only when `[repos]` is configured.

Hierarchical product-line composition (§14.7, `ADR-SYS-HPLE-001`) lets a `Configuration` consolidate other, already-configured `Configuration`s via an optional `subConfigurations:` field — reachable locally or, in the common case, through a `[repos]`-mounted lower-tier product-line repo, at any depth. Each entry must resolve to a real, internally-valid `Configuration` (`E516` dangling, `E517` wrong-type, `E518` not internally valid — for a peer entry this genuinely loads and validates that repo's model via `sub_configuration_findings` in `crates/syscribe-model/src/validator.rs`, not just an existence check). `parameterBindings:` is reused unchanged, resolving transitively through the subtree at any depth via `collect_reachable_feature_params`; a cross-tier binding must target a parameter the owning tier actually selects (`E519`, the cross-tier `E203`) and that no nearer tier already closed (`E523`); a still-open required parameter anywhere in the subtree is the opt-in, `--deny`-gateable `W513` (`open_parameter_findings`), never a hard error. A lower tier carries zero awareness of whoever consolidates it — `bindTo:` never crosses a `subConfigurations:` boundary. Worked example: `examples/hple-multitier/`.

Release baselines (`ADR-SYS-BASELINE-001`; `crates/syscribe-model/src/baseline.rs`) freeze a scope of the model into a git-anchored, content-hashed snapshot. `baseline create` seals a `frozenScope` (whole-model / package subtree / type·status·tag filters; `Baseline` elements excluded), writes a `type: Baseline` element (`BL-*`) under `model/Baselines/` and a lean JSON manifest under `<git-root>/baselines/` (both configurable via a `[baselines]` `element_dir`/`manifest_dir` table in `.syscribe.toml`), and captures the HEAD commit. Validation recomputes the aggregate vs the seal, status-graded: `released` drift `E520`, `approved` `W520`, `draft` silent, `superseded` skipped; seal↔manifest tamper `E521`, unresolved `supersedes` `E522`. `baseline verify`/`diff`/`list`/`show` round it out; a `frozenScope.config` clause freezes a projected PLE variant (drift re-projects); output locations are configurable via `[baselines]` in `.syscribe.toml`. The full-content seal reuses the suspect hashing via a shared `element_hash(elem, exclusions)`. MCP exposes read-only `baseline_list`/`baseline_diff`/`baseline_verify` (sealing is a CLI/CI action, not an MCP write tool).

Normalised result records (`REQ-TRS-RESREC-001`; `crates/syscribe-model/src/result_records.rs`) are the format for results that are not JUnit — system, integration and rig tests. `ingest-results --format records [--replace]` reads a JSON array of `{testCase, scenario?, verdict, rationale?, measurements?, provenance?}`: verdicts `pass|fail|flaky|blocked|not-run|inconclusive|ignored|waived` (`waived` needs a rationale, is shown `[waived]` and is never a pass), unit-checked measurements (a `pass` that violates its own limit is rejected), and provenance (build, `TestEnvironment` resolved at ingest, operator, RFC 3339 times, artefacts by `sha256:`/`blake3:` hash — referenced, never copied). Unknown fields and any malformed record are a hard error and nothing is written. The sidecar keeps `records` (latest per test, scenario, environment; an ingest supersedes only its own keys, `--replace` drops the rest) and `by_record`, the derived verdicts, kept apart from `by_scenario` so a session-log ingest cannot lose them; `scenario_here` takes the worse of the session-log, record and whole-TestCase (`"{tc}::*"`) verdicts. `REQ-TRS-RESJOIN-001` (`result_join.rs`): `testCase` is resolved as an id, then a qualified name, then an `extRef` (unique per model, `W028`) and stored under the canonical id; an ambiguous key or one naming a non-TestCase rejects the file, a key naming nothing goes to `unmatched` (listed by `results failures`; `--strict` rejects). Each record stores the `projection_hash` of its TestCase and of the requirements it verifies (report-supplied hashes are discarded) and `validate` raises `W091` when either changed afterwards (non-draft only, `--deny`-gateable); `trace` adds `[stale]`. `REQ-TRS-RESENV-001`: a record's `provenance.environment` (or `--environment` for those without) is the rig; `ResultsData::view_for_env` shows the results of one rig only (none from a retired or `calibrationStatus: expired` one) and `testcase_verdict_in_envs` requires every listed rig to pass. A `TestPlan` with `runsOn:` is judged that way (`plan_verdict`), as is a TestCase with its own `runsOn:` in `tc_verdict` (entries matched as written); a plan with no `runsOn:` takes the worst over all rigs; `W615` for an approved plan lists `<test> @ <rig> (FAILED|missing)`; `trace` appends `@ <rigs not passing>`. `REQ-TRS-RESPLUG-001` (`plugins/results.rs`): `[plugins.<alias>]` gains `kind` (absent/`foreign` = package ingestion, `results` = report conversion; a mismatch is `E552`, which also needs its entry in the derived-finding code table in `validator.rs`). `ingest-results --format plugin:<alias>` writes `{protocolVersion, alias, reportPath, modelRoot, run?, config?, environment?}` to the plugin's stdin and reads one `{records, diagnostics}` object; the records go through the same `parse_records`, join, environment resolution and hash-stripping as `--format records`, so a plugin cannot store more than the built-in format; any failure is `E553` and nothing is written. `--environment`/`--build-commit` fill provenance a record leaves empty and never override it. `plugins run <alias> --report <f> --dry-run` prints the raw envelope. Example: `examples/stdio-plugins/results-python/`. `REQ-TRS-RESROBOT-001` (`result_robot.rs`): `--format robot` (also detected by a `<robot>` root on an `.xml`) reads Robot 6/7 `output.xml` with quick-xml, depth-tracked so only a test's own `<status>` counts; a test joins a TestCase by a tag (id, qualified name or `extref:<value>`), becomes a scenario record when its name equals a `Scenario:` title, and tests of one (TestCase, scenario) fold to the worst verdict; FAIL under a failed parent suite setup is `blocked`; untagged tests become `robot:`-keyed records that the join reports as unmatched. Robot's zone-less times take `--utc-offset`; the adapter's records go through `result_records::validate_all` like any source. Fixtures are real Robot output (`crates/syscribe/tests/fixtures/robot/`). `REQ-TRS-RESCUKE-001` (`result_cucumber.rs`): `--format cucumber` (detected by shape on a `.json`) reads the classic `json` formatter of Cucumber JVM/JS/Ruby; the NDJSON message protocol is refused by name. A scenario is keyed by (feature, element id, line) so JS outline rows (same id, different line) and retry attempts (identical key) are told apart; a `background` element's steps and hooks apply to the scenarios after it, JS merges them into the scenario's steps and writes hooks as `Before`/`After` steps; the last attempt decides and a pass after a failure is `flaky`; a scenario with no steps of its own is `not-run`. Outline rows are `<title> [row N]` with the outline title carrying the worst. Fixtures are real Cucumber.js/Ruby output plus one hand-written JVM-shaped report (`crates/syscribe/tests/fixtures/cucumber/`). This completes the results plan (`RESREC`, `RESJOIN`, `RESENV`, `RESPLUG`, `RESROBOT`, `RESCUKE`). Worked example: `examples/results-records/`.

Suspect links (`ADR-SYS-SUSLINK-001`; `crates/syscribe-model/src/suspect.rs`) detect when a trace-link target changed since review. The source stores a `traceBaselines:` map (target id → `blake3:<hex>` of the target's normative projection — body + normative frontmatter, excluding editorial fields). Validation recomputes and compares; a mismatch is `W090`. Opt-in/additive: unbaselined links stay silent in `validate` and are surfaced only by `suspect list`. Baselines are captured/refreshed with `suspect accept` (single link or `--all` over the suspect set); `suspect accept --all-unbaselined` is the one-time onboarding switch that baselines every link with no baseline yet without ever overwriting an existing one. The MCP server exposes `suspect_list` (read) and the guarded `suspect_accept` (write, dry-run/delta/commit; clearing a link shows its W090 under `resolvedWarnings`).

Link provenance (GH #552, `ADR-SYS-LINKPROV-001`, `REQ-TRS-EVCODE-001..006`, spec §3.20; `crates/syscribe-model/src/link_provenance.rs`, CLI `crates/syscribe/src/linkreview.rs`) records how each trace link was asserted and who reviewed it, in a `linkProvenance:` map on the source element keyed by the target as authored: `{method: manual|agent|imported|inferred|unknown, by?, date?, note?, check?, reviewedBy?, reviewedAt?}`. A link is `rejected`, `unreviewed`, `unattributed`, `asserted` or `reviewed` (`Entry::state`). Entries alone change no coverage; `[traceability] require_reviewed_links = true` makes `W002`/`W003`/`W300`/`W305`/`W306`/the roll-up/`W310` ignore rejected and unreviewed links and name them (`link_provenance::uncredited`; `unattributed_links = "uncounted"` also drops links with no entry), while the reverse indices keep every link. An external `check` is never a review. Only a person reviews: `link-review accept --by <name> --as-human` (also baselines the target), and an agent's write that adds a review or drops/relabels an entry needing one is refused (`check_content` in the CLI's fsio content guard, `check_change` in MCP `guarded_write`; moves are exempt). `link-review list|record|export|ingest`; `ingest` refuses the whole file on a malformed or stale verdict (hashes = `suspect::projection_hash`). With the gate on, `set <x> satisfies.add` by an agent stamps `method: agent`. Codes `E332` malformed, `W330` no such link, `W331` a review that does not count, `W332` rejected and unreviewed. MCP `link_review_list` is read-only.

Amendment records (GH #454, `REQ-TRS-AMEND-001..004`; `crates/syscribe-model/src/amendments.rs`) let an `ADR` or a native `Requirement` carry `amendments:` — a list of `{date, by, reason, ref?, kind: clarification|scope-change}` recording each change made after acceptance/approval, so an accepted decision is amended rather than silently edited. `E330` covers a malformed list/entry or a `ref` that resolves to nothing (`ref` = question/item reference via `req_items`, element id/qname, or a commit checked via `commit_evidence::CommitCheck`); `amendments:` on any other type is `W047`. `W325`: a `scope-change` whose `ref` is not an owner reference — an answered question, a `ReviewRecord`, or a person's commit (`Syscribe-As: human`, or no `Syscribe-Actor` trailer and an author outside `[agents] actors`). `W324` (opt-in `[traceability] require_amendments = true`): an accepted ADR / approved-implemented-verified Requirement whose suspect projection changed since the commit that set that status (oldest of the newest unbroken guarded-status run in `git log --follow`, capped by `[agents] audit_limit`), uncommitted edits included, with no amendment dated on or after the latest change; nothing without git. `amendments` is excluded from the suspect projection, so an amendment alone never raises `W090`. `set <id> amendment.add kind=… reason=… [ref=…]` fills `date` (today) and `by` (`--by`); `show`/`export-html` render the history table.

Value references (GH #452, `REQ-TRS-ATTRREF-001..005`, spec §5.8; `crates/syscribe-model/src/value_refs.rs`) let a body state a design value as `{{Elem.attr}}` instead of copying the number — `Elem` an id, exact qname, or a unique basic name (`value_refs::resolve_element`; a shared one is `E331` listing the candidates; `refs Elem.attr` never falls back to fuzzy element search), `attr` an attribute with a single scalar: a `features:` entry's `value:`/`default:` (nested by dotted path), an `Attribute`/`AttributeDef` child, a tagged value `Stereotype.key` (defaults applied; bare `key` when unique), or a budget field (`value_refs::FIELD_ATTRS`). Read in the body outside code but inside ```` ```gherkin ````/`feature` fences (inline code stays literal); `show`, `export-html`, the web detail panel and MCP `get_element` (`docRendered`, additive) render `value unit`. It shares the `{{X.y}}` syntax with feature-parameter placeholders (`placeholders.rs`): a `FeatureDef` target, or an unresolved `::`/`FEAT-` path, stays a placeholder (`placeholders::findings` skips `value_refs::is_value_target` spans), and an unresolved lowercase bare name is template text. `E331` unresolvable reference (lists the attributes); `W095` (opt-in `[references] copied_values = true`, also advisory in `lint-docs`) a whole-token numeric literal (thousands separators read; values < 10 and years 1900–2100 ignored) equal to the current value of an attribute of an element the holder links to (`projection::outbound_refs` + `achieves`/`refines` + its own `{{}}` targets); `W096` (non-draft, needs git) a literal equal to a previous value, read per attribute file via `amendments::file_versions` (`git log --follow` + one `cat-file --batch`, capped by `[agents] audit_limit`, cached per file). `refs <Elem>.<attr> [--json]` lists uses, literal copies and stale copies.

Code trace (GH #451, `REQ-TRS-TRACECODE-001..004`, spec §12.8.1; `crates/syscribe-model/src/trace_code.rs`, CLI `crates/syscribe/src/tracecode.rs`) is the reverse of the §12.8 implementation trace: `syscribe trace-code` lists the code units under the `[traceCode]` roots of `.syscribe.toml` that no `implementedBy:` or `sourceFile:` names. `units` rules (`cargo-crate` = a dir with `Cargo.toml` `[package]`, `build-dir` = a dir with one of `build_files`, `file` filtered by `extensions`, each optionally `under` a subtree; units never nest) define a unit; entries resolve through `ValidateConfig::classify_source` exactly like `W023`, and a unit is traced when an entry is the unit, a path inside it, or a directory above it. The baseline (`[[untraced]]` `path`+`reason`, default `<model_root>/trace-code-baseline.toml`) only shrinks: exit 2 on a new untraced unit or a stale entry (traced/missing/not-a-unit), 1 on config errors (incl. no table), `--write-baseline` refreshes it through `fsio` (agent `protected_paths` apply). `[traceCode] validate = true` adds `W326`/`W327` to `validate`; a malformed entry is `W328`. `[repos]` peers with their own table are checked against their own elements (`ValidateConfig::paths_only`, no global installs); MCP `trace_code` is read-only. This repo dog-foods it: `model/.syscribe.toml` covers `crates` (cargo crates) and `editors` (build dirs) with `validate = true`; `model/trace-code-baseline.toml` is empty (`editors/vscode` is traced by `TC-TRS-LSP-040`).

User-defined link types (`ADR-SYS-LINKTYPE-001`; `REQ-TRS-LINKTYPE-000..012`; spec §12.10; `crates/syscribe-model/src/link_types.rs`) let a project declare relationships the format does not name (`mitigates`, `conflictsWith`, `partiallySatisfies`, …) as `[linkTypes.<name>]` tables in `.syscribe.toml` — keys `description`, `inverse`, `sourceTypes`, `targetTypes`, `cardinality` (`N`/`N..M`/`N..*`, default `0..*`), `acyclic`, `suspect` (default true), `extends`, `relax`, `coverage`, camelCase or snake_case — and author instances under one namespaced `links:` frontmatter map (`<type>: <ref | [refs]>`, resolved like `satisfies:`; the holder is the source per §12.1; never `W047`). Config-gated and purely additive, like `[ids.prefixes]`/`[users]`. A malformed entry is `W630` and ignored whole (an unknown key is `W630`, key ignored); use-site codes are `E630` undeclared type (the message lists the declared types, so a wrong guess self-corrects), `E631` malformed `links:`, `E632` unresolved target, `E633`/`E634` source/target type not permitted, `E635` over the upper cardinality bound, `E636` cycle (incl. self-link) in an `acyclic` type, and the draft-suppressed `W631` under the lower bound on an element of a `sourceTypes` type. `extends` ∈ `satisfies|verifies|derivedFrom|refines` makes a named variant that every base rule and reverse index treats as the base link, minus the codes in `relax` — whitelisted per base: `satisfies`→`E312`,`E313`; `verifies`→`E104`; `derivedFrom`→`E105`,`E310`,`W303` (`E310` only when every derivedFrom-like link on the requirement relaxes it); `refines`→`E316`; built-in fields themselves are never relaxed. `coverage = false` keeps the base checks but withholds instances from `satisfiedBy`/`verifiedBy`/`derivedChildren`/`refinedBy`. `follow <elem> <link> [--reverse] [--transitive] [--depth N] [--format text|json|dot]` walks a custom type, its `inverse`, or a built-in link/reverse name; `link-types [--json]` lists the vocabulary; `links`/`refs`/`impact --kinds`/`trace`/`show` include custom links; MCP exposes read-only `link_types` and `follow`. Custom links take part in suspect detection (`traceBaselines:`/`W090`) unless `suspect = false`. For LLM discovery, the authoring prompt tells the agent to run `link-types` and never invent a type, and `syscribe -m <root> --agent-instructions` appends a "Project link types" section. Worked example: `examples/link-types/`.

Native `PlanningItem` (`ADR-SYS-PLANITEM-001`; `PI-*`, `type: PlanningItem`) is the model's own representation of the day-to-day work of getting from `Requirement` to satisfied/verified — a durable, versioned analogue of a Jira epic/story/task or GitHub issue hierarchy, structurally part of the traceability graph rather than living in an external tracker. Strict single-parent tree (`parent:`, at most one — not a DAG, with cycle detection `E712`); a top-level item (no `parent:`) must set `achieves:` (one or more `Requirement`s, `E713`/`E714`/`E715` — deliberately not `satisfies:`, which stays scoped to architecture semantics). `status`/`itemType` reuse GitHub's own vocabulary verbatim (`E708`/`E709`). `evidence:` is duck-typed `ref:`/`path:` entries with a per-entry waiving `rationale:`; a leaf item (no children) claiming `status: done` needs at least one non-waived, resolving entry or it's `E719` (harder than the analogous `Requirement` rule `W300`, a warning — claiming done with no proof is a correctness defect). `blockedBy:` (`REQ-TRS-PLANITEM-007`, an ADR addendum) names one or more elements it's waiting on — permissively resolved like `evidence.ref:`, not restricted to `PlanningItem` — with dangling (`E720`) and cycle (`E721`) checks, plus `W308` if it's non-empty while `status` isn't `blocked` (likely stale); graded the opposite way from `evidence:`/`E719` — `status: blocked` with no `blockedBy:` raises nothing, since being blocked needs no proof. `assignedTo:` (`REQ-TRS-PLANITEM-008`, an ADR addendum) names a single Unix-style username (`^[a-z_][a-z0-9_-]{0,31}$`, always checked — `E723`), optionally checked against a `[users]` roster (`<username> = "<display name>"`) in `.syscribe.toml` when non-empty (`E722`; a malformed roster key is `W309`, mirroring `[ids.prefixes]`/`W046`); `show` prints the resolved display name. A `done` `PlanningItem`'s `achieves:` Requirement is checked against the exact bar `W002`/`W305` already apply to it directly (active TestCase for a leaf, active integration-level L3/L4/L5 TestCase for a parent) — `W310` (`REQ-TRS-PLANITEM-010`), scoped to the specific PlanningItem rather than the model at large, and never a duplicate of the Requirement-level W002/W305 finding (different code, different file). `claimedBy:`/`claimedAt:` (an ADR addendum, issue #115) are advisory ownership markers for concurrent multi-agent work — a coordination signal, not a filesystem lock — set/cleared by the two dedicated commands `syscribe claim <PI-id> --by <agent-id>` (refuses on an already-`done` item, or one claimed by a *different* claimant; same-claimant re-claim allowed, refreshes `claimedAt:`) and `syscribe release <PI-id>` (clears both regardless of `status:`); `claimedBy` surfaces in `show`/`list PlanningItem --json`. `W311` fires once per pair of "active" PlanningItems (`status: in_progress` or a non-empty `claimedBy:`) that overlap by a shared `achieves:` Requirement or an `evidence[].path`. Every other field is still queried via `list`/`show`/`ls`/`find`, written via the generic MCP `create_element`/`update_element`/etc. tools for free — no dedicated CLI subcommand or MCP tool for those. This repo's own `model/Planning/` uses it to track its own feature work (first real, non-`examples/` use); see `examples/planning-item/` for the dedicated worked example.

Foreign-format ingestion via stdio-subprocess plugins (`ADR-SYS-PLUGIN-002`; `crates/syscribe-model/src/plugins/`) lets a package `_index.md` declare `foreignFormat: <alias>`, handing its whole directory subtree to an external process named by `[plugins.<alias>]` in `.syscribe.toml` — any language, no embedded-runtime toolchain, unlike the never-shipped sandboxed-WASM design it supersedes (`ADR-SYS-PLUGIN-001`, designed but parked on an unmerged branch). Syscribe spawns the process, writes one JSON request (`packageDir`/`modelRoot`, always absolute) to its stdin, and reads one `{elements, diagnostics}` JSON envelope from stdout; elements merge into the graph the same way the FMEA/TARA row-explosion passes do, replacing the package's native content entirely. No sandbox — a plugin is a plain OS subprocess with full access, the same trust level already accepted for `[plantuml] jar`/the `[remote]` `sh -c` hook; `timeout_ms` (wall-clock kill) is the only enforced safety net. New codes `E550`/`E551`/`W550`–`W553`, plus the origin-agnostic `E108` (duplicate qualified name, any origin — a latent `Resolver` gap this feature surfaced and closed). A plugin-emitted element carries the same cross-reference fields a hand-authored one does; `satisfies:`/`derivedFrom:`/`allocatedTo:`/`typedBy:`/`supertype:` already resolved bidirectionally with the native model with zero extra work (never origin-gated), but `verifies:`'s `E104` target-legality check needed the same widening `REQ-TRS-SYSMLV2-004` gave native SysMLv2 ingestion — a native `TestCase` can now `verifies:` a plugin-synthesized element of a fixed requirement/architecture-shaped kind (`PartDef`/`Part`, `AttributeDef`/`Attribute`, `PortDef`/`Port`, `ConnectionDef`/`Connection`, `InterfaceDef`/`Interface`, `ItemDef`/`Item`, `Allocation`, `RequirementDef`/`Requirement`), tracked via `crate::plugins::synthesized_qnames`, never a hand-authored element of the same kind outside a `foreignFormat:` package. `syscribe plugins run <alias> --dry-run` invokes one plugin live and prints its raw envelope, no merge/no validation. See `docs/model-guide/stdio-plugins.md` and `examples/stdio-plugins/toy-python/` for the full protocol and a worked example.

Annotated-source ingestion (`ADR-SYS-ANNOTATE-001`; `crates/syscribe-model/src/annotations.rs`) is the in-process counterpart to stdio plugins, for ordinary source code rather than a genuinely custom notation: a package `_index.md` declares `annotationFormat: <label>` plus inline `marker:` (a regex)/`include:`/`exclude:` (globs) — no `.syscribe.toml` indirection, since these carry no operator-trust decision worth centralizing. Syscribe scans every matched file for comment blocks starting with `marker:`; contiguous comment lines sharing the marker's own comment-prefix fold into one block (stopping at another marker, so adjacent markers never merge), and the block is parsed with the exact same `RawFrontmatter` schema every native `.md` file's frontmatter uses — no second grammar. `doc:` is the one exception: not a `RawFrontmatter` field, extracted before deserialization and becomes the element's doc body (left in place it would land in the `extra` catch-all and spuriously raise `W047`). Identity (`id:` if present, else `name:`) is mandatory and explicit, never derived from file/line (which drift on unrelated edits); `implementedBy:` auto-fills from the marker's own source location when unset (`W563`), closing §12.8's trace leg for free. Same full-subtree-takeover and merge posture as `foreignFormat:`, mutually exclusive with it and with `sysmlSubmodel:` on the same package (`W562`). New codes `E560`/`E561`/`W560`–`W563`; `verifies:`'s `E104` widening extended a third time via `crate::annotations::synthesized_qnames` (`Resolver::is_verify_target` now takes three independent provenance sets). `syscribe annotations scan <qname-or-label> --dry-run` scans one package in isolation, no merge/no validation. See `docs/model-guide/annotated-source.md` and `examples/annotated-source/c-firmware/` for the full contract and a worked example.

---

## Part 1 — Syscribe Format

### Core Idea

Each model element is a `.md` file. The **directory path** encodes namespace/ownership (analogous to SysMLv2 package nesting). YAML frontmatter declares the element's type and metadata; the Markdown body is the documentation (`doc` annotation in SysML terms).

### Element Mapping

| SysMLv2 construct | Syscribe representation |
|---|---|
| `package` | Directory (with optional `_index.md` carrying frontmatter) |
| `part def` / `item def` | `.md` file, `type: PartDef` / `ItemDef` |
| `part` / `item` | `.md` file, `type: Part` / `Item` |
| `port def` / `port` | `.md` file, `type: PortDef` / `Port` |
| `connection def` / `connect` | `.md` file, `type: ConnectionDef` / `Connection` |
| `attribute def` / `attribute` | YAML key inside parent's frontmatter (for simple scalars) or own `.md` file |
| `action def` / `action` | `.md` file, `type: ActionDef` / `Action` |
| `requirement def` / `require` | `.md` file, `type: RequirementDef` / `Requirement` |
| `interface def` / `interface` | `.md` file, `type: InterfaceDef` / `Interface` |
| — (native Requirement) | `.md` file, `type: Requirement` — dedicated handler, REQ-* id |
| — (native TestCase) | `.md` file, `type: TestCase` — dedicated handler, TC-* id |
| — (native TestPlan) | `.md` file, `type: TestPlan` — dedicated handler, TP-* id; groups TestCases by configuration/scope |
| — (Architecture Decision Record) | `.md` file, `type: ADR` — dedicated handler, ADR-* id |
| — (native PlanningItem) | `.md` file, `type: PlanningItem` — dedicated handler, PI-* id; single-parent work-item tree tracking a `Requirement`'s `achieves:`, no dedicated CLI subcommand |
| `allocation` | `.md` file, `type: Allocation` |
| `view def` / `view` | `.md` file, `type: ViewDef` / `View` |

### Frontmatter Schema (common fields)

```yaml
---
id: <qualified-name>          # auto-derived from path if omitted
type: <SysML element type>    # required
name: <display name>          # defaults to filename stem
extRef: <string or list>      # external reference(s) (e.g. DNG:4521)
supertype: <qualified-name>   # specialization (':>')
subsets: [<qualified-name>]   # subsetting ('::>')
redefines: <qualified-name>   # redefinition
multiplicity: "1"             # default 1
isAbstract: false
features:                     # inline attribute / port declarations
  - name: mass
    type: ScalarValues::Real
    unit: kg
connections:                  # for Part files — bind ports
  - from: subpartA::outPort
    to: subpartB::inPort
---
```

### Directory / Namespace Convention

```
model/
  _index.md              # root package metadata
  VehicleSystem/
    _index.md            # VehicleSystem package
    Chassis.md           # part def Chassis
    Powertrain/
      _index.md
      Engine.md
      Transmission.md
  Requirements/
    SafetyReqs.md
```

A file at `model/VehicleSystem/Powertrain/Engine.md` has qualified name `VehicleSystem::Powertrain::Engine`.

### Cross-references

Use qualified names (`::`-separated) to reference elements in other files. The parser resolves them relative to the model root.

```yaml
supertype: VehicleSystem::Chassis
subsets: [Interfaces::PowerInterface]
```

### Name Scheme

Element **identity segments** (the file/directory stem, which becomes the last qualified-name segment for name-identified types) follow the SysMLv2 **basic-name** grammar: `^[A-Za-z_][A-Za-z0-9_]*$` — letters, digits and `_`, not starting with a digit. **No hyphens or spaces** (a hyphen is the subtraction operator in `appliesWhen`/`parameterConstraints` expressions, so a hyphenated name cannot be referenced there). A non-basic identity segment raises warning `W042`; rename using `_` or CamelCase (`Anti-Lock` → `Anti_Lock`/`AntiLock`). Stable ids (below) are exempt — they legitimately contain `-`. For **id-identified types** the identity segment is the `id`, so `W042` governs the `id`, **not** the free-text `name` (which may contain spaces and punctuation).

### Label field: `name` is the single universal label

Every element type — `Requirement`, `TestCase`, `ADR`, `PartDef`, `Package`, `FeatureDef`, the safety/security types, **everything** — uses **`name`** as its one human-readable label (SysMLv2 `declaredName`). There is no longer a per-identity-class split.

- **`name`** is the label on all types. It is **optional in general** but **required** on every type that previously required a label (the native and safety/security id-identified types — see "ID Scheme" below). For id-identified types `name` is **free prose** (spaces and punctuation allowed; `W042` does **not** apply). For name-identified types `name` is **both** the label **and** the identity segment, so the basic-name grammar (`W042`) applies to it.
- **`id`** (the stable shortName) remains the **identity** of the id-identified types — files stay `<id>.md` and cross-references (`verifies:`, `derivedFrom:`, …) resolve by id. The `id` axis and the `name` (label) axis are independent.
- **`title` is removed.** It is no longer a recognized label field on any element. Declaring `title:` on **any** element raises error **`E025`** ("the `title` field is removed — rename it to `name`"), type-independently. Error **`E024`** (formerly: `name` on an id-identified type) is **retired** — `name` is now the correct, required label on those types, so a `Requirement` carrying `id` + `name` validates clean.

`FeatureDef` is name-identified (its `name` is its label *and* qualified-name segment) and **also** carries a **mandatory** stable `id` (`FEAT-*`, its shortName; a feature with no `id` is error `E201`). Under the unified rule it carries `name` (label) + `id` (shortName) and no `title`.

### ID Scheme

SysML elements (`PartDef`, `Port`, etc.) use `id` auto-derived from the file path if omitted. `Requirement` and `TestCase` carry a **stable opaque identifier** that must be explicitly set and never changes.

**Requirement ID pattern** — `^REQ(-[A-Z0-9]{2,12})*-[0-9]{3,8}$`
- Prefix `REQ`, zero or more uppercase-alphanumeric category segments (2–12 chars each, optional), 3–8 digit numeric suffix (default cap 8; configurable via `[ids] max_digits`, minimum 3). A bare `REQ-<digits>` with no category segment is valid.
- Examples: `REQ-001`, `REQ-SCHED-001`, `REQ-SCHED-BITMAP-001`, `REQ-PORT-CTX-001`

**TestCase ID pattern** — `^TC(-[A-Z0-9]{2,12})*-[0-9]{3,8}$`
- Same segment rules, prefix `TC`. Test level is not encoded in the ID (lives in `testLevel:`).
- Examples: `TC-001`, `TC-SCHED-BITMAP-001`, `TC-SYNC-SEM-002`

**ADR ID pattern** — `^ADR(-[A-Z0-9]{2,12})*-[0-9]{3,8}$`
- Same segment rules, prefix `ADR`. Statuses: `proposed | accepted | deprecated | superseded`.
- Examples: `ADR-001`, `ADR-SYS-001`, `ADR-SW-SCHED-001`

**FeatureDef ID pattern** — `^FEAT(-[A-Z0-9]{2,12})+$`
- Prefix `FEAT`, **mandatory** on every `FeatureDef` (a feature with no `id` is `E201`). Unlike other stable ids, a feature id **need not** end in a number — `FEAT-ABS` and `FEAT-ABS-001` are both valid. The feature stays name-identified (label/qname = `name`); the id is a stable reference usable in `appliesWhen:` and `Configuration` `features:` keys interchangeably with the qname.

`Configuration` (`CONF-*`, pattern `^CONF(-[A-Z0-9]{2,12})+$`) is id-identified: its identity is its `id`, files are `<id>.md`, and its label is a free-prose `name`. Like `FEAT-*`/`BL-*`, a `CONF-*` id need not end in a number (`CONF-GTI-US-M3`; REQ-TRS-ID-008).
- Examples: `FEAT-ABS`, `FEAT-QUADROTOR`, `FEAT-DATALINK-LORA`, `FEAT-CAM-4K`, `FEAT-ABS-001`

**Baseline ID pattern** — `^BL(-[A-Z0-9]{2,12})+$`
- Prefix `BL`, id-identified (`type: Baseline`; release snapshots, `ADR-SYS-BASELINE-001`). Like `FeatureDef`, a baseline id **need not** end in a number, so a release-style id such as `BL-2026-07` is valid. The `id` is the model identity and is **distinct** from the version-control tag string carried in `gitTag:` (e.g. `gitTag: REL-2026-07`). Files live under `model/Baselines/`.
- Examples: `BL-2026-07`, `BL-QUARTERLY-001`, `BL-SAFETY-REL-03`

**PlanningItem ID pattern** — `^PI(-[A-Z0-9]{2,12})*-[0-9]{3,8}$`
- Same segment rules as `Requirement`/`TestCase`/`ADR`, prefix `PI`. `type: PlanningItem`, native work-item tracking (`ADR-SYS-PLANITEM-001`) — see below.
- Examples: `PI-001`, `PI-HPLE-001`, `PI-RTH-IMPL-SW-002`

Both the `id` field and the qualified name (path-derived) are valid cross-reference targets in `verifies:` and `derivedFrom:`.

**Configurable additional prefixes** — every id-identified type accepts its built-in prefix (`REQ`, `TC`, `ADR`, … `FEAT`); a project may declare **extra** prefixes per type in the `[ids.prefixes]` table of `.syscribe.toml`, keyed by element-type name. They are **additive** (the built-in always stays valid) and **pure identity** (they affect only id validation/resolution). Each prefix must match `^[A-Z][A-Z0-9]{1,11}$`; a malformed or unknown-type entry raises warning `W046` and is ignored. Example: `[ids.prefixes]` with `Requirement = ["STK", "SYS"]` makes `STK-SCHED-001` and `SYS-SCHED-001` valid `Requirement` ids alongside `REQ-SCHED-001`. (REQ-TRS-ID-007.)

---

## Part 1B — Native Requirement and TestCase Elements

The native `Requirement` and `TestCase` types are first-class elements for safety-critical engineering. Full specifications are in `spec/markdown-sysml-format.md` (the canonical format spec):

- **§8.11.6** — Native `Requirement`: stable `REQ-*` IDs, lifecycle status, SIL/ASIL fields, normative body text.
- **§8.12.5** — Native `TestCase`: stable `TC-*` IDs, `testLevel` (L1–L5), Gherkin scenario blocks, `testFunctions` cross-reference.
- **§11.10** — ID-based cross-reference resolution for `verifies:` and `derivedFrom:`.
- **§11.11** — Computed reverse indices (`verifiedBy`, `derivedChildren`) and coverage checks.
- **§11.12** — Validation rule reference: tabulates the core codes and names, per code range, the section that specifies every other family.
- **Validation-code catalogue** — the complete one-row-per-code list is `prompts/spec/validation.md` (printed by `syscribe spec validation`, returned by MCP `explain_finding`); `docs/validation/rules.md` groups the same codes with context. Tests (`catalogue_tests` in `crates/syscribe/src/mcp/mod.rs`, `crates/syscribe/tests/validation_docs_catalogue.rs`) fail if an emitted code is missing from either, or if a row's stated severity contradicts its `E`/`W`/`I` prefix. When adding a code, add it to both files.

---

## Part 1C — Traceability Rules (§12)

Seven enforced traceability rules govern how model elements relate to each other:

1. **OSLC link direction (§12.1)** — Links always point upstream: the derived/verifying/satisfying artifact holds the reference, not the artifact it traces to.
2. **Requirement breakdown needs an ADR (§12.2)** — Every `Requirement` with `derivedFrom:` must set `breakdownAdr:` to an `accepted` ADR (`type: ADR`, `ADR-*` id). Error `E310` if absent; warning `W303` if the ADR is still `proposed` while the requirement is `approved` or later.
3. **Leaf-level assignment (§12.3)** — Requirements are broken down until each leaf can be assigned to the architecture that fulfils it; a leaf may be satisfied by several elements (`W301` retired, GH #121) and leaf/parent depends only on `derivedFrom`. Leaf requirements with `status: approved` or `implemented` and no satisfying element trigger warning `W300`.
4. **No parent assignment (§12.4)** — A requirement with `derivedChildren` must not appear in any `satisfies:` list. Error `E312`.
5. **Domain classification (§12.5)** — Requirements carry `reqDomain: system | hardware | software`; architecture elements carry `domain: system | hardware | software`. A leaf requirement must be satisfied only by an element whose domain matches its `reqDomain` (unless either is `system`). Error `E313` on mismatch.
6. **HW/SW independence (§12.6)** — Elements with `domain: software` and `domain: hardware` must not share `supertype:` or `typedBy:` links (error `E315`). Cross-domain integration uses explicit `Allocation` elements. A `Part`/`PartDef` with `isDeploymentPackage: true` must be allocated to at least one `hardware` element in any §12.9 form — an `Allocation` element, `allocatedTo:` on the part, or a legacy `allocatedFrom:` on the target (error `E314`).
7. **Implementation trace (§12.8)** — A `Part`/`PartDef`/`Interface`/`InterfaceDef` may declare `implementedBy:` (string or list) linking it to the source artifact(s) that realise it, closing the V-model leg `Requirement ─satisfies→ Architecture ─implementedBy→ Code ─verifies→ Test`. Paths resolve like a TestCase's `sourceFile`. A missing local path on a non-`draft` element triggers warning `W023` (opt-in, draft-suppressed, gate with `--deny W023`); remote URIs and package-registry references (`crates.io:…@…`, `npm:…`, …) are accepted as external.

---

## Part 2 — Web Service Architecture

### Stack

- **Backend**: Rust (`syscribe-server`) — Axum parses the model directory tree, builds an in-memory graph, exposes REST + WebSocket endpoints, and serves HTML via Askama templates.
- **Frontend**: Askama templates (server-side HTML rendering) + HTMX for dynamic interactions. No JavaScript framework.
- **Diagrams**: one Diagram IR in `syscribe-model::vis`; the sprotty client renders; Mermaid client-side; non-Mermaid diagrams open in an editable sprotty client (`crates/syscribe-server/frontend/`, esbuild-bundled). All JS is vendored under `static/` (no CDN). The Cytoscape `/canvas` + `/api/graph` explorer was retired in v0.33.0.
- **Live reload**: `notify` crate watches the model directory; changes are pushed to connected clients over WebSocket.

### Crate layout

| Crate | Path | Role |
|---|---|---|
| `syscribe-model` | `crates/syscribe-model/` | Parser, validator, graph builder, renderer, resolver |
| `syscribe-server` | `crates/syscribe-server/` | Axum routes, Askama templates, WebSocket watch mode |

### API Endpoints

| Method | Path | Description |
|---|---|---|
| `GET` | `/api/elements` | List all elements (optional `?type=` filter) |
| `POST` | `/api/elements` | Create an element (guarded write) |
| `GET` | `/api/elements/<qname>` | Single element JSON |
| `PUT` | `/api/elements/<qname>` | Update frontmatter fields / body (guarded write) |
| `DELETE` | `/api/elements/<qname>` | Delete an element (guarded write; referrer-blocked unless `?force=true`) |
| `GET` | `/api/children?of=<qname>` | Direct children |
| `GET` | `/api/connections?of=<qname>` | Connection frontmatter |
| `POST` / `DELETE` | `/api/connections` | Add / remove a `connections:` entry (`qname` in the body; guarded write) |
| `GET` | `/api/diagrams/model/<qname>` | `Diagram` element as a sprotty graph model |
| `PATCH` | `/api/diagrams/layout/<qname>` | Persist pins (`{x, y, w?, h?}` per shape id; `null` removes a pin) (guarded write) |
| `DELETE` | `/api/diagrams/layout/<qname>` | Remove every pin (drops the `layout:` key) (guarded write) |
| `PUT` | `/api/diagrams/svg/<qname>` | Save a companion SVG (`{ "svg": "…" }`) to `svgFile:`, setting `svgMode: companion` and the body `<img>` when absent (guarded write) |
| `POST` | `/api/diagrams/shapes/<qname>` | Add an existing element to a manifest diagram as a shape (unpinned unless `x`/`y` are given; refused for a derived diagram; guarded write) |
| `GET` | `/api/validation` | Validation findings JSON |
| `GET` | `/api/req-graph`, `/api/req-graph/overview`, `/api/req-graph/search` | Requirements Explorer data: typed traceability neighbourhood, overview counts and element search (see docs/browser/index.md) |
| `WS` | `/ws` | Live model-change events |

### UI Routes

| Path | Description |
|---|---|
| `GET /` | Root — model tree browser |
| `GET /ui/tree?parent=<qname>` | HTMX — tree items for a namespace |
| `GET /ui/detail/<qname>` | HTMX — element detail panel |
| `GET /ui/diagram/<qname>` | HTMX — diagram panel (SVG or Mermaid) |

---

## Development Notes

- The `temp/` directory contains reference PDFs only — not tracked by git.
- `site/` is MkDocs build output — not tracked by git.
- Package membership is generated from the directory (`ADR-SYS-PKG-001`, GH #120): `show <package>`, the web UI detail panel and `export-html` list a package's direct members. Keep `_index.md` prose to purpose/scope — never enumerate members there; `lint-docs` flags that as advisory `W103`.
- Qualified name resolution handles circular references gracefully (reports, does not panic).
- The Syscribe format is the source of truth. The web service's write routes (`POST`/`PUT`/`DELETE`/`PATCH` above) all go through the shared guarded-write engine (`syscribe_model::mutate`, the same one the MCP write tools use) — candidate copy, re-validation, referential-integrity commit gate — never raw disk writes.
- The LLM generation prompt lives at `prompts/create-model.md` and is embedded in the validator binary via `include_str!` — edit the `.md` file, not the Rust source.
- `crates/syscribe-model/vendor/elkjs/elk.bundled.js` (EPL-2.0, with `LICENSE.md` and `VERSION`) is the browser's `elkjs` bundle vendored verbatim and embedded via `include_str!` for in-process layout (`vis::layout`, QuickJS); `tests/vis_elk_vendor.rs` fails if `VERSION` drifts from the `elkjs` pin in `crates/syscribe-server/frontend/package-lock.json` — re-copy `node_modules/elkjs/lib/elk.bundled.js` and bump `VERSION` together.

## LLM Workflow

The project is designed for LLM-assisted model authoring. The prompt at `prompts/create-model.md` gives an LLM everything it needs to produce valid Syscribe models. See `docs/model-guide/llm-workflow.md` for the full workflow.

<!-- syscribe:agent-guide -->
<!-- Generated by `syscribe agent-guide` from the model and .syscribe.toml. Edit those, then regenerate; do not edit this block. -->

## Syscribe model guide (`model/`)

Discover with `syscribe help <Type>`, `syscribe help --search <keyword>`, `syscribe help tasks` and `syscribe explain <code>`.

### Ids

| Type | Prefix | Also accepted | Next free id |
|---|---|---|---|
| Requirement | `REQ` | — | `syscribe -m model/ next-id REQ-<AREA>` |
| TestCase | `TC` | — | `syscribe -m model/ next-id TC-<AREA>` |
| TestPlan | `TP` | — | `syscribe -m model/ next-id TP-<AREA>` |
| Configuration | `CONF` | — | `syscribe -m model/ next-id CONF-<AREA>` |
| ADR | `ADR` | — | `syscribe -m model/ next-id ADR-<AREA>` |
| ReviewRecord | `RR` | — | `syscribe -m model/ next-id RR-<AREA>` |
| Zone | `ZN` | — | `syscribe -m model/ next-id ZN-<AREA>` |
| Conduit | `CD` | — | `syscribe -m model/ next-id CD-<AREA>` |
| FeatureDef | `FEAT` | — | `syscribe -m model/ next-id FEAT-<AREA>` |
| PlanningItem | `PI` | — | `syscribe -m model/ next-id PI-<AREA>` |

### Types

- **Requirement** — status: draft · review · approved · implemented · verified; required: `id`, `name`, `status`; commands: `next-id`, `set`, `trace`, `who-verifies`, `requirement-coverage`
- **TestCase** — status: draft · review · approved · active · retired; required: `id`, `name`, `status`, `testLevel`; commands: `next-id`, `set`, `scaffold-gherkin`, `ingest-results`, `who-verifies`
- **TestPlan** — status: draft · review · approved · active · retired; required: `type`, `id`, `name`; commands: `next-id`, `set`, `testplan`
- **ADR** — status: proposed · accepted · deprecated · superseded; required: `id`, `name`, `status`; commands: `next-id`, `set`
- **PlanningItem** — status: todo · in_progress · blocked · done; required: `id`, `name`, `status`; commands: `next-id`, `set`, `claim`, `release`, `steps`, `questions`, `next`, `done`
- **ReviewRecord** — status: open · closed · waived; required: `type`, `id`, `name`; commands: `reviews`, `set`

### Before declaring work done

Run these; each must exit 0 (`1` errors, `2` a tripped gate).

- `syscribe -m model/ validate` — the model's own checks and the gates above
- `syscribe -m model/ trace-code` — every code unit under the `[traceCode]` roots is named by an `implementedBy:`/`sourceFile:` or listed in the trace-code baseline

Gates in `.syscribe.toml`:

- reqLint `validate` — a requirement past draft must state each obligation with `shall` and a measurable property: no vague term, escape clause, placeholder or unitless bound, or `W110`–`W118` are raised; `syscribe -m model/ req-lint <REQ-id>` lists them on the word
- traceCode `validate` — design before code: new code (a crate, build directory or file under the `[traceCode]` roots) must be named by a design element's `implementedBy:` or a TestCase's `sourceFile:`, or `W326` is raised; a baseline entry that is now traced must be dropped (`syscribe -m model/ trace-code --write-baseline`), or `W327` is raised

### Safe mutation

- Never invent an id: `syscribe -m model/ next-id <PREFIX>-<AREA>` returns the next free one; when other agents may allocate ids at the same time, reserve it with `next-id <PREFIX>-<AREA> --reserve --by <you>` so no one else is handed it (`--release <id>` if you do not use it). Start a new element from `syscribe template <Type>` (no model needed).
- Change an existing field with `syscribe -m model/ set <id> status=<value>` (also `evidence.add`, `achieves.add`, `<list>.add`) rather than editing YAML: the value is checked before anything is written.
- When blocked on a decision, record it instead of guessing: `syscribe -m model/ set <PI> question.add text="…" [recommended=…]`; list the open ones with `questions --open` and see a breakdown with `steps <PI>`. A question with `answerBy: human` (shown in `questions --json`, marked *(for a person)* in `questions`) is a person's to answer, never yours.
- Attribute and record a change: add `--by <you> --reason "<why>" --commit` to a writing command and it commits just the files it changed, you as author; `syscribe -m model/ log <element>` shows who changed what. `--expect-hash <contentHash>` (from `show`) refuses an edit based on a stale read.
- Rename or move with `syscribe -m model/ move <src> <dest>`, which rewrites every reference.
- Own shared work with `syscribe -m model/ claim <PI-id> --by <agent>` and `release <PI-id>`; never hand-edit `claimedBy`/`claimedAt`. A claim expires `[agents] claim_ttl` (default 24h) after `claimedAt`: re-run `claim` to keep a longer task, and expect `next` to offer, and another agent's `claim` to take over, an expired one.
- Take work in the order `syscribe -m model/ next` gives it: the most pressing item first (its effective `priority:`, raised by the items that wait on it). Set a priority on the item that matters, never copy it onto its blockers.
- State what a PlanningItem must deliver as `acceptance:` criteria before starting it (`syscribe -m model/ set <PI> acceptance.add text=…`), and record each piece of evidence against the criterion it proves (`set <PI> evidence.add ref=…|path=…|commit=… criterion=A1`). Never remove or reword a criterion you could not meet; record a question (`question.add`) or a waived evidence entry naming it instead, and let a person decide. A product obligation belongs in a Requirement the item achieves, not in a criterion.
- Preview before writing where the command allows it: `--dry-run` on `set`, `move`, `claim`, `release` and `applies-when`.
- Amend, never silently edit, an accepted ADR or an approved Requirement: change the text and record why with `syscribe -m model/ set <id> amendment.add kind=clarification|scope-change reason="…" [ref=…] --by <you>`; a scope-change needs `ref=` to the owner's decision (an answered question `PI-X#Qn` or a ReviewRecord). To replace a decision, write a new ADR with `supersedes:`.
- Cite one item of a requirement by its anchor, not its number: write `{#slug}` after the item's number in the requirement body and cite it as `REQ-X#slug` (a number such as `REQ-X#5` shifts when an item is inserted); cite a PlanningItem question as `PI-X#Q3`. `check-ref REQ-X#slug` confirms it resolves; a dangling citation is `W092`.
- Write a design value as a value reference, never a copied number: `{{Elem.attr}}` (an element id or qualified name, then an attribute such as a `features:` entry with a `value:`) in prose or a gherkin scenario renders the current value and unit; `syscribe -m model/ refs <Elem>.<attr>` lists every use and every copy. An unresolvable reference is `E331`; a literal equal to a previous value of a linked attribute is `W096` (a stale copy).
- Design before code: before adding a crate, module, script or test file, add the design element whose `implementedBy:` names it or the TestCase whose `sourceFile:` names it; `syscribe -m model/ trace-code` lists the code nothing names (with a `[traceCode]` table in `.syscribe.toml`).
- Before changing code, run `syscribe -m model/ owners <path>` (also a directory or `path#symbol`): it lists the design elements whose `implementedBy:` names the code, the requirements they satisfy and the tests to run afterwards. `syscribe -m model/ guard <path>` says whether `[agents] protected_paths` lets you write a file; an agent's commit of a protected path is refused by the commit-msg hook (`check-staged --install-hook`), so leave such a change for a person.
- Start a PlanningItem with `syscribe -m model/ context <PI-id>`: it gives the full text of the requirements it achieves with their ancestors and `breakdownAdr`, why they exist (the safety or cybersecurity goal with its safe state, the hazardous events or threats behind it, and the decision text of the `breakdownAdr`), the design elements that satisfy them with their `implementedBy:` paths, and the hazards (claim lease, protected paths, suspect links). After a context reset, re-read it.
- Check a reference with `check-ref <ref>`; an unfamiliar finding with `syscribe explain <code>`; a type with `syscribe help <Type>`.
- Check the wording of a requirement you write with `syscribe -m model/ req-lint <REQ-id>`: `shall`, a measurable property, no vague term, escape clause, placeholder or unitless bound. When a word is precise in this project, define it once as a `Term` (`syscribe template Term`; `glossary candidates` lists what to define) instead of rewording it everywhere. Waive a finding that is right where it is with `set <REQ-id> lintWaiver.add code=<W1xx> match=<word> reason="…" --by <you>`, never to silence the tool.
- A task is not finished until every command under "Before declaring work done" exits 0.

<!-- /syscribe:agent-guide -->
