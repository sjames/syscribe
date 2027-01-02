# mcp — run an MCP server over stdio for LLM clients

`syscribe -m <root> mcp` starts a Model Context Protocol (MCP) server that
speaks newline-delimited JSON-RPC 2.0 over **stdio**. It lets an MCP-capable LLM
client query and guard-write the Syscribe model bound at `-m`.

## SYNOPSIS
    syscribe -m <root> mcp [--read-only] [--no-watch] [--tools <spec>]
    syscribe -m <root> mcp --print-instructions [--read-only] [--tools <spec>]

## USAGE

The server runs until its stdin is closed. It is intended to be spawned by an
MCP client (an editor, an agent runtime, …), not invoked interactively.

- `--read-only` starts the server with the guarded-write tools (listed under
  **Guarded-write tools** below) hidden and rejected; the full read/query surface
  stays available.
- `--tools <spec>` chooses which tools `tools/list` advertises (see **Tool profiles** below); it
  overrides `[mcp] tools` in `.syscribe.toml`. Default: every tool.
- `--no-watch` disables the file watcher (see **Live reload** below); the model
  is then re-read only after the server's own writes or an explicit `reload`.
- The server advertises `tools`, `resources`, `prompts`, `completions`, and
  `logging` capabilities, and emits a `resources/list_changed` notification after
  any committed write, a `reload`, or an automatic reload.

- `--print-instructions` prints the server instructions a client receives in `initialize` (and
  exits), so they can be pasted into other agent configuration.

## Tool profiles

The server has 86 tools. A client that loads every tool definition at session start pays for all of
them each session, and some clients cap the number of tools (Cursor keeps 40, VS Code 128 across all
servers). `--tools <spec>`, or `[mcp] tools = "<spec>"` in `.syscribe.toml` (the flag wins), limits
what `tools/list` advertises. `<spec>` is a comma-separated list of:

- profiles: `all` (the default, every tool), `core` (the `core` group), `standard` (`core` + `planning`);
- groups: `core`, `planning`, `evidence`, `variability`, `diagrams`, `overview`, `admin`;
- single tool names, e.g. `--tools core,variability,trace_export`.

`[mcp] tools` may also be a list of names (`tools = ["core", "knockout"]`).

| Group | Tools |
|---|---|
| `core` | `search`, `get_element`, `list_by_type`, `tree`, `children`, `neighbors`, `follow`, `trace`, `impact`, `context`, `check_ref`, `next_id`, `template`, `describe_type`, `element_types`, `explain_finding`, `validate`, `validate_element`, `gates`, `coverage`, `health`, `owners`, `create_element`, `update_element`, `move_element`, `delete_element`, `apply_changes` |
| `planning` | `next_item`, `steps`, `questions`, `question`, `done_check`, `log`, `changes`, `due` |
| `evidence` | `coverage_matrix`, `coverage_gaps`, `evidence`, `requirement_coverage`, `exec_coverage`, `knockout`, `trace_export`, `results_transfer`, `ingest_results`, `suspect_list`, `suspect_accept`, `link_review_list`, `link_types`, `req_lint`, `glossary`, `trace_code` |
| `variability` | `features`, `feature_check`, `configure`, `project`, `diff_configs`, `why_active`, `explain_feature`, `edit_feature`, `bind`, `scaffold`, `binding_times`, `change_impact`, `propagate`, `residual`, `timeline` |
| `diagrams` | `render_diagram`, `generate_view`, `diagram_coverage`, `lint_docs` |
| `overview` | `stats`, `digest`, `summarize`, `clusters`, `topics`, `search_text`, `graph_query`, `run_report`, `meta`, `export_sysml`, `sysml_submodels` |
| `admin` | `baseline_list`, `baseline_diff`, `baseline_verify`, `overlay_list`, `server_stats`, `reload`, `tool_help` |

- `tool_help` and `reload` are advertised under every spec; `--read-only` still removes the write
  tools from whatever the spec selects.
- A call to a tool the spec leaves out returns a tool error (`isError: true`) naming the tool's
  group and the `--tools` value or `[mcp] tools` entry that enables it; the tool is not run.
- The `initialize` instructions (and `--print-instructions`) name only the advertised tools and,
  when the spec is not `all`, say that `tool_help` lists the others.
- An unknown name in `--tools` ends start-up with exit code 1 and lists the valid names; an unknown
  name in `[mcp] tools` is reported on stderr and every tool is advertised.

Recommended: `--tools standard` (35 tools, about 19 KB of definitions) for Cursor and for clients
that load every definition upfront (GitHub Copilot CLI on a model without tool search). Claude Code
defers MCP definitions and loads one when a task needs it, so `all` costs it little.

Every advertised `inputSchema` is compacted (no `$schema`, no `"null"` type members, no width-only
number `format`, no boolean schemas), each tool description is at most 300 characters and each
property description at most 100; the full detail is in this page and in `tool_help`. A test keeps
the `all` list within 48,000 bytes and `core` within 17,000 (REQ-TRS-MCP-055).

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

- `get_element {ref, detail?, fields?, config?}` — one element by stable id, qualified name or display
  name; summary by default, `detail:true` adds the body + frontmatter, `fields:[..]` projects keys. With
  `detail`, a body holding value references (`{{Elem.attr}}`) also returns `docRendered`, the body with
  each reference replaced by its value and unit (`doc` stays raw); a reference to a value that differs
  between products (an `appliesWhen`-gated alternative or a value bound to a feature parameter) stays as
  written unless `config` names a Configuration. `config` returns the element as projected onto that
  Configuration (gated entries reduced, bound values and placeholders substituted; `config` echoed; `doc`
  and `contentHash` stay the base file's), with `entryBindings`: one `{path, binding}` per gated or bound
  entry, `binding = {open, presence (present|absent|undecided), value {parameter, source, stage,
  decidedBy}, dependsOn [{item, kind, window, state, open}]}`. An element that applies stereotypes also
  carries `stereotypes: [{def, values, defaulted, derived?}]`: the resolved definition, the written values
  plus declared defaults (inherited ones too), and `derived: true` for an application a profile's
  `autoApply:` rule gives it. The raw `metadata:` stays under `frontmatter`. An element of an
  `importedFrom:` package also carries `imported {label, origin?}`, `overlay {path, baseHash, state}`
  (`null` with no overlay) and `fieldOrigins` (`base`/`overlay`/`default` per field); `file` stays the
  read-only base file.
- `search {query?, type?, status?, domain?, where?, metadata?, limit?, offset?}` — ranked
  search over id/qname/name and the documentation body, with filters. `where` takes the CLI's
  `custom.…` and `meta.<Def>.<key><op><value>` predicates; `metadata` is a list of stereotype
  clauses as the CLI `--metadata` (all must hold; `A,B` is either; `!A` negates; a
  specialisation counts). A name no `MetadataDef` or element has is a tool error.
- `list_by_type {type, where?, metadata?, limit?, offset?, repos?}` — every element of a type, filtered
  the same way; `total` counts the filtered set. `repos: true` (with `[repos]` configured) lists the peer
  elements of the type after the local ones, each with `"repo"` and `"readOnly": true` (the CLI
  `list --repos`).
- `meta {def?, group_by?}` — the stereotype report: applications per definition, the elements
  of one definition, or those grouped by a tagged value; same data as `meta --json`.
- `gates {}` — evaluate `[gates] deny_meta` and `[[gates.coverage]]`: `{tripped, denyMeta:
  [{condition, element}], coverage: [line]}`; the conditions `validate` gates on. Read-only.
- `tree {ref?, depth?}` — containment subtree rooted at an element (or the model root). A `[repos]` peer
  element is a leaf tagged `"repo"`, with the local elements linking to it under `linkedFrom`.
- `neighbors {ref, edges?, direction?}` — adjacent graph nodes (one hop).
- `graph_query {from, to?, edges?, direction?, depth?}` — typed-edge graph walk returning nodes and
  edges. From a `[repos]` peer element (a leaf, tagged `"repo"`) the walk reaches the local elements
  linking to it and continues through the local graph.
- `trace {ref, kind?}` — a requirement's verification/derivation slice.
- `impact {ref, direction?, depth?, edges?}` — change-impact reachability.
- `element_types {}` — the project's declared element types (`[types]` in `.syscribe.toml`,
  ADR-SYS-USERTYPE-001): `{types: [{name, description, identity: id|name, idPrefix,
  extraPrefixes, statuses, fields: [{name, type, values, unit, range, pattern, list, required,
  default, description}], openFields, links, traceLinks, sysmlKind, home, renamedFrom, renamed,
  elements}], ignored: [<W770 message>]}`; same data as `types --json` without `inventory`. Call it
  before authoring an element of a project type; never invent one (E005). `describe_type
  {type: <declared>}` returns one declaration as `declared`; `describe_type {}` adds
  `declaredTypes`.
- `link_types {}` — the project's user-defined link types (`[linkTypes]` in
  `.syscribe.toml`) with their rules and instance counts; same data as
  `link-types --json`. Call it before authoring a `links:` field.
- `residual {configuration}` — the variability a Configuration leaves open, grouped by the
  stage it can next be bound at, with constraint states and the constraints the open
  choices can break (`breakable`); same data as
  `residual --config <id> --json`.
- `binding_times {}` — the effective binding-time stage vocabulary, earliest first
  (`[bindingTimes]` in `.syscribe.toml`); same data as `binding-times --json`. Call it
  before authoring a `bindingTime:`.
- `follow {element, link, reverse?, transitive?, depth?}` — walk one named link: a declared link type
  (forward), its inverse (reverse), or a built-in link / reverse-index name (`satisfies`, `verifies`,
  `derivedFrom`, `refines`, `supertype`, `typedBy`, `allocatedTo`, `models`, `subsets`, `satisfiedBy`,
  `verifiedBy`, `derivedChildren`, `refinedBy`, `specializedBy`, `allocatedFrom`, `modeledBy`,
  `subsettedBy`, `typedUsages`). One hop by default; `transitive: true` follows to a fixed point,
  `depth: N` bounds the hops (and implies transitive). Returns `{start, link, direction,
  results:[{qname, id, type, name, depth, from}]}`, the data of `follow --format json`. A `[repos]` peer
  element may be the start: it is a leaf (links inside the peer are not followed), so a reverse link
  reaches the local elements linking to it; the result then carries `"repo"`.
- `server_stats {}` — size and memory of the loaded model: element count, total body
  bytes, bytes per in-memory element record, and this server's resident and peak resident
  memory in KiB (Linux only, else null). Watch it on large models. Read-only.
- `sysml_submodels {}` — the SysMLv2 submodels (`sysmlSubmodel: true` packages): files
  parsed, ingested element counts per kind, unmapped-construct counts and W540-W544
  findings; same data as `sysml --json`. Read-only.
- `export_sysml {package?}` — the model (or one package's subtree) as SysML v2 textual
  notation, one-way and lossy (ADR-SYS-SYSMLV2-002): unsupported elements become `// skipped:`
  comments, fields with no SysML v2 text form `// dropped:` comments, and a summary closes the text;
  same text as `export-sysml [<package>]`. Returns text; never writes to disk.
- `validate {file?, severity?, limit?, new_since?, asOf?}` / `validate_element {ref}` — findings; `asOf` (YYYY-MM-DD) adds the agenda codes W780–W783, I780, I781 and W943 as of that date (without it, no clock is read).
  `new_since: "<git-rev>"` reports only the findings absent at that revision and states how many
  were `preexisting` (the CLI's `validate --new-since`; a finding is identified by code, element
  and message, not file or line).
- `questions {open?, status?, item?}` — the PlanningItems' inline questions (the decisions awaiting an
  answer) across the model or for one item, with owning item, status, text, recommendation and answer,
  `answerBy` (`human` = reserved to a person: never answer it) and the answer's git `answerProvenance`.
  Same data as `syscribe questions --json`.
- `context {element, depth?, max_bytes?}` — one bounded briefing bundle: the element's summary and body,
  upstream/downstream neighbours to `depth` (id, type, status, relationship, one-line summary), verifying
  tests with the latest verdict and the environment it ran on, and the validation findings on those
  elements. For a PlanningItem also its parent/children, `achieves`, evidence, claim and open questions,
  `requirements` (each achieved requirement's full text, `breakdownAdr` and `derivedFrom` ancestors),
  `why` (the safety and cybersecurity goals behind them with `safeState`, the hazardous events and threats behind
  those, and the Decision text of each `breakdownAdr`),
  `ancestors` (their text), `design` (the elements satisfying them, with their `implementedBy:` paths) and
  `hazards` (suspect links, protected paths among those files, the claim lease), each within its own share
  of `max_bytes`. The output never exceeds `max_bytes`; `truncated` says what was left out. Prefer it to
  several show/trace/links calls. A `[repos]` peer element is briefed read-only (tagged `"repo"`):
  nothing upstream, and downstream the local elements linking to it. Same data as
  `syscribe context --format json`.
- `scaffold {kind, name, …}` — create a `feature`, a `configuration` or a `parameter` that is right the first time
  (free derived `FEAT-*` id, valid `CONF-*` id and stage, ordered binding window); previews unless `dry_run` is
  false and refuses a scaffold that adds an error. Returns the guarded-write result with `kind`, `target`, `files`.
  Arguments per kind — feature: `name`, `under` (package or group feature), optional `group` (groupKind of its
  children: optional | alternative | or), `mandatory`, `id` (else derived). configuration: `name` is the `CONF-*`
  id; optional `from` (the base Configuration), `stage` (a real stage, not earlier than the base's),
  `feature_model` (inferred when the project has one), `under` (the package for the file), `display_name`,
  `select` (feature -> selected). parameter: `under` (the feature it belongs to) and `name`, optional `type`,
  `unit`, `range`, `enum_values`, `default`, `required`, `stage` (earliest binding stage) and `latest` (latest
  binding stage). The older spellings `feature` (for `under`) and `param_stage` (for `stage`) of a parameter are
  still accepted. Same data as `syscribe new --json`.
- `health {}` — one cheap project summary for a status bar (errors, warnings, orphan and unverified
  requirements, stale evidence, failing Configurations, overall status, click-through commands), kept per model
  version. Same data as `syscribe health --json`.
- `timeline {configuration}` — the derivedFrom chain root first with what each stage decided, the effective
  values with provenance (source and stage) and what is still open. Same data as `syscribe timeline --json`.
- `bind {configuration, target, value, dry_run?}` — write one parameterBindings value or features selection into
  a Configuration, checked first (range, enumeration, unit, stage window, narrowing); previews unless `dry_run` is
  false and refuses a change that adds an error, except a configuration-validity error (`E216`–`E220`, `E244`): that
  change is written and the error listed in `newErrors` (`gating: false`), so make the next selection and validate.
  Returns the guarded-write result with `target`, `previous`, `stage`.
- `change_impact {element, set?, parameter?}` — which Configurations change validity or projection if a feature,
  constraint or parameter range were edited as proposed; evaluated on a candidate copy, nothing written. Same data
  as `syscribe change-impact --json`.
- `children {of?, view?, offset?, limit?}` — one page of a tree node's direct children with id, type, status, file and
  counters (children, derived children, verifying tests, errors, warnings; for a package those of its subtree);
  `view=configurations` is the Configuration tree along `derivedFrom` and `subConfigurations`. `nextOffset` is null
  on the last page. A `[repos]` peer element has no children here; it comes back as `element` (tagged `"repo"`)
  with the local elements linking to it under `linkedFrom`. Same data as `syscribe children --json`.
- `explain_feature {feature, from?, select?}` — why a feature is forced on/off, free or in conflict for a partial
  selection (the choices and constraints behind it, with kind, declaring feature and file) and what would have to
  change to select it; read-only. Same data as `syscribe explain-feature --json`.
- `propagate {from?, select?, stage?}` — forced-on / forced-off / free features for a partial feature
  selection, whether it can be completed (else the smallest clashing choices and the constraints they clash
  with), the products that remain and one completion; read-only. `from` seeds the choices from a
  Configuration (the result then equals `configure`), `select` adds or overrides single choices, `stage`
  leaves features bound at another stage out of the lists (marked deferred). Same data as
  `syscribe propagate --json`.
- `steps {item, open?}` — a PlanningItem's child items as a tree with status, owner, claim, blockers,
  open questions and a roll-up of leaves done; parent/leaf disagreements are `hints`, not findings.
- `due {asOf?}` — the agenda of recurring checks (`recurs:`) and expiry dates as of a date (default today): last done, next due, state, days left; read-only. Same data as `syscribe due --json`. Use it instead of computing dates.
- `next_item {limit?}` — the PlanningItem to take next (unclaimed, unblocked, leaf; the most pressing
  effective `priority` first, GH #622, then unclaimed `in_progress`, then id; each item carries `priority`,
  `effectivePriority`, `raisedBy`, `raisedVia`), each candidate's hazards, and every item not offered with the reason; an item whose claim is older
  than `[agents] claim_ttl` is offered with `expiredClaim`. Ownership is the CLI `claim`, never a tool. Same data as `syscribe next --json`.
- `done_check {item}` — whether a PlanningItem may be called done and exactly what is missing (steps,
  questions, blockers, evidence, acceptance criteria, validate, gates, trace-code; `handoff` when the policy reserves `done`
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
- `log {element?, by?, since?, unattributed?, limit?, item?}` — the model's history as git records it: commits
  with author, date, the syscribe command, actor and reason (the trailers a `commit` write leaves) and,
  for one `element`, what each commit changed in it. `unattributed` lists commits without the trailers
  (hand edits); `item` lists the commits a PlanningItem names as `evidence: - commit:`; `by` filters by
  author or `Syscribe-Actor`. Same data as `syscribe log --json`.
- `changes {from, to?, types?, package?}` — the element-level difference between two git revisions
  (or a revision and the working tree): added/removed/moved/modified elements, status transitions,
  links and evidence added or removed, references that broke or were repaired. Same data as
  `syscribe changes --json`.
- `reload {}` — re-read the model from disk now (normally unnecessary: the
  server reloads automatically on file changes, see **Live reload**).

## Read tools — authoring helpers

- `tool_help {tool?}` — help on the server's tools, read-only and advertised under every profile. With
  no `tool`: every tool of the server (also those outside the active profile) with its `group`, whether
  this session `advertised` it and a one-line `summary`, plus the active `profile` and the groups. With
  `tool`: its `description`, its entry of this page (`help`, with the shared write-tool notes for a
  write tool) and its full `inputSchema`. An unknown name is a tool error listing the closest names.
- `describe_type {type?}` — a type's frontmatter schema (fields + enum domains).
- `template {type}` — a ready-to-edit frontmatter skeleton.
- `explain_finding {code}` — what a validation code means and how to fix it.
- `check_ref {ref}` — whether a reference resolves (and to what).
- `next_id {prefix, reserve?, count?, by?}` — the next free stable id for a prefix (`REQ-FX` -> `REQ-FX-004`),
  skipping reserved ids. `reserve: true` records the id(s) (`count` consecutive ones, 1-1000, default 1)
  with `by` and the time, so no later `next_id` or CLI `next-id` hands them out until an element with the
  id exists, they are released (`next-id --release <id>`) or they expire (`[ids] reservation_ttl`, default
  24h); returns `ids` (and `id`, the first). Use it when other agents may allocate ids at the same time. It
  writes only the reservation store (outside the model, never committed).
- `coverage {repos?}` — verification coverage: verified count, unverified leaves, parents missing an
  integration test, and the active TestCases no PlanningItem's evidence names
  (`testCasesWithoutPlanningEvidence`). `repos: true` adds the peer requirements local elements reference
  (`verifies:`, `satisfies:`, `derivedFrom:`, `refines:`), graded on local evidence only and tagged
  `"repo"`, plus a `peerRequirements` list (the CLI `coverage --repos`).

## Read tools — variability (feature model / projection)

- `features {feature?}` — the feature model, or one feature's card.
- `feature_check {deep?}` — feature-model validation (with optional SAT-deep).
- `configure {config}` — a Configuration's completability + forced/free features.
- `project {config}` — a variant's active elements + projected validation.
- `diff_configs {a, b}` — elements active only in A vs only in B.
- `why_active {ref, config}` — whether/why an element is active in a variant.

## Read tools — large-model overview & search

These mirror the CLI corpus commands of the same name (`--json` output).

- `stats {group_by?, where?, status?, tag?, config?, repos?}` — per-facet histograms (status, reqDomain,
  silLevel, asilLevel, package, tags) plus coverage and orphan rollups; the fast first look at a large
  requirement set. `group_by` re-keys the primary histogram by a facet crossed with top-level package;
  `config` takes a Configuration or comma-separated FeatureDef qualified names; `repos: true` computes the
  coverage rollup over the `--repos` view (adds `coverage.peerRequirements`).
- `digest {where?, status?, tag?, config?, limit?, offset?}` — one compact row per
  Requirement (`{id, name, status, reqDomain, sil?, asil?, text, verified}`), paginated (narrow with
  `stats`, then page rows here).
- `search_text {query, type?, status?, config?, limit?}` — BM25 full-text search
  over element body + name, best-first with a snippet marking the hit (use `search` to match
  identifiers). With `[repos]` configured, matching peer elements are included, each ranked in its
  own repository's corpus and carrying `"repo"`.
- `summarize {scope?, depth?, no_cache?, config?}` — bottom-up per-package rollup: count, status
  split, TF-IDF "about" terms and one-line extracts of representative requirements. Deterministic and
  extractive (not an LLM summary), content-hash cached (`no_cache` recomputes).
- `topics {type?, top?, config?}` — distinctive per-package keywords (TF-IDF), demoting vocabulary
  common to every package; deterministic and offline.
- `clusters {k?, type?, config?}` — topical k-means clusters (TF-IDF cosine) across packages;
  deterministic (fixed initialisation) and offline (no neural embeddings).

## Read tools — suspect links & release baselines

- `suspect_list {include_unbaselined?}` — suspect trace links (the `W090` set: a baselined link whose
  target changed since review) and, by default, links with no baseline yet. Each entry gives the source
  (id + qname), target ref and link kind; `implementedBy: path#symbol` code symbols (kind
  `implementedBy`) whose source changed since baselined, or that have no baseline, are included.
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

- `coverage_matrix {by?, config?, status?, tag?, gaps_only?, linked_only?, limit?, offset?, repos?}`
  — the Requirement × Configuration grid (per-cell passing/covered/gap/na) + rollup, from ingested
  results (matches `matrix --json`). `by: "environment"` gives the Requirement × TestEnvironment
  verification matrix instead. `repos: true` adds rows for the peer requirements local elements
  reference, graded on local evidence (the CLI `matrix --repos`; not with `by`).
- `coverage_gaps {config?, status?, class?}` — the actionable subset:
  `uncovered` / `failing` / `unverified-claim` (`W010`/`W015`/`W029`).
- `evidence {ref}` — a requirement's verification chain with ingested verdicts.
- `results_transfer {config, test?}` — evidence transfer across variants (ADR-SYS-EVXFER-001): every result
  record of another Configuration judged for `config` — `transferred` (credited, or shown without credit and
  why) or `refused` with the reason (the first differing slice member by qualified name, a staged
  Configuration, an integrity level above `[results] transfer_max_asil/sil/dal`, `transferable: false`, a
  direct record present, a verdict that does not transfer). Each row carries `transferredFrom` and
  `direct: false`. `mode` is `[results] transfer` (`off` | `report` | `credit`); with `off` nothing counts.
  With transfer on, `global` lists the config-less evidence of `config`'s TestCases with `source: global`
  and `state` `counted` or `withheld` (a global pass counts only when the TestCase's slice is the same in
  every complete Configuration, ADR-SYS-EVXFER-002; `reason` names the first differing member). `test`
  narrows to one TestCase (id, qualified name or extRef). Read-only; matches
  `results transfer --config <C> --json`.
- `knockout {subjects?, under?, config?, all_configs?, detectors?, findings?, rings?, slack?, max_subjects?, timeout_s?}` —
  knockout screen of design values and feature parameters (GH #585, ADR-SYS-KNOCKOUT-001): change one value at a
  time in memory (near ±10 %, far ×2/×0.5 and range bounds, knockout 0/−v; booleans negated, enumerations every
  other literal) and grade it by which in-process checks notice — constraints, budgets, the Configuration's
  `parameterConstraints`, executable scenarios (plants are not run here), and with `findings` the validation
  findings. Grades: `killed`, `loose`, `exported`, `mentioned-only`, `unnoticed`, `not-screened`; each subject lists
  the detectors with the first probe that flipped them, the bracket (`slack` bisects it to the flip point),
  mentions, exported build variables and unwired literal copies in machines, scenario steps and linked
  constraints. `subjects` are `<Elem>.<attr>` or `<Feature>.<param>`; empty screens the whole lens (`under` a
  package). `rings` is near, far or all. Read-only (nothing recorded; recording is `knockout --record`); capped
  at `max_subjects` (200) and `timeout_s` (60), the rest `not-screened` with `truncated: true`. Same data as
  `knockout --json`.
- `req_lint {targets?, statuses?, enable?, only?, show_waived?, ears?}` — requirement quality lint (GH #586):
  `{findings, enabled, configProblems, requirements}` with the rows of `req-lint --json` (W110–W119: vague term,
  escape clause, placeholder, must/should, two shall, unitless bound, undefined acronym, avoided word, EARS
  mismatch, W119 waiver problems) over the obligation sentences of native Requirements, every status by default; W114
  and W116 are opt-in (`enable`). A word inside a glossary Term is not reported as vague. `ears: true` adds
  `sentences` and `earsCounts`. Read-only; waive a finding with `update_element` on `lintWaivers:` (`code`, `reason`,
  `match?`, `item?`). Same data as `req-lint --json`.
- `glossary {word?, uses?, candidates?}` — the project glossary (`Term` elements, and entries of a
  `type: Glossary` sheet, with `[repos]` peer Terms mounted by `repoImports:`): every term, the Term that
  defines (by name, synonym, acronym or id) or avoids `word` with its role (with `uses: true`, the
  requirements whose text uses it), or the `candidates` (undefined acronyms and vague words, counted).
  Read-only; create Terms with `create_element`. Same data as `glossary --json`.
- `requirement_coverage {config?, only?, min_states?, min_transitions?, min_guards?, min_score?, mutate?, repos?}` —
  executable evidence per requirement (GH #344): the active TestCases whose subject is a state machine, action or
  composite have their scenarios run in-process, and each requirement is graded `executable` | `executable-weak` |
  `descriptive-only` | `unverified` | `not-applicable` | `budget-pass` | `budget-fail` (an analysis requirement graded by
  its `budgetChecks`), with its scenarios, the coverage of the machines that carry it, mutation scores and the
  scenarios that claim it without exercising what satisfies it. `config` projects first (needed when machines use
  feature parameters); `min_*` are the percentages below which evidence is weak; `mutate` computes mutation scores now
  instead of reading those `mutate --record` kept. `repos: true` adds the peer requirements local elements reference,
  graded on local evidence and tagged `"repo"` (`requirement-coverage --repos`). Matches `requirement-coverage --json`.
- `exec_coverage {config?, only?, min_states?, min_transitions?, min_guards?, min_score?, mutate?}` — the same
  evidence per software/hardware element (GH #333): executable itself or which executable parts model it, the
  `models:` correspondence findings naming it, the scenarios that exercise it, mutation scores, and how the
  requirements it satisfies are verified (matches `exec-coverage --json`).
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
  error), or an ad-hoc `Features::A,Features::B` set; `sort` is `directory` (default,
  the walker's file order) | `asc` | `desc` by qualified name, for the requirement list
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

`create_element`, `update_element`, `move_element`, `delete_element`, `question`, `bind` and `scaffold` also
take `by` (an actor id), `reason`, `commit` (commit exactly the files the write changed, with `by` as author and
`Syscribe-*` trailers; also on when `[provenance] commit = true`) and `expect_hash` (a `contentHash` from
`get_element`; the write is refused if the file has changed since). A committed write returns `commit`;
a failed commit leaves the write in place and returns `commitError`. `apply_changes` does not take them.

When the project declares an `[agents]` policy (`syscribe policy`), every write tool is held to it: a
`protected_paths` match, a `human_only_status`, an answer to a question reserved to a person (`human_only_answers`,
or a question's own `answerBy: human` — this one applies even without `[agents]`), or a PlanningItem set `done` before `require_before_done`
holds (including one leaving an acceptance criterion unmet, `E737`), or a removed or reworded PlanningItem acceptance criterion (an agent may add criteria, GH #624) is refused with the rule named (protecting `.syscribe/**` also refuses recorded-results writes unless `[agents] sidecar_writers` names the writer; `help policy`), in each operation of an `apply_changes` batch too. There is no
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
waived entry commits). A PlanningItem `priority:` outside `urgent`, `high`, `medium`, `low`
(`E729`, GH #622) is gating too: it would silently reorder `next`. On an element of a type
declared in `[types]` a missing identity or required field (`E004`), an ill-typed declared value
(`E770`) and a link the type does not admit (`E771`) are gating, as `set custom.<f>=` refuses them;
a built-in element's `E004` is not (ADR-SYS-USERTYPE-001). An element an unwaived evidence `ref` names is a referrer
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
  (the same operations as the browser's Edit mode). `edit` is one of
  `{"op": "add", "parent"?, "name", "groupKind"?, "mandatory"?}`, `{"op": "remove", "feature", "subtree"?}`,
  `{"op": "rename", "feature", "name"}`, `{"op": "setGroup", "feature", "groupKind"}`,
  `{"op": "setMandatory", "feature", "mandatory"}`, `{"op": "setAbstract", "feature", "isAbstract"}`,
  `{"op": "move", "feature", "newParent"?}`, `{"op": "addConstraint"|"removeConstraint", "feature", "kind", "target"}`,
  `{"op": "setParameter", "feature", "parameter"}`, `{"op": "removeParameter", "feature", "name"}`,
  `{"op": "removeBinding", "configuration", "feature", "name"}`,
  `{"op": "setStatus", "feature", "status"}` (`proposed`/`active`/`deprecated`/`retired`; `active` drops the key and,
  with `proposed`, any `replacedBy:`), `{"op": "setReplacedBy", "feature", "replacedBy": [...]}` (a deprecated or retired
  feature only, `E258`; an empty list drops it; ADR-SYS-FEATLIFE-001), or a returned `undo` (`{"op": "restore", "files"}`).
  `featureDelta` says what the edit does to the model's validity (newly dead or
  false-optional features, a model made void, configurations made invalid); an edit that
  makes it worse is not written without `accept_worse:true` (`needsConfirmation`). A
  commit returns `undo`, the edit that reverses it. A parameter that a configuration binds is not removed until
  `removeBinding` has removed its bindings. A rename or move rewrites every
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
- `ingest_results {format?, path?, content?, config?, dry_run?}` — parse a `cargo-json` or
  `junit` report and merge it into the `.syscribe/results.json` verdict sidecar
  (replaces the function-level verdicts, keeps any session-log ones); dry-run
  returns the verdict delta. `config` stores the verdicts as that Configuration's evidence
  (like `ingest-results --config`); without it they are global, and in a model with two or more
  complete Configurations the result carries a `notice` giving how many matched TestCases vary
  between products (with `[results] transfer` on, their global pass counts for no product;
  ADR-SYS-EVXFER-002).
- `suspect_accept {source, target, dry_run?}` — baseline one reviewed trace link
  (capture the target's content hash into the source's `traceBaselines:`, or,
  for a plugin, annotated-source or SysML v2 element with no file of its own,
  into its anchor `_index.md`'s `elementBaselines:`, keyed by its qualified name);
  a cleared link's `W090` is reported under `resolvedWarnings`. `source`/`target`
  take a stable id or qualified name; `target` may also be an anchored requirement
  item the source's body cites (`REQ-X#slug`, baselining that item only; a by-number
  `REQ-X#5` is refused) or an `implementedBy:` entry `path#symbol` of the source, as
  written, baselining that code symbol's source text.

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
