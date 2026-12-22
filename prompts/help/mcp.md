# mcp — run an MCP server over stdio for LLM clients

`syscribe -m <root> mcp` starts a Model Context Protocol (MCP) server that
speaks newline-delimited JSON-RPC 2.0 over **stdio**. It lets an MCP-capable LLM
client query and guard-write the Syscribe model bound at `-m`.

## SYNOPSIS
    syscribe -m <root> mcp [--read-only] [--no-watch]
    syscribe -m <root> mcp --print-instructions [--read-only]

## USAGE

The server runs until its stdin is closed. It is intended to be spawned by an
MCP client (an editor, an agent runtime, …), not invoked interactively.

- `--read-only` starts the server with the guarded-write tools (listed under
  **Guarded-write tools** below) hidden and rejected; the full read/query surface
  stays available.
- `--no-watch` disables the file watcher (see **Live reload** below); the model
  is then re-read only after the server's own writes or an explicit `reload`.
- The server advertises `tools`, `resources`, `prompts`, `completions`, and
  `logging` capabilities, and emits a `resources/list_changed` notification after
  any committed write, a `reload`, or an automatic reload.

- `--print-instructions` prints the server instructions a client receives in `initialize` (and
  exits), so they can be pasted into other agent configuration.

## Client compatibility

Until `initialize` arrives, a request for any other method (GitHub Copilot CLI
opens with `server/discover`) is answered with JSON-RPC error `-32601` (method
not found) and the server keeps waiting; `ping` is answered, notifications are
ignored. After `initialize`, an unknown method also gets `-32601` and the
session continues. If stdin closes before `initialize`, the server exits `0`.

## Server instructions

The `initialize` response carries instructions **generated from the loaded model and
`.syscribe.toml`**: the tool order for common jobs (orient → `next_id` → `template` →
`create_element` → `validate_element`; `validate` and `gates` before calling work done), the safe-
mutation rules (never invent an id, never set `claimedBy`/`claimedAt` through a tool — ownership
is the CLI `claim`/`release`), the project's real id prefixes (including `[ids.prefixes]` extras),
the status vocabulary of each lifecycle type, and the configured gates and profiles. A
`--read-only` server says so and advertises no write sequence. The same data produces
`syscribe agent-guide`.

## Live reload

The server watches the model root (including `.syscribe.toml` and the
`.syscribe/results.json` verdict sidecar) and every `[repos]` peer model root,
so edits made outside it (an editor save, a branch switch, another tool) are
picked up without calling `reload`. `--read-only` servers watch too.

- Bursts of file events are debounced (~250 ms). The server then fingerprints the
  model inputs (relative path, size and mtime of every `.md`, `.sysml`, `.kerml`
  and `.rhai` file, `.syscribe.toml`, `.sysmlignore`, `.syscribe/results.json`,
  and every file under a `foreignFormat:`/`annotationFormat:` package) and
  reloads only if the fingerprint changed since the loaded store was built, so
  the server's own writes, and edits to other files, cause no reload. `.git/`,
  `.syscribe/cache/` and editor swap/backup files (`*.swp`, `*~`, `.#*`,
  `4913`, `*.tmp`) are ignored.
- The new store is built in the background and swapped in, so reads are never
  blocked. After a reload the server sends the logging message
  `{"event":"reload","source":"watch","count":N}` and
  `notifications/resources/list_changed`.
- If the reload fails, or a file's frontmatter stops parsing (typically a
  half-saved file), the reload is deferred: the current model is kept, a warning
  `{"event":"reload_deferred","source":"watch",...}` is logged (and printed to
  stderr), and the next file change retries. The `reload` tool always re-reads.
- Watching is best-effort: if the watcher cannot be created (e.g. the inotify
  watch limit is exhausted), a `watch_unavailable` warning is logged once and the
  server keeps serving without it.

Every tool returns structured JSON. Element references (`ref`) are accepted as a
stable id, a qualified name, or a display name. List/grid tools accept
`limit`/`offset`. Finding codes are the canonical syscribe codes (`E***`/`W***`).

With `[repos]` configured, a reference that only a peer element matches (its mount path,
peer qualified name or stable id) resolves in `get_element`, `check_ref`, `trace`,
`evidence`, `impact` and `neighbors`, and `search {query}` and `search_text` include matching
peer elements (`search_text` ranks each peer in its own repository's corpus, so local rows
are unchanged): each comes back with `"repo": "<alias>"`, its peer `file` and
`"readOnly": true`, and links inside the peer are not followed. `follow`, `tree`, `children`,
`context` and `graph_query` accept a peer element as their start; it is a leaf, so they report
the local elements linking to it (`follow` over a reverse link, `context` downstream and
`verification`, `graph_query` inbound, `tree`/`children` under `linkedFrom`). The opt-in
`repos: true` flag adds peer elements where the CLI takes `--repos`: `list_by_type` lists the
peer elements of the type after the local ones, and `coverage`, `coverage_matrix`,
`requirement_coverage` and `stats` use the `--repos` coverage view (the peer requirements
local elements reference, judged by local test cases and derivations only). Without the flag, and without
`[repos]`, every output is unchanged. Write tools refuse a peer element.

## Read tools — navigate & query

- `get_element {ref, detail?, fields?}` — one element; summary by default,
  `detail:true` adds the body + frontmatter, `fields:[..]` projects keys. An element that
  applies stereotypes also carries `stereotypes: [{def, values, defaulted, derived?}]`: the
  resolved definition, the written values plus declared defaults (inherited ones too), and
  `derived: true` for an application a profile's `autoApply:` rule gives it. The raw
  `metadata:` stays under `frontmatter`. An element of an `importedFrom:` package also
  carries `imported {label, origin?}`, `overlay {path, baseHash, state}` (`null` with no
  overlay) and `fieldOrigins` (`base`/`overlay`/`default` per field); `file` stays the
  read-only base file.
- `search {query?, type?, status?, domain?, where?, metadata?, limit?, offset?}` — ranked
  search over id/qname/name and the documentation body, with filters. `where` takes the CLI's
  `custom.…` and `meta.<Def>.<key><op><value>` predicates; `metadata` is a list of stereotype
  clauses as the CLI `--metadata` (all must hold; `A,B` is either; `!A` negates; a
  specialisation counts). A name no `MetadataDef` or element has is a tool error.
- `list_by_type {type, where?, metadata?, limit?, offset?, repos?}` — every element of a type, filtered
  the same way; `total` counts the filtered set.
- `meta {def?, group_by?}` — the stereotype report: applications per definition, the elements
  of one definition, or those grouped by a tagged value; same data as `meta --json`.
- `gates {}` — evaluate `[gates] deny_meta` and `[[gates.coverage]]`: `{tripped, denyMeta:
  [{condition, element}], coverage: [line]}`; the conditions `validate` gates on. Read-only.
- `tree {ref?, depth?}` — containment subtree.
- `neighbors {ref, edges?, direction?}` — adjacent graph nodes (one hop).
- `graph_query {from, to?, edges?, direction?, depth?}` — typed-edge graph walk.
- `trace {ref, kind?}` — a requirement's verification/derivation slice.
- `impact {ref, direction?, depth?, edges?}` — change-impact reachability.
- `link_types {}` — the project's user-defined link types (`[linkTypes]` in
  `.syscribe.toml`) with their rules and instance counts; same data as
  `link-types --json`. Call it before authoring a `links:` field.
- `residual {configuration}` — the variability a Configuration leaves open, grouped by the
  stage it can next be bound at, with constraint states; same data as
  `residual --config <id> --json`.
- `binding_times {}` — the effective binding-time stage vocabulary, earliest first
  (`[bindingTimes]` in `.syscribe.toml`); same data as `binding-times --json`. Call it
  before authoring a `bindingTime:`.
- `follow {element, link, reverse?, transitive?, depth?}` — walk one named link
  (a declared type, its inverse, or a built-in link/reverse-index name); same data
  as `follow --format json`.
- `server_stats {}` — size and memory of the loaded model: element count, total body
  bytes, bytes per in-memory element record, and this server's resident and peak resident
  memory in KiB (Linux only, else null). Watch it on large models. Read-only.
- `sysml_submodels {}` — the SysMLv2 submodels (`sysmlSubmodel: true` packages): files
  parsed, ingested element counts per kind, unmapped-construct counts and W540-W544
  findings; same data as `sysml --json`. Read-only.
- `export_sysml {package?}` — the model (or one package's subtree) as SysML v2 textual
  notation, one-way and lossy (unsupported elements become `// skipped:` comments);
  same text as `export-sysml [<package>]`. Returns text; never writes to disk.
- `validate {file?, severity?, limit?, new_since?}` / `validate_element {ref}` — findings.
  `new_since: "<git-rev>"` reports only the findings absent at that revision and states how many
  were `preexisting` (the CLI's `validate --new-since`; a finding is identified by code, element
  and message, not file or line).
- `questions {open?, status?, item?}` — a PlanningItem's inline questions (the decisions awaiting an
  answer) across the model or for one item. Same data as `syscribe questions --json`.
- `context {element, depth?, max_bytes?}` — one bounded briefing bundle: the element's summary and body,
  upstream/downstream neighbours, verifying tests with verdict and environment, a PlanningItem's work
  state and the findings on those elements; `truncated` says what `max_bytes` cut. Prefer it to
  several show/trace/links calls. Same data as `syscribe context --format json`.
- `scaffold {kind, name, …}` — create a `feature`, a `configuration` or a `parameter` that is right the first time
  (free derived `FEAT-*` id, valid `CONF-*` id and stage, ordered binding window); previews unless `dry_run` is
  false and refuses a scaffold that adds an error. Returns the guarded-write result with `kind`, `target`, `files`.
- `health {}` — one cheap project summary for a status bar (errors, warnings, orphan and unverified
  requirements, stale evidence, failing Configurations, overall status, click-through commands), kept per model
  version. Same data as `syscribe health --json`.
- `timeline {configuration}` — the derivedFrom chain root first with what each stage decided, the effective
  values with provenance (source and stage) and what is still open. Same data as `syscribe timeline --json`.
- `bind {configuration, target, value, dry_run?}` — write one parameterBindings value or features selection into
  a Configuration, checked first (range, enumeration, unit, stage window, narrowing); previews unless `dry_run` is
  false and refuses a change that adds an error. Returns the guarded-write result with `target`, `previous`, `stage`.
- `change_impact {element, set?, parameter?}` — which Configurations change validity or projection if a feature,
  constraint or parameter range were edited as proposed; evaluated on a candidate copy, nothing written. Same data
  as `syscribe change-impact --json`.
- `children {of?, view?, offset?, limit?}` — one page of a tree node's direct children with id, type, status, file and
  counters (children, derived children, verifying tests, errors, warnings); `view=configurations` is the
  Configuration tree. Same data as `syscribe children --json`.
- `explain_feature {feature, from?, select?}` — why a feature is forced on/off, free or in conflict for a partial
  selection (the choices and constraints behind it, with kind, declaring feature and file) and what would have to
  change to select it; read-only. Same data as `syscribe explain-feature --json`.
- `propagate {from?, select?, stage?}` — forced-on / forced-off / free features for a partial feature
  selection, whether it can be completed, the products that remain and one completion; read-only. Same data
  as `syscribe propagate --json`.
- `steps {item, open?}` — a PlanningItem's child items as a tree with status, owner, claim, blockers,
  open questions and a roll-up of leaves done; parent/leaf disagreements are `hints`, not findings.
- `next_item {limit?}` — the PlanningItem to take next (unclaimed, unblocked, leaf; unclaimed `in_progress`
  first), each candidate's hazards, and every item not offered with the reason; an item whose claim is older
  than `[agents] claim_ttl` is offered with `expiredClaim`. Ownership is the CLI `claim`, never a tool. Same data as `syscribe next --json`.
- `done_check {item}` — whether a PlanningItem may be called done and exactly what is missing (steps,
  questions, blockers, evidence, validate, gates, trace-code; `handoff` when the policy reserves `done`
  for a person); read-only. Same data as `syscribe done --json`.
- `impact {ref | files | since, direction?, depth?}` — from one element, or from changed `files` / a git
  `since` revision: each file is mapped to the elements that own, implement, test or cite it and
  the result is reported with `changed` flags, `unmapped` files and the `unreviewed` requirements/tests
  (default both directions, depth 2). Same data as `syscribe impact --files … --format json`.
- `trace_code {all?}` — code that no design element or TestCase names (needs a `[traceCode]` table):
  the untraced code units under the configured roots, each with `inBaseline`, the stale baseline
  entries, with `all` the traced units and what names them, and `[repos]` peers checked against their
  own elements under `peers`. Read-only (refresh the baseline with `trace-code --write-baseline`).
  Same data as `syscribe trace-code --json`.
- `owners {path}` — which design elements, requirements and tests a piece of code serves: from a source
  path, a directory or `path#symbol`, the elements whose `implementedBy:` names it (itself, a path inside it,
  or a directory above it), the requirements they satisfy with their status, and the TestCases that verify
  them, plus the TestCases whose `sourceFile:` names it. Paths resolve as for W023/trace-code; read-only.
  Same data as `syscribe owners <path> --json`.
- `log {element?, by?, since?, unattributed?, limit?}` — the model's history as git records it: commits
  with author, date, the syscribe command, actor and reason (the trailers a `commit` write leaves) and,
  for one `element`, what each commit changed in it. `unattributed` lists commits without the trailers
  (hand edits). Same data as `syscribe log --json`.
- `changes {from, to?, types?, package?}` — the element-level difference between two git revisions
  (or a revision and the working tree): added/removed/moved/modified elements, status transitions,
  links and evidence added or removed, references that broke or were repaired. Same data as
  `syscribe changes --json`.
- `reload {}` — re-read the model from disk now (normally unnecessary: the
  server reloads automatically on file changes, see **Live reload**).

## Read tools — authoring helpers

- `describe_type {type?}` — a type's frontmatter schema (fields + enum domains).
- `template {type}` — a ready-to-edit frontmatter skeleton.
- `explain_finding {code}` — what a validation code means and how to fix it.
- `check_ref {ref}` — whether a reference resolves (and to what).
- `next_id {prefix}` — the next free stable id for a prefix.
- `coverage {repos?}` — verification coverage: verified count, unverified leaves, and
  parents missing an integration test.

## Read tools — variability (feature model / projection)

- `features {feature?}` — the feature model, or one feature's card.
- `feature_check {deep?}` — feature-model validation (with optional SAT-deep).
- `configure {config}` — a Configuration's completability + forced/free features.
- `project {config}` — a variant's active elements + projected validation.
- `diff_configs {a, b}` — elements active only in A vs only in B.
- `why_active {ref, config}` — whether/why an element is active in a variant.

## Read tools — large-model overview & search

These mirror the CLI corpus commands of the same name (`--json` output).

- `stats {group_by?, where?, status?, tag?, config?, repos?}` — per-facet histograms plus
  coverage and orphan rollups; the fast first look at a large requirement set.
- `digest {where?, status?, tag?, config?, limit?, offset?}` — one compact row per
  Requirement, paginated (narrow with `stats`, then page rows here).
- `search_text {query, type?, status?, config?, limit?}` — BM25 full-text search
  over element body + name (use `search` to match identifiers).
- `summarize {scope?, depth?, no_cache?, config?}` — bottom-up per-package rollup
  with extractive one-line summaries.
- `topics {type?, top?, config?}` — distinctive per-package keywords (TF-IDF).
- `clusters {k?, type?, config?}` — topical k-means clusters across packages.

## Read tools — suspect links & release baselines

- `suspect_list {include_unbaselined?}` — suspect trace links (the `W090` set)
  and, by default, links with no baseline yet.
- `link_review_list {all?, state?, method?}` — trace links with how they were asserted and whether a
  person reviewed them (`linkProvenance:`; for an element with no file of its own, its anchor's
  `elementLinkProvenance:`); by default the rejected and unreviewed ones. Reviewing is a person's
  action: a write tool that sets or drops a review is refused (`refusedBy: link review`), under
  `elementLinkProvenance:` as under `linkProvenance:`.
- `overlay_list {}` — every `type: Overlay` file of imported read-only requirements
  with its target, path and state (`current`/`stale`/`unbaselined`/`dangling`/
  `invalid`/`duplicate`); same data as `overlay list --json`. Refreshing `baseHash`
  after review stays a CLI action (`overlay accept`).
- `baseline_list {}` — every release Baseline (`BL-*`) with its seal metadata.
- `baseline_verify {ref?}` — recompute and check one baseline's seal (or all).
- `baseline_diff {from, to}` — element-level added / removed / changed between two
  baselines. Sealing a baseline stays a CLI/CI action (`baseline create`).

## Read tools — evidence & coverage

- `coverage_matrix {config?, status?, tag?, gaps_only?, linked_only?, limit?, offset?, repos?}`
  — the Requirement × Configuration grid + rollup (matches `matrix --json`).
- `coverage_gaps {config?, status?, class?}` — the actionable subset:
  `uncovered` / `failing` / `unverified-claim` (`W010`/`W015`/`W029`).
- `evidence {ref}` — a requirement's verification chain with ingested verdicts.
- `results_transfer {config, test?}` — evidence transfer across variants (ADR-SYS-EVXFER-001): every record of
  another Configuration as a candidate for `config`, transferred (credited or not) or refused with the reason
  (matches `results transfer --config <C> --json`). Read-only.
- `knockout {subjects?, under?, config?, all_configs?, detectors?, findings?, rings?, slack?, max_subjects?, timeout_s?}` —
  knockout screen of design values and feature parameters (GH #585): grades, detectors, brackets, mentions,
  exported build variables and unwired copies, as `knockout --json`. Read-only (nothing recorded; plants not
  run); capped at `max_subjects` (200) and `timeout_s` (60), the rest `not-screened` with `truncated: true`.
- `req_lint {targets?, statuses?, enable?, only?, show_waived?, ears?}` — requirement quality lint (GH #586):
  `{findings, enabled, configProblems, requirements}` with the rows of `req-lint --json` (W110–W119: vague term,
  escape clause, placeholder, must/should, two shall, unitless bound, undefined acronym, avoided word, EARS
  mismatch); `ears: true` adds `sentences` and `earsCounts`. Read-only; waive with `update_element` on `lintWaivers:`.
- `glossary {word?, uses?, candidates?}` — the project glossary (`Term` elements): every term, the Term that
  defines or avoids `word` (with `uses: true`, the requirements using it), or the `candidates` (undefined
  acronyms and vague words, counted). Read-only; create Terms with `create_element`.
- `requirement_coverage {config?, only?, min_states?, min_transitions?, min_guards?, min_score?, mutate?, repos?}` —
  executable evidence per requirement: the active executable scenarios run in-process, each requirement graded
  `executable` | `executable-weak` | `descriptive-only` | `unverified` | `not-applicable` | `budget-pass` | `budget-fail` (matches
  `requirement-coverage --json`).
- `exec_coverage {config?, only?, …}` — the same evidence per software/hardware element: modelled or not, the
  scenarios that exercise it, mutation scores, its requirements by verdict (matches `exec-coverage --json`).
- `trace_export {config?, sort?}` — the single-document traceability export
  (ADR-SYS-TREX-001): `{version: 1, modelRoot, config, sort, requirements[],
  summary}`, one entry per requirement (native `Requirement` and SysML
  `RequirementDef`/`Requirement`) with `qname`, `id`, `name`, `type`, `status`,
  `reqClass`, `reqDomain`, `file`, `derivedFrom`/`derivedChildren` (`{qname, id}`),
  `breakdownAdr` (`{qname, id, status}`), `satisfiedBy` (`{qname, id, type,
  domain}`), `verifiedBy` (`{qname, id, testLevel, status, verdict}`), `refinedBy`
  and `coverage {leaf, satisfied, verified, integrationVerified}` — the
  `W300`/`W002`/`W305` rules; a retired TestCase is listed but never counts. Every
  reference is a full qualified name; a dangling one is `{qname, unresolved: true}`.
  `config` projects onto a Configuration (inactive elements omitted, the
  configuration and its `activeFeatures` recorded; an invalid one is a tool
  error); `sort` is `directory` (default) | `asc` | `desc` for the requirement list
  and every nested list. Same document as `syscribe trace-export`.

## Read tools — diagram & documentation integrity

- `lint_docs {paths, codes?}` — unresolvable references in `.md`/`.svg`
  (`W099`–`W102`), plus the advisory `W103` (a package `_index.md` hand-listing
  its own members).
- `render_diagram {ref, format?}` — a Diagram's **source** plus its `W400`–`W415`
  structural findings. `format` is `plantuml` (default), `mermaid` (generated
  from the Diagram IR, `%% ref:` per node) or `svg` (static SVG per spec §8.16.5,
  drawn from the diagram's pins when it is fully pinned and laid out by the
  embedded ELK otherwise — pins honoured; only a diagram with no shapes is a
  tool error); a hand-authored `diagramKind: Mermaid` diagram returns its own
  body. It does not render an image; rendering is left to your
  toolchain. Same output as `syscribe diagram export`.
- `diagram_coverage {root?, types?}` — elements referenced by no Diagram shape,
  plus shape refs that don't resolve (the `W402` set).
- `generate_view {kind, root?, format?}` — synthesise Mermaid from the model
  graph: `traceability` | `containment` | `feature` | `allocation`.

## Read tools — report passthrough

- `run_report {command, args?, format?}` — run an allowlisted, read-only report
  command (`audit`, `stats`, `digest`, `summarize`, `matrix`, `magicgrid`,
  `trade-study`, `verification-depth`, `testplan`, `metrics`, `cyber-risk`,
  `co-analysis`, `safety-case`, `behavioral-coverage`, `sbom`, `zones`,
  `conduits`, `n2`, `fmea`, `hara`, `fault-tree`, `impact`, `lint-docs`) confined to the
  served model root.

## Guarded-write tools

An element built into the tool (the `StdMetadata` library) is read-only: `update_element`,
`delete_element`, `move_element` and `apply_changes` refuse it with a message saying so.

`create_element`, `update_element`, `move_element`, `delete_element` and `question` also take `by` (an
actor id), `reason`, `commit` (commit exactly the files the write changed, with `by` as author and
`Syscribe-*` trailers; also on when `[provenance] commit = true`) and `expect_hash` (a `contentHash` from
`get_element`; the write is refused if the file has changed since). A committed write returns `commit`;
a failed commit leaves the write in place and returns `commitError`. `apply_changes` does not take them.

When the project declares an `[agents]` policy (`syscribe policy`), every write tool is held to it: a
`protected_paths` match, a `human_only_status`, an answer to a question reserved to a person (`human_only_answers`,
or a question's own `answerBy: human` — this one applies even without `[agents]`), or a PlanningItem set `done` before `require_before_done`
holds is refused with the rule named (protecting `.syscribe/**` also refuses recorded-results writes unless `[agents] sidecar_writers` names the writer; `help policy`), in each operation of an `apply_changes` batch too. There is no
`--as-human` over MCP — a person uses the CLI or edits the file.

All write tools default to `dry_run: true`: they report the validation delta of
the proposed change without touching disk. Pass `dry_run: false` to commit.

`question {item, op: add|answer|defer, text?, recommended?, id?, by?}` records, answers or defers a
PlanningItem's inline question (see `questions`) through the same guarded write. It edits only the
affected entry, which `update_element` cannot (it replaces the whole `questions:` list).

`bind {configuration, target, value}` writes one `parameterBindings:` value or `features:` selection into a
Configuration. It edits only the affected line and, unlike the other write tools, refuses a change that adds *any*
error (a range, an enumeration, a stage window, a narrowing), not only a gating one: the change is previewed first and
committed only when clean. Its result adds `target`, `previous` (the value replaced and its source) and `stage`.

`scaffold {kind: feature|configuration|parameter, name, …}` creates a `FeatureDef`, a `Configuration` or a parameter that
is right the first time. Like `bind` it refuses a change that adds *any* error (previewed first, committed only when
clean); its result adds `kind`, `target` and `files`.

The delta (`validationDelta`) lists every finding the change introduces or
resolves: `newErrors` / `resolvedErrors` / `newWarnings` / `resolvedWarnings`.
Each error carries a `gating` flag. A commit is refused (`written: false`)
unless `SYSCRIBE_MCP_ALLOW_NEW_ERRORS=1` is set only when it introduces a
`gating: true` error — a new unresolved reference (`EREF`), a new
user-defined-link error (`E630`–`E636`, e.g. an undeclared link type, whose
message names the declared ones), or (GH #603) a reference to the wrong kind of
element or an unwaived evidence `ref` that resolves to nothing. `EREF` covers the
SysML cross-references (`supertype`, `typedBy`, `subsets`, `verifies`,
`derivedFrom`, `satisfies`, `allocatedTo`, …), a `links:` target, and the
PlanningItem `parent`, `achieves` and `blockedBy` and a requirement's
`breakdownAdr` (GH #594); an element of a loaded `[repos]` peer resolves, and a
`blockedBy` entry citing a question (`PI-X#Q1`) resolves when the item has that
question. The wrong-kind codes are `E104`/`E105` (`verifies`/`derivedFrom` not a
native Requirement), `E235` (a Configuration's `derivedFrom` base not a
Configuration), `E311` (`breakdownAdr` not an ADR), `E711` (`parent` not a
PlanningItem) and `E715` (`achieves` not an achievable kind); `E716` is a
PlanningItem `evidence[].ref` with no `rationale:` that resolves to nothing (a
waived entry commits). An element an unwaived evidence `ref` names is a referrer
for `delete_element`. The refusal's `reason` names the first gating error. Every other new error (for example `E310`, a
derived requirement with no `breakdownAdr`) is reported with `gating: false`
and does not block, so incomplete drafts stay creatable — read `newErrors` and
fix them, or run `validate`. After a successful commit the in-memory store is
updated. Writes are confined to the model root. (Hidden under `--read-only`.)

The change is validated in a copy of the model staged beside the model root (a
hidden `.syscribe-mcp-cand-*` directory in its parent, removed afterwards; the
system temp dir if the parent is not writable), so paths relative to the model
root that leave it (`style_file = "../…"`, `sourceFile: ../tests/…`) resolve as
they do in the real tree. Only the files the edit changed are read back: when
they are all model documents they are spliced into the loaded model instead of
the copy being walked (GH #583), and after a commit the store keeps that model
rather than reading it again. The findings, the delta and every refusal are
those of a walk of the copy, which is still taken for any other change (the
configuration, a sidecar, a companion file).

- `create_element {qname?, parent?, type, fields?, doc?, dry_run?}` — file placement follows
  the element's identity. **Id-identified types** (`Requirement`, `TestCase`, `ADR`,
  `PlanningItem`, …) are written as `<parent>/<id>.md` (qname `Parent::<id>`): pass
  `parent` (a package qname, `""` for the model root) and either `fields.id` or nothing
  (a `<PREFIX>-GEN-nnn` id is auto-allocated); or pass `qname` whose last segment is the
  id (`Requirements::Safety::REQ-ENG-SAFE-006`). The id must be a valid stable id; the
  hyphen is fine in the file stem. **Name-identified types** use `qname` as before
  (`Pkg::Name` -> `Pkg/Name.md`). `type: Package` writes `<qname>/_index.md`.
- `update_element {ref, fields?, doc?, dry_run?}` — each top-level key in `fields` replaces that
  key's whole value (a list or map is replaced, not merged); `null` removes the key and a key the
  file lacks is appended at the end of the frontmatter. Only those keys' blocks are rewritten:
  comments, blank lines, quoting, key order and the other keys keep their bytes, and the body changes
  only when `doc` is given (GH #405). Frontmatter that cannot be split into top-level keys safely
  (a flow-style document, a quoted, complex, anchored or `<<` merge key, an alias across keys,
  CRLF line endings) is re-serialised whole instead.
- `edit_feature {edit, dry_run?, accept_worse?}` — one semantic feature-model edit
  (`add`, `remove`, `rename`, `setGroup`, `setMandatory`, `setAbstract`, `move`, `addConstraint`,
  `removeConstraint`, `setParameter`, `removeParameter`, `removeBinding`; the same operations as the browser's Edit mode).
  `featureDelta` says what the edit does to the model's validity (newly dead or
  false-optional features, a model made void, configurations made invalid); an edit that
  makes it worse is not written without `accept_worse:true` (`needsConfirmation`). A
  commit returns `undo`, the edit that reverses it. A parameter that a configuration binds is not removed until `removeBinding` has removed its bindings. A rename or move rewrites every
  reference including the keys of a `Configuration`'s `features:`.
- `move_element {ref, dest, dry_run?}` — `dest` may end in a stable id (`Pkg::REQ-X-001`) to relocate an id-identified file as `Pkg/REQ-X-001.md`.
- `delete_element {ref, force?, dry_run?}` — refuses if other elements reference
  the target unless `force:true`.
- `apply_changes {operations:[…], dry_run?}` — an ordered create/update/move/delete
  batch applied atomically (all-or-nothing). A `create` op takes the same `qname`/`parent` as `create_element`.
  The batch is judged as a whole: a reference to an element an earlier operation creates resolves. A refused
  batch (a failing operation, a policy rule, or a gating error) comes back as `written: false` with a
  `reason` that names why, not as a tool error, so read `written`. An `update` op that sets `evidence`
  and `status: done` together is judged by `[agents] require_before_done` with that evidence (GH #597).
- `ingest_results {format?, path?, content?, dry_run?}` — parse a `cargo-json` or
  `junit` report and merge it into the `.syscribe/results.json` verdict sidecar
  (replaces the function-level verdicts, keeps any session-log ones); dry-run
  returns the verdict delta.
- `suspect_accept {source, target, dry_run?}` — baseline one reviewed trace link
  (capture the target's content hash into the source's `traceBaselines:`, or,
  for a plugin, annotated-source or SysML v2 element with no file of its own,
  into its anchor `_index.md`'s `elementBaselines:`); a cleared link's `W090`
  is reported under `resolvedWarnings`.

## Resources & prompts

- Resources: the format spec sections (`syscribe://spec/<section>`), the project
  config (`syscribe://config`), and each element via the
  `syscribe://element/{qname}` template; element references support completion.
- Prompts: `create-model`, `create-magicgrid-model`, the task prompts
  `add-requirement`, `break-down-requirement`, `add-testcase-for`,
  `traceability-review`, and the workflows, each with arguments and the exact tool
  sequence: `add-requirement-with-test` (`statement?`, `parent?`), `record-test-evidence`
  (`results_path`, `format?`), `review-change-set` (`since`, `until?`), `close-planning-item`
  (`item`) and `check-variant` (`config`). A missing required argument is an error.
