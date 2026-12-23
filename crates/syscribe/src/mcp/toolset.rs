//! The advertised tool set and its size (ADR-SYS-MCP-003, GH #621).
//!
//! - [`compact_schema`]: the lossless pass every `inputSchema` goes through before `tools/list`
//!   (REQ-TRS-MCP-052).
//! - [`GROUPS`] and [`Profile`]: which tools `--tools <spec>` / `[mcp] tools` advertise
//!   (REQ-TRS-MCP-054).
//! - The shared property descriptions (`D_*`) and the `tool_help` entries read from
//!   `prompts/help/mcp.md` (REQ-TRS-MCP-053).

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use rmcp::model::Tool;
use serde_json::{json, Map, Value};

// ── Shared property descriptions (REQ-TRS-MCP-053) ─────────────────────────────

/// `by` on a write tool.
pub(crate) const D_BY: &str = "Actor id; the commit author with `commit`.";
/// `reason` on a write tool.
pub(crate) const D_REASON: &str = "Why; goes in the commit message.";
/// `commit` on a write tool.
pub(crate) const D_COMMIT: &str = "Commit just the files this write changed.";
/// `expect_hash` on a write tool.
pub(crate) const D_EXPECT_HASH: &str = "contentHash from get_element; refuse if the file changed since.";
/// `dry_run` on a write tool.
pub(crate) const D_DRY_RUN: &str = "Preview only (default); false writes.";
/// `config` wherever a tool takes a Configuration.
pub(crate) const D_CONFIG: &str = "Configuration id or qualified name.";
/// `repos` wherever a tool can add `[repos]` peer elements.
pub(crate) const D_REPOS: &str = "With [repos]: also peer-repo elements, tagged `repo`.";

// ── Groups and profiles (REQ-TRS-MCP-054) ──────────────────────────────────────

/// Every tool's group. A tool belongs to exactly one (checked by a test).
pub(crate) const GROUPS: &[(&str, &[&str])] = &[
    (
        "core",
        &[
            "search", "get_element", "list_by_type", "tree", "children", "neighbors", "follow", "trace", "impact",
            "context", "check_ref", "next_id", "template", "describe_type", "element_types", "explain_finding", "validate",
            "validate_element", "gates", "coverage", "health", "owners", "create_element", "update_element",
            "move_element", "delete_element", "apply_changes",
        ],
    ),
    ("planning", &["next_item", "steps", "questions", "question", "done_check", "log", "changes", "due"]),
    (
        "evidence",
        &[
            "coverage_matrix", "coverage_gaps", "evidence", "requirement_coverage", "exec_coverage", "knockout",
            "trace_export", "results_transfer", "ingest_results", "suspect_list", "suspect_accept",
            "link_review_list", "link_types", "req_lint", "glossary", "trace_code",
        ],
    ),
    (
        "variability",
        &[
            "features", "feature_check", "configure", "project", "diff_configs", "why_active", "explain_feature",
            "edit_feature", "bind", "scaffold", "binding_times", "change_impact", "propagate", "residual", "timeline",
        ],
    ),
    ("diagrams", &["render_diagram", "generate_view", "diagram_coverage", "lint_docs"]),
    (
        "overview",
        &[
            "stats", "digest", "summarize", "clusters", "topics", "search_text", "graph_query", "run_report", "meta",
            "export_sysml", "sysml_submodels",
        ],
    ),
    ("admin", &["baseline_list", "baseline_diff", "baseline_verify", "overlay_list", "server_stats", "reload", "tool_help"]),
];

/// The named profiles and the groups each selects. `all` selects every tool.
pub(crate) const PROFILES: &[(&str, &[&str])] = &[("core", &["core"]), ("standard", &["core", "planning"])];

/// Tools advertised under every spec.
pub(crate) const ALWAYS: &[&str] = &["tool_help", "reload"];

/// The group `tool` belongs to.
pub(crate) fn group_of(tool: &str) -> Option<&'static str> {
    GROUPS.iter().find(|(_, members)| members.contains(&tool)).map(|(g, _)| *g)
}

fn group_members(group: &str) -> Option<&'static [&'static str]> {
    GROUPS.iter().find(|(g, _)| *g == group).map(|(_, m)| *m)
}

/// Which tools `tools/list` advertises: `--tools <spec>` or `[mcp] tools`.
#[derive(Debug, Clone)]
pub struct Profile {
    spec: String,
    /// `None`: every tool (`all`).
    tools: Option<BTreeSet<String>>,
}

impl Profile {
    /// Every tool: the default.
    pub fn all() -> Self {
        Self { spec: "all".into(), tools: None }
    }

    /// Parse a comma-separated list of profile, group and tool names; `known` is the server's tool names.
    /// An unknown name is an error that lists the valid ones.
    pub fn parse(spec: &str, known: &[String]) -> Result<Self, String> {
        let names: Vec<&str> = spec.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
        if names.is_empty() {
            return Err(format!("empty tool spec; {}", valid_names()));
        }
        let mut set = BTreeSet::new();
        let mut all = false;
        let mut unknown = Vec::new();
        for n in &names {
            if *n == "all" {
                all = true;
            } else if let Some((_, groups)) = PROFILES.iter().find(|(p, _)| p == n) {
                for g in *groups {
                    set.extend(group_members(g).unwrap_or_default().iter().map(|t| t.to_string()));
                }
            } else if let Some(members) = group_members(n) {
                set.extend(members.iter().map(|t| t.to_string()));
            } else if known.iter().any(|k| k == n) {
                set.insert(n.to_string());
            } else {
                unknown.push(*n);
            }
        }
        if !unknown.is_empty() {
            let candidates: Vec<&str> = ["all"]
                .into_iter()
                .chain(PROFILES.iter().map(|(p, _)| *p))
                .chain(GROUPS.iter().map(|(g, _)| *g))
                .chain(known.iter().map(String::as_str))
                .collect();
            let hint = crate::suggest::did_you_mean(unknown[0], candidates.iter().copied());
            return Err(format!("unknown tool profile, group or tool: {};{hint} {}", unknown.join(", "), valid_names()));
        }
        Ok(Self { spec: names.join(","), tools: (!all).then_some(set) })
    }

    /// The spec as given (normalised), e.g. `core,evidence`.
    pub fn spec(&self) -> &str {
        &self.spec
    }

    /// Whether this is `all` (every tool).
    pub fn is_all(&self) -> bool {
        self.tools.is_none()
    }

    /// Whether `tool` is advertised under this profile (before `--read-only`).
    pub fn selects(&self, tool: &str) -> bool {
        ALWAYS.contains(&tool) || self.tools.as_ref().is_none_or(|s| s.contains(tool))
    }
}

fn valid_names() -> String {
    format!(
        "valid: the profiles all, {}; the groups {}; or tool names (`syscribe help mcp`)",
        PROFILES.iter().map(|(p, _)| *p).collect::<Vec<_>>().join(", "),
        GROUPS.iter().map(|(g, _)| *g).collect::<Vec<_>>().join(", ")
    )
}

/// The profile from `--tools <spec>` (or `--tools=<spec>`) in `args`, else `[mcp] tools` in
/// `<model_root>/.syscribe.toml`, else `all`. An unknown name in `--tools` is an `Err` (exit 1); in
/// `[mcp] tools` it is reported on stderr and every tool is advertised.
pub fn profile_from(args: &[String], model_root: &Path, known: &[String]) -> Result<Profile, String> {
    let flag = args
        .iter()
        .position(|a| a == "--tools")
        .map(|i| args.get(i + 1).cloned().unwrap_or_default())
        .or_else(|| args.iter().find_map(|a| a.strip_prefix("--tools=").map(String::from)));
    if let Some(spec) = flag {
        return Profile::parse(&spec, known).map_err(|m| format!("mcp --tools: {m}"));
    }
    let Some(spec) = config_spec(model_root) else { return Ok(Profile::all()) };
    match spec.and_then(|s| Profile::parse(&s, known)) {
        Ok(p) => Ok(p),
        Err(m) => {
            eprintln!("warning: .syscribe.toml [mcp] tools: {m}; advertising every tool");
            Ok(Profile::all())
        }
    }
}

/// `[mcp] tools` from `.syscribe.toml`: a string spec or a list of names. `None` when absent.
fn config_spec(model_root: &Path) -> Option<Result<String, String>> {
    let text = std::fs::read_to_string(model_root.join(".syscribe.toml")).ok()?;
    let v: toml::Value = toml::from_str(&text).ok()?;
    let tools = v.get("mcp")?.get("tools")?;
    Some(match tools {
        toml::Value::String(s) => Ok(s.clone()),
        toml::Value::Array(a) => a
            .iter()
            .map(|x| x.as_str().map(String::from).ok_or_else(|| "a list entry is not a string".to_string()))
            .collect::<Result<Vec<_>, _>>()
            .map(|l| l.join(",")),
        _ => Err("expected a string such as \"standard\" or a list of names".into()),
    })
}

// ── Schema compaction (REQ-TRS-MCP-052) ────────────────────────────────────────

/// `format` values that only restate a Rust integer or float width.
const WIDTH_FORMATS: &[&str] = &["uint", "uint8", "uint16", "uint32", "uint64", "int", "int8", "int16", "int32", "int64", "float", "double"];

/// Keywords whose value is one schema.
const SCHEMA_KEYS: &[&str] = &[
    "additionalProperties", "items", "not", "if", "then", "else", "contains", "propertyNames",
    "unevaluatedProperties", "unevaluatedItems",
];
/// Keywords whose value is a list of schemas.
const SCHEMA_LIST_KEYS: &[&str] = &["anyOf", "oneOf", "allOf", "prefixItems"];
/// Keywords whose value maps names to schemas.
const SCHEMA_MAP_KEYS: &[&str] = &["properties", "patternProperties", "$defs", "definitions", "dependentSchemas"];

/// Compact one JSON Schema in place, losslessly: no `$schema`, no `"null"` member in a `type`
/// array (nor a `{"type":"null"}` branch of `anyOf`/`oneOf`), no width-only `format`, no
/// `"default": null`, and no boolean schema at any depth (`true` → `{}`, `false` → `{"not":{}}`).
/// Only schema positions are visited, so a boolean `default` or `enum` value is left alone.
pub(crate) fn compact_schema(schema: &mut Value) {
    match schema {
        Value::Bool(b) => *schema = if *b { json!({}) } else { json!({"not": {}}) },
        Value::Object(m) => compact_object(m),
        _ => {}
    }
}

fn compact_object(m: &mut Map<String, Value>) {
    m.remove("$schema");
    if m.get("default").is_some_and(Value::is_null) {
        m.remove("default");
    }
    if let Some(Value::Array(types)) = m.get_mut("type") {
        types.retain(|t| t != "null");
        if types.len() == 1 {
            let t = types.remove(0);
            m.insert("type".into(), t);
        }
    }
    if m.get("format").and_then(Value::as_str).is_some_and(|f| WIDTH_FORMATS.contains(&f)) {
        m.remove("format");
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(Value::Array(branches)) = m.get_mut(key) {
            branches.retain(|b| b != &json!({"type": "null"}));
            if branches.len() == 1 {
                if let Some(Value::Object(only)) = branches.pop() {
                    m.remove(key);
                    for (k, v) in only {
                        m.entry(k).or_insert(v);
                    }
                }
            }
        }
    }
    for key in SCHEMA_KEYS {
        if let Some(v) = m.get_mut(*key) {
            if let Value::Array(list) = v {
                // Draft-7 tuple `items`.
                list.iter_mut().for_each(compact_schema);
            } else {
                compact_schema(v);
            }
        }
    }
    for key in SCHEMA_LIST_KEYS {
        if let Some(Value::Array(list)) = m.get_mut(*key) {
            list.iter_mut().for_each(compact_schema);
        }
    }
    for key in SCHEMA_MAP_KEYS {
        if let Some(Value::Object(map)) = m.get_mut(*key) {
            map.values_mut().for_each(compact_schema);
        }
    }
}

/// `tool` with its `inputSchema` compacted.
pub(crate) fn compact_tool(mut tool: Tool) -> Tool {
    let mut v = Value::Object((*tool.input_schema).clone());
    compact_schema(&mut v);
    if let Value::Object(m) = v {
        tool.input_schema = Arc::new(m);
    }
    tool
}

// ── tool_help entries (REQ-TRS-MCP-053) ────────────────────────────────────────

/// The help page every entry is read from.
pub(crate) const HELP_PAGE: &str = include_str!("../../../../prompts/help/mcp.md");

/// What every write tool shares, appended to a write tool's entry.
pub(crate) const WRITE_NOTE: &str = "Write tool: `dry_run` defaults to true (returns the diff and the validation delta \
`newErrors`/`resolvedErrors`/`newWarnings`/`resolvedWarnings`; nothing is written); pass `dry_run: false` to write. A write \
that adds a gating error (an unresolved reference, a link-type error, a wrong-kind reference) is refused with `written: \
false` and a `reason`. `by`, `reason`, `commit` and `expect_hash` (where offered) attribute the change, commit exactly the \
files it changed and refuse a stale edit. An `[agents]` policy rule that refuses the write is named in the result.";

/// The entries of [`HELP_PAGE`] that document `tool`: each bullet (`- \`tool {…}\` …` with its
/// continuation lines) or paragraph (`` `tool {…}` …``) whose head names it, joined by a blank line.
pub(crate) fn help_entry(tool: &str) -> String {
    let named = |head: &str| head.contains(&format!("`{tool} {{")) || head.contains(&format!("`{tool}`"));
    let mut entries = Vec::new();
    let mut lines = HELP_PAGE.lines().peekable();
    while let Some(line) = lines.next() {
        let starts_bullet = line.starts_with("- `");
        let starts_para = line.starts_with('`');
        if !(starts_bullet || starts_para) {
            continue;
        }
        // A bullet's head is the part before the dash that starts its explanation.
        let head = line.split(" — ").next().unwrap_or(line);
        let mut block = vec![line.trim_start_matches("- ").to_string()];
        while let Some(next) = lines.peek() {
            let cont = if starts_bullet { next.starts_with("  ") && !next.trim().is_empty() } else { !next.trim().is_empty() };
            if !cont {
                break;
            }
            block.push(next.trim().to_string());
            lines.next();
        }
        // A paragraph names its tool at its start; a bullet anywhere in its head.
        let hit = if starts_para { line.starts_with(&format!("`{tool} {{")) || line.starts_with(&format!("`{tool}`")) } else { named(head) };
        if hit {
            entries.push(block.join(" "));
        }
    }
    entries.join("\n\n")
}

/// The first sentence of `description` (a one-line summary for the `tool_help` index).
pub(crate) fn summary(description: &str) -> String {
    let d = description.trim();
    let end = d.find(". ").map(|i| i + 1).unwrap_or(d.len());
    d[..end].to_string()
}

#[cfg(test)]
mod tests {
    //! TC-TRS-MCP-055 (REQ-TRS-MCP-052) and TC-TRS-MCP-058 (REQ-TRS-MCP-053/-055): the compaction
    //! pass and the byte budget of the advertised tool list, built in process through the same
    //! path `tools/list` uses.
    use super::*;
    use crate::mcp::{listed_tools, tool_names};

    fn bytes<T: serde::Serialize>(v: &T) -> usize {
        serde_json::to_string(v).unwrap().len()
    }

    fn list(spec: &str, read_only: bool) -> Vec<Tool> {
        let p = Profile::parse(spec, &tool_names()).unwrap();
        listed_tools(read_only, &p)
    }

    fn result_bytes(tools: &[Tool]) -> usize {
        bytes(&json!({ "tools": tools }))
    }

    /// Every schema in `v` (schema positions only), with its JSON pointer.
    fn schemas<'a>(v: &'a Value, at: String, out: &mut Vec<(String, &'a Value)>) {
        out.push((at.clone(), v));
        let Value::Object(m) = v else { return };
        for k in SCHEMA_KEYS {
            match m.get(*k) {
                Some(Value::Array(l)) => l.iter().enumerate().for_each(|(i, s)| schemas(s, format!("{at}/{k}/{i}"), out)),
                Some(s) => schemas(s, format!("{at}/{k}"), out),
                None => {}
            }
        }
        for k in SCHEMA_LIST_KEYS {
            if let Some(Value::Array(l)) = m.get(*k) {
                l.iter().enumerate().for_each(|(i, s)| schemas(s, format!("{at}/{k}/{i}"), out));
            }
        }
        for k in SCHEMA_MAP_KEYS {
            if let Some(Value::Object(map)) = m.get(*k) {
                map.iter().for_each(|(n, s)| schemas(s, format!("{at}/{k}/{n}"), out));
            }
        }
    }

    #[test]
    fn compaction_drops_what_carries_no_information() {
        let mut s = json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": {
                "a": {"type": ["integer", "null"], "format": "uint32", "minimum": 0, "default": null},
                "b": {"type": "boolean", "default": true, "enum": [true, false]},
                "c": true,
                "d": {"anyOf": [{"$ref": "#/$defs/P"}, {"type": "null"}]},
                "e": {"type": "number", "format": "double", "maximum": 100.0},
                "f": {"type": "string", "format": "date-time"}
            },
            "$defs": {"P": {"type": "object", "properties": {"set": true, "no": false}}}
        });
        compact_schema(&mut s);
        assert_eq!(
            s,
            json!({
                "type": "object",
                "properties": {
                    "a": {"type": "integer", "minimum": 0},
                    "b": {"type": "boolean", "default": true, "enum": [true, false]},
                    "c": {},
                    "d": {"$ref": "#/$defs/P"},
                    "e": {"type": "number", "maximum": 100.0},
                    "f": {"type": "string", "format": "date-time"}
                },
                "$defs": {"P": {"type": "object", "properties": {"set": {}, "no": {"not": {}}}}}
            })
        );
    }

    /// REQ-TRS-MCP-052 and the `$defs` extension of REQ-TRS-MCP-043, over every real tool.
    #[test]
    fn no_listed_schema_has_schema_member_null_type_width_format_or_boolean_schema() {
        let mut bad = Vec::new();
        for t in list("all", false) {
            let root = Value::Object((*t.input_schema).clone());
            let mut all = Vec::new();
            schemas(&root, String::new(), &mut all);
            for (at, s) in all {
                match s {
                    Value::Bool(_) => bad.push(format!("{}: boolean schema at {at}", t.name)),
                    Value::Object(m) => {
                        if m.contains_key("$schema") {
                            bad.push(format!("{}: $schema at {at}", t.name));
                        }
                        if m.get("type").and_then(Value::as_array).is_some_and(|a| a.iter().any(|x| x == "null")) || m.get("type").is_some_and(|x| x == "null") {
                            bad.push(format!("{}: null type at {at}", t.name));
                        }
                        if m.get("format").and_then(Value::as_str).is_some_and(|f| WIDTH_FORMATS.contains(&f)) {
                            bad.push(format!("{}: width format at {at}", t.name));
                        }
                    }
                    _ => {}
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn every_tool_is_in_exactly_one_group_and_every_member_is_a_tool() {
        let names = tool_names();
        for n in &names {
            let n_groups = GROUPS.iter().filter(|(_, m)| m.contains(&n.as_str())).count();
            assert_eq!(n_groups, 1, "{n} is in {n_groups} groups");
        }
        for (g, members) in GROUPS {
            for m in *members {
                assert!(names.iter().any(|n| n == m), "group {g} names {m}, which is not a tool");
            }
        }
        assert_eq!(group_members("core").unwrap().len(), 27);
    }

    #[test]
    fn specs_parse_profiles_groups_and_tools() {
        let known = tool_names();
        let core = Profile::parse("core", &known).unwrap();
        assert!(core.selects("validate") && core.selects("tool_help") && core.selects("reload"));
        assert!(!core.selects("knockout") && !core.selects("next_item"));
        let std = Profile::parse("standard", &known).unwrap();
        assert!(std.selects("next_item") && !std.selects("features"));
        let mix = Profile::parse(" core , variability,trace_export", &known).unwrap();
        assert!(mix.selects("features") && mix.selects("trace_export") && !mix.selects("knockout"));
        assert_eq!(mix.spec(), "core,variability,trace_export");
        assert!(Profile::parse("all", &known).unwrap().is_all());
        let e = Profile::parse("core,evidnce", &known).unwrap_err();
        assert!(e.contains("evidnce") && e.contains("evidence") && e.contains("standard"), "{e}");
        assert!(Profile::parse(" , ", &known).is_err());
    }

    /// REQ-TRS-MCP-055: the byte budget, per profile and per tool, plus the description caps of
    /// REQ-TRS-MCP-053. Raising a limit is a change to REQ-TRS-MCP-055 and to this test.
    #[test]
    fn the_tool_list_stays_within_its_budget() {
        const ALL_BYTES: usize = 48_000;
        const CORE_BYTES: usize = 17_000;
        const CORE_TOOLS: usize = 30;
        const STANDARD_TOOLS: usize = 40;
        const TOOL_BYTES: usize = 2_600;
        const DESC_CHARS: usize = 300;
        const PROP_DESC_CHARS: usize = 100;

        let all = list("all", false);
        let core = list("core", false);
        let standard = list("standard", false);
        let mut report: Vec<(usize, String)> = all.iter().map(|t| (bytes(t), t.name.to_string())).collect();
        report.sort_by(|a, b| b.cmp(a));
        let sizes = format!(
            "all {} tools {} B; core {} tools {} B; standard {} tools {} B; largest {:?}",
            all.len(),
            result_bytes(&all),
            core.len(),
            result_bytes(&core),
            standard.len(),
            result_bytes(&standard),
            &report[..10.min(report.len())]
        );
        eprintln!("{sizes}");
        let mut over = Vec::new();
        if result_bytes(&all) > ALL_BYTES {
            over.push(format!("all: {} B > {ALL_BYTES}", result_bytes(&all)));
        }
        if result_bytes(&core) > CORE_BYTES {
            over.push(format!("core: {} B > {CORE_BYTES}", result_bytes(&core)));
        }
        if core.len() > CORE_TOOLS {
            over.push(format!("core: {} tools > {CORE_TOOLS}", core.len()));
        }
        if standard.len() > STANDARD_TOOLS {
            over.push(format!("standard: {} tools > {STANDARD_TOOLS}", standard.len()));
        }
        for t in &all {
            if bytes(t) > TOOL_BYTES {
                over.push(format!("{}: {} B > {TOOL_BYTES}", t.name, bytes(t)));
            }
            let d = t.description.as_deref().unwrap_or("").chars().count();
            if d > DESC_CHARS {
                over.push(format!("{}: description {d} chars > {DESC_CHARS}", t.name));
            }
            let mut all_schemas = Vec::new();
            let root = Value::Object((*t.input_schema).clone());
            schemas(&root, String::new(), &mut all_schemas);
            for (at, s) in all_schemas.iter().skip(1) {
                if let Some(pd) = s.get("description").and_then(Value::as_str) {
                    if pd.chars().count() > PROP_DESC_CHARS {
                        over.push(format!("{}{at}: description {} chars > {PROP_DESC_CHARS}", t.name, pd.chars().count()));
                    }
                }
            }
        }
        assert!(over.is_empty(), "{sizes}\n{over:#?}");
    }

    /// REQ-TRS-MCP-053: the shared parameters carry one wording in every tool that has them.
    #[test]
    fn shared_parameters_carry_one_wording() {
        let write = |n: &str| crate::mcp::is_write_tool(n);
        for t in list("all", false) {
            let props = t.input_schema.get("properties").and_then(Value::as_object).cloned().unwrap_or_default();
            let d = |k: &str| props.get(k).and_then(|p| p.get("description")).and_then(Value::as_str).map(String::from);
            if write(&t.name) {
                for (k, want) in [("by", D_BY), ("reason", D_REASON), ("commit", D_COMMIT), ("expect_hash", D_EXPECT_HASH), ("dry_run", D_DRY_RUN)] {
                    if props.contains_key(k) {
                        assert_eq!(d(k).as_deref(), Some(want), "{}.{k}", t.name);
                    }
                }
            }
            for (k, want) in [("config", D_CONFIG), ("repos", D_REPOS)] {
                if props.contains_key(k) {
                    assert_eq!(d(k).as_deref(), Some(want), "{}.{k}", t.name);
                }
            }
        }
    }

    /// Every tool, `tool_help` included, has a help entry in `prompts/help/mcp.md` for `tool_help`.
    #[test]
    fn every_tool_has_a_help_entry() {
        let missing: Vec<String> = tool_names().into_iter().filter(|n| help_entry(n).trim().is_empty()).collect();
        assert!(missing.is_empty(), "no help entry in prompts/help/mcp.md: {missing:?}");
        assert!(help_entry("scaffold").contains("kind"), "{}", help_entry("scaffold"));
    }

    #[test]
    fn read_only_removes_writes_from_any_profile() {
        let ro = list("core", true);
        assert!(ro.iter().all(|t| !crate::mcp::is_write_tool(&t.name)));
        assert!(ro.iter().any(|t| t.name == "tool_help") && ro.iter().any(|t| t.name == "reload"));
    }
}
