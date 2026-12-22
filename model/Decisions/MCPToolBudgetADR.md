---
type: ADR
id: ADR-SYS-MCP-003
name: "The MCP tools/list is kept small by lossless schema compaction, a per-tool description budget with on-demand help, and opt-in tool profiles; no dispatcher"
status: proposed
tags:
  - mcp
  - llm
  - tooling
---

## Context

`ADR-SYS-MCP-001` chose a curated surface of about 13 tools and made token efficiency a design
constraint. The surface has since grown to 85 tools. A client that loads every tool definition
at session start pays for all of them on every session (GH #621).

### Measurement

`tools/list` was read from `syscribe -m model mcp --no-watch` (initialize,
`notifications/initialized`, `tools/list` over stdio, as `tests/mcp_lifecycle.rs` does) on
2026-12-22 and measured as compact JSON.

| Quantity | Size |
|---|---|
| Whole `tools/list` result, 85 tools | 78,299 chars (78,412 bytes on the wire), about 21k tokens |
| Tool names | 859 chars |
| Tool `description`s | 30,478 chars (39 %) |
| `inputSchema`s | 39,882 chars (51 %) |
| `annotations` | 3,309 chars (4 %) |
| `outputSchema` | none |
| Property descriptions inside the schemas | 15,715 chars over 301 properties |
| `"$schema": "https://json-schema.org/draft/2020-12/schema"` on each of 83 schemas | 4,731 chars |
| `["T","null"]` type unions for `Option<T>` (schemars) | 2,008 chars |
| `format: uint`/`int32`/`double`/… on numbers | about 580 chars |
| Shared write parameters (`by`, `commit`, `reason`, `expect_hash`) and `config`/`repos` repeated with their prose | 5,879 chars of property description |
| Tool descriptions longer than 300 chars | 48 of 85, 10,341 chars beyond the 300th |

The largest tools:

| Tool | Total | Description | Schema | Properties |
|---|---|---|---|---|
| `scaffold` | 3,247 | 640 | 2,495 | 25 |
| `knockout` | 2,436 | 917 | 1,432 | 10 |
| `requirement_coverage` | 1,996 | 680 | 1,215 | 8 |
| `get_element` | 1,877 | 1,231 | 556 | 4 |
| `edit_feature` | 1,849 | 565 | 1,168 | 3 |
| `create_element` | 1,806 | 315 | 1,373 | 10 |
| `req_lint` | 1,762 | 828 | 847 | 6 |
| `bind` | 1,759 | 507 | 1,144 | 8 |
| `question` | 1,706 | 391 | 1,203 | 10 |
| `context` | 1,654 | 1,077 | 489 | 3 |

The 85 tools fall into these groups (sizes are today's):

| Group | Tools | Size | Members |
|---|---|---|---|
| core | 26 | 23,843 | `search`, `get_element`, `list_by_type`, `tree`, `children`, `neighbors`, `follow`, `trace`, `impact`, `context`, `check_ref`, `next_id`, `template`, `describe_type`, `explain_finding`, `validate`, `validate_element`, `gates`, `coverage`, `health`, `owners`, `create_element`, `update_element`, `move_element`, `delete_element`, `apply_changes` |
| planning | 7 | 6,634 | `next_item`, `steps`, `questions`, `question`, `done_check`, `log`, `changes` |
| evidence | 16 | 19,758 | `coverage_matrix`, `coverage_gaps`, `evidence`, `requirement_coverage`, `exec_coverage`, `knockout`, `trace_export`, `results_transfer`, `ingest_results`, `suspect_list`, `suspect_accept`, `link_review_list`, `link_types`, `req_lint`, `glossary`, `trace_code` |
| variability | 15 | 13,944 | `features`, `feature_check`, `configure`, `project`, `diff_configs`, `why_active`, `explain_feature`, `edit_feature`, `bind`, `scaffold`, `binding_times`, `change_impact`, `propagate`, `residual`, `timeline` |
| diagrams | 4 | 2,184 | `render_diagram`, `generate_view`, `diagram_coverage`, `lint_docs` |
| overview | 11 | 9,106 | `stats`, `digest`, `summarize`, `clusters`, `topics`, `search_text`, `graph_query`, `run_report`, `meta`, `export_sysml`, `sysml_submodels` |
| admin | 6 | 2,734 | `baseline_list`, `baseline_diff`, `baseline_verify`, `overlay_list`, `server_stats`, `reload` |

`core` is the set the server instructions' main sequence and the agent guide name (orient,
`next_id` → `template` → `create_element` → `validate_element`, `validate` and `gates` before
done). One defect was found on the way: `change_impact`'s
`$defs.ChangeImpactParameter.properties.set` is the boolean schema `true`, which
`REQ-TRS-MCP-043` forbids for top-level properties; the existing check does not look inside
`$defs`.

### What clients do

- **Claude Code** defers MCP tool definitions by default (tool search): only tool names and
  server instructions load at session start, and Claude loads a definition when a task needs it.
  It imposes no per-server tool cap. A description of a tool loaded upfront is cut at 4,096
  characters, one loaded through tool search at 16,384; the search matches the start of the
  description. A server can ask for a tool to load upfront with `_meta."anthropic/alwaysLoad"`.
  Source: [Claude Code — MCP, "Scale with MCP tool search"](https://code.claude.com/docs/en/mcp).
- **GitHub Copilot CLI** also defers MCP tools, but only on supported models (Claude
  Haiku 4.5+/Sonnet 4+/Opus 4+, GPT 5.4+) and only above about 30 tools; on other models every
  definition loads upfront, which is the case in GH #621. A server entry can set
  `deferTools: auto|never`. Tools can be limited with `--available-tools`, `--allow-tool` /
  `--deny-tool` (`Server(tool)`), and a `tools` list on the server entry of `mcp-config.json`
  (`["*"]` for all). Sources: [Copilot CLI tool search](https://docs.github.com/en/copilot/concepts/agents/copilot-cli/tool-search),
  [Allowing tools](https://docs.github.com/en/copilot/how-tos/copilot-cli/use-copilot-cli/allowing-tools),
  [Configure Copilot CLI](https://docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/configure-copilot-cli),
  [Configure MCP servers](https://docs.github.com/en/copilot/how-tos/copilot-on-github/customize-copilot/configure-mcp-servers).
- **VS Code (Copilot Chat)** caps a chat request at 128 tools across all servers and lets the
  user turn tools off in the tools picker; above a threshold it groups tools into "virtual
  tools" (`github.copilot.chat.virtualTools.threshold`). The portable MCP configuration takes a
  `tools` list (`["*"]` for all). Sources: [VS Code MCP configuration reference](https://code.visualstudio.com/docs/agents/reference/mcp-configuration.md),
  [Zuplo: VS Code MCP compatibility](https://zuplo.com/learn/mcp/compatibility/clients/vs-code),
  [Postman MCP server note on the 128 limit](https://github.com/postmanlabs/postman-mcp-server/pull/35/files).
- **Cursor** sends at most 40 tools in total to the agent and drops the rest; users disable
  tools per server in its settings. Sources: Cursor forum, [Tools limited to 40 total](https://forum.cursor.com/t/tools-limited-to-40-total/67976),
  [About limitation of the number of MCP tools](https://forum.cursor.com/t/about-limitation-of-the-number-of-mcp-tools/107844).
  With 85 tools, a Syscribe server in Cursor today loses most of its surface, in an order
  Syscribe does not control.

So client-side filtering exists in Copilot CLI, VS Code and Cursor, but each user must name the
tools by hand, and nothing on the client side makes the definitions themselves smaller.

### The MCP specification (2025-11-25)

- `tools/list` supports cursor pagination. Pagination does not reduce cost: a client that loads
  all tools follows `nextCursor` to the end.
- The `tools` capability may declare `listChanged`, and a server that does SHOULD send
  `notifications/tools/list_changed` when its list changes. Syscribe declares `tools: {}` today.
- `inputSchema` defaults to JSON Schema 2020-12 when `$schema` is absent, so the `$schema`
  member on every tool carries no information.
- `annotations` (`readOnlyHint`, `destructiveHint`, …) and `outputSchema` are optional.
  Syscribe sends no `outputSchema`, and this ADR does not add one, since it would only add bytes.

Source: [MCP specification 2025-11-25, Tools](https://modelcontextprotocol.io/specification/2025-11-25/server/tools).

## Decision

Three measures, applied in this order. The first two apply to every tool and every client. The
third is opt-in.

### 1. Lossless schema compaction (all tools)

`list_tools` passes every `inputSchema` through one compaction pass before it is sent:

- the top-level `$schema` member is removed (2020-12 is the default);
- a `"type": ["T", "null"]` union becomes `"type": "T"`, since an omitted optional argument
  means the same thing and `serde` still accepts an explicit `null`;
- `format` values that only restate the Rust integer or float width (`uint`, `uint32`, `int64`,
  `double`, …) are removed; `minimum` stays;
- a boolean schema anywhere in the tree, `$defs` included, becomes an object schema (`{}` for
  `true`), which closes the `change_impact` defect under `REQ-TRS-MCP-043`.

The pass is one function over the generated JSON, not per-type `schemars` attributes, so a new
tool gets it without anyone remembering to. Saving: 7,321 chars (9 %), giving about 70,978.

### 2. Description budget, with the detail moved to `tool_help`

- A tool `description` is at most 300 characters. It states what the tool returns and when to
  use it, with the words a search would match at the start (Claude Code's tool search reads only
  the start).
- A property description is at most 100 characters. The shared write parameters (`by`,
  `commit`, `reason`, `expect_hash`, `dry_run`) and `config`/`repos` use one fixed short
  description each, defined once in code.
- The detail removed from descriptions (option lists, edge cases, field-by-field output
  shapes, GH and requirement references) goes to the tool's entry in `prompts/help/mcp.md`,
  which already documents every tool and is test-checked for completeness.
- A new read-only tool `tool_help {tool?}` serves that page on demand: with no `tool` it lists
  every tool of the server (including any outside the active profile), its group and one line;
  with `tool` it returns that tool's help entry and full input schema.

Estimated result with measure 1: about 53,600 chars for all 85 tools plus `tool_help` (a 32 %
cut, about 14k tokens). The estimate truncates today's text at sentence boundaries; rewritten
text will land close to it.

### 3. Opt-in tool profiles

- `syscribe mcp --tools <spec>` and `[mcp] tools = "<spec>"` in `.syscribe.toml` choose which
  tools `tools/list` advertises. `<spec>` is a comma-separated list of profile names, group
  names and tool names: `core`, `standard` (`core` + `planning`), `all`, the groups of the table
  above, or single tools (`core,variability,trace_export`). The command-line flag overrides the
  configuration.
- The default is `all`, so a server started as today advertises the same tools as today, only
  smaller.
- `tool_help` and `reload` are always advertised. `--read-only` still removes the write tools
  from any profile.
- A call to a tool outside the active profile returns a tool error naming the tool's group and
  the `--tools` / `[mcp] tools` setting that enables it. It is not run. Client permission rules
  name tools one by one, and running an unadvertised tool would bypass them.
- The server instructions are generated from the active profile: they name only advertised
  tools, and, when the profile is not `all`, say that `tool_help` lists the others and how to
  enable them.
- An unknown name in `<spec>` is a start-up error for `--tools` and a warning for
  `[mcp] tools`, which then falls back to `all`.

Estimated size with measures 1 and 2: `core` 26 tools, about 15,800 chars (80 % below today);
`standard` 33 tools, about 21,000 chars (73 % below today). Both fit Cursor's 40-tool cap.

### 4. Size budget, enforced by a test

A test builds the tool list in process (`SyscribeMcp::tool_router().list_all()` through the
same `list_tools` path, compaction included) and fails when:

- the compact JSON of the `all` list exceeds 56,000 bytes;
- the `core` list exceeds 17,000 bytes or 30 tools, or `standard` exceeds 40 tools;
- any one tool exceeds 2,600 bytes;
- any tool `description` exceeds 300 characters or any property description exceeds 100;
- any schema still has `$schema`, a `"null"` type member, or a boolean schema.

A new tool then has to fit, by trimming itself or another tool, or by raising the budget in a
reviewed change.

## Consequences

- Every client gets the 32 % cut without configuration, Claude Code and Copilot CLI on
  deferring models included (their search reads shorter, front-loaded descriptions).
- Users of Cursor, VS Code with many servers, and Copilot CLI on non-deferring models can go
  to 4–6k tokens with one flag, and choose which 26–33 tools they keep instead of the client
  cutting the list arbitrarily.
- Every tool keeps its own name, schema and annotations, so per-tool client permissions and
  `readOnlyHint` keep working.
- The detail an agent needs for an unusual argument is one `tool_help` call away. That costs a
  round trip the long description did not.
- Writing a tool now means writing two texts: the 300-character description and the help entry.
  The budget test enforces the first, the existing `every_advertised_tool_is_documented` test
  the second.
- The group of each tool becomes part of the documented interface. Moving a tool between groups
  changes what a `--tools core` user sees.
- Measure 1 changes the JSON clients receive but not what they may send.

## Alternatives considered

- **Schema compaction only.** About 9 %. Necessary, but does not answer GH #621.
- **Profiles only, descriptions unchanged.** `core` would still be about 23,800 chars, and the
  default (`all`) user gets nothing.
- **A dispatcher** (`call_tool {name, args}` plus a catalogue) behind which the 59 non-core
  tools sit. With `core` it comes to about 21,000 chars, close to the `standard` profile, but
  the hidden tools lose their schemas, their `readOnlyHint`/`destructiveHint`, and per-tool
  client permissions (a deny rule on `suspect_accept` would no longer apply). Splitting it into a
  read and a write dispatcher recovers the annotation but not the rest. Rejected.
- **Default profile `core` or `standard`.** The smallest default, but tools that agent prompts
  and the server instructions of today name (`coverage_matrix`, `features`, `suspect_list`, …)
  disappear without notice for Claude Code users, who pay almost nothing for them because of
  deferral. Left as open question 1.
- **Dynamic enabling** (`enable_tools {group}` and `notifications/tools/list_changed`). Keeps a
  small start and full reach in one session, but client support for `tools/list_changed` varies
  and a client that ignores it shows an enabled tool only in the next session. Left as open
  question 4.
- **`tools/list` pagination.** Clients that load everything follow every page, so nothing is
  saved.
- **Marking core tools `_meta."anthropic/alwaysLoad"`.** Claude Code only, and it moves cost the
  other way (definitions loaded upfront). Not adopted.
- **Removing tools.** Each tool exists because a workflow needed it (`ADR-SYS-MCP-002` and
  later issues). Merging near-duplicates (`coverage`/`coverage_gaps`/`coverage_matrix`,
  `search`/`search_text`) may follow, but it changes behaviour and needs its own decision.

## Open questions

1. **Default profile.**
   - (a) `all`: same tools as today, 32 % smaller.
   - (b) `standard` (`core` + `planning`, 33 tools): 73 % smaller, fits Cursor; other tools need
     `--tools`.
   - (c) `core` (26 tools): 80 % smaller.

   *Recommended: (a).* Claude Code and Copilot CLI on current models already defer the
   definitions, so a smaller default saves them little and removes tools their prompts use. The
   docs and `--print-instructions` should recommend `--tools standard` for Cursor and for
   clients that load everything.
2. **Members of `core`.**
   - (a) The 26 of the table: the instruction sequence, navigation, validation and the five
     generic write tools.
   - (b) (a) without `delete_element`/`apply_changes`/`move_element` (rare in agent sessions;
     23 tools).
   - (c) (a) plus the planning tools (that is, `core` = `standard`).

   *Recommended: (a).* The write set stays whole, so a `core` agent can make every change the
   instructions describe. `standard` adds the PlanningItem workflow.
3. **Where the profile is set.**
   - (a) Both `--tools` and `[mcp] tools`, the flag winning.
   - (b) `--tools` only: the client's server entry carries it.
   - (c) `[mcp] tools` only.

   *Recommended: (a).* The flag fits a per-client choice (Cursor versus Claude Code on the same
   repository), and the configuration fits a project that wants one surface for every client.
4. **Reaching a tool outside the profile in a running session.**
   - (a) No: the call returns an error that says how to enable the tool (next session).
   - (b) An `enable_tools {group}` tool with `listChanged: true` and
     `notifications/tools/list_changed`.
   - (c) A read-only dispatcher for unadvertised read tools.

   *Recommended: (a)* for now. (b) can be added later without changing anything decided here,
   once client support for `tools/list_changed` has been checked.
5. **Byte budget.**
   - (a) `all` ≤ 56,000 bytes, `core` ≤ 17,000 bytes and ≤ 30 tools, `standard` ≤ 40 tools,
     each tool ≤ 2,600 bytes, description ≤ 300 chars, property description ≤ 100 chars.
   - (b) Per-tool and per-description caps only, no total.
   - (c) A tighter total (≤ 48,000 bytes), which needs `scaffold`, `knockout` and
     `requirement_coverage` reshaped as well.

   *Recommended: (a).* It holds the gain and leaves about 5 % headroom; the total is what makes
   a new tool pay for itself.
6. **`scaffold` (25 properties, the largest schema).**
   - (a) Keep one tool, budgeted like the others (about 2,300 bytes after measures 1–2).
   - (b) Split into `scaffold_feature`, `scaffold_configuration`, `scaffold_parameter`.

   *Recommended: (a).* A split adds three descriptions and repeats the shared write parameters,
   for a total about as large.
