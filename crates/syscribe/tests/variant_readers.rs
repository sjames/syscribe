//! TC-TRS-VARVAL-005 (REQ-TRS-VARVAL-005, GH #601, `ADR-SYS-VARVAL-001` rule 5 and owner decisions 5 and 7): the
//! readers show which value of an entry applies in which product. `show` lists every alternative with its value and
//! condition (a bound one with its placeholder); `show --config` and MCP `get_element` `config` show the projected
//! entries with the base file's `contentHash`; `export --config` and the generator request are projected and
//! substituted; `diff --config A --config B` reports an entry whose value differs.

mod common;
mod varval;

use serde_json::json;
use varval::Model;

/// The `| **contentHash** | … |` row of a `show` output.
fn content_hash(show: &str) -> String {
    show.lines().find(|l| l.starts_with("| **contentHash** |")).unwrap_or_else(|| panic!("no contentHash: {show}")).to_string()
}

/// The rows of `show`'s features table naming `name`.
fn feature_rows<'a>(show: &'a str, name: &str) -> Vec<&'a str> {
    let sec = show.split("## Features").nth(1).unwrap_or("");
    sec.lines().take_while(|l| !l.starts_with("## ")).filter(|l| l.starts_with(&format!("| {name} |"))).collect()
}

#[test]
fn show_lists_every_alternative_with_its_value_and_condition() {
    let m = Model::new("show");
    let (out, code) = m.run(&["show", "Arch::Inverter"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("| Name | Type | typedBy | Multiplicity | Direction | Value | When |"), "Value and When columns: {out}");
    let max = feature_rows(&out, "maxV");
    assert_eq!(max.len(), 2, "{out}");
    assert!(max[0].contains("| 253 V |") && max[0].contains("| Features::Grid::EU |"), "{out}");
    assert!(max[1].contains("| 132 V |") && max[1].contains("| Features::Grid::US |"), "{out}");
    let limit = feature_rows(&out, "limit");
    assert!(limit[0].contains("{{Features::Inv.limitV}}"), "a bound value is shown with its placeholder: {out}");
    let fixed = feature_rows(&out, "holdMs2");
    assert!(fixed[0].contains("| 100 ms |") && fixed[0].ends_with("| — |"), "an ungated entry has no condition: {out}");
    // the body keeps a variant-dependent reference as written
    assert!(out.contains("Trips at {{Inverter.maxV}}"), "{out}");
}

#[test]
fn show_config_shows_the_projected_entries_with_the_base_file_hash() {
    let m = Model::new("showcfg");
    let (base, _) = m.run(&["show", "Arch::Inverter"]);
    let (us, code) = m.run(&["show", "Arch::Inverter", "--config", "CONF-US"]);
    assert_eq!(code, 0, "{us}");
    let max = feature_rows(&us, "maxV");
    assert_eq!(max.len(), 1, "{us}");
    assert!(max[0].contains("| 132 V |"), "{us}");
    assert!(feature_rows(&us, "limit")[0].contains("| 130 V |"), "the bound value is substituted: {us}");
    assert!(us.contains("Trips at 132 V") && us.contains("limited to 130 V"), "{us}");
    assert_eq!(content_hash(&base), content_hash(&us), "contentHash stays the base file's");
    assert!(us.lines().any(|l| l.starts_with("| **config** |") && l.contains("CONF-US") && l.contains("contentHash")), "{us}");
    // an element gated out of the Configuration cannot be shown in it
    m.write("Arch/EuOnly.md", "---\ntype: PartDef\nname: EuOnly\nappliesWhen: Features::Grid::EU\n---\n\nEU only.\n");
    let (o, c) = m.run(&["show", "Arch::EuOnly", "--config", "CONF-US"]);
    assert_eq!(c, 1, "{o}");
    assert!(o.contains("not active in configuration 'CONF-US'"), "{o}");
    let (o, c) = m.run(&["show", "Arch::Inverter", "--config", "CONF-NOPE"]);
    assert_eq!(c, 1, "{o}");
}

#[test]
fn mcp_get_element_takes_a_configuration() {
    let m = Model::new("mcp");
    let mut mcp = common::Mcp::start(&m.root);
    mcp.initialize();
    let base = mcp.call_tool("get_element", json!({"ref": "Arch::Inverter", "detail": true}));
    let r = base["docRendered"].as_str().unwrap_or_else(|| panic!("{base}"));
    assert!(r.contains("{{Inverter.maxV}}") && r.contains("{{Inverter.limit}}") && r.contains("fixed 100 ms"), "{r}");
    assert!(base.get("config").is_none(), "{base}");
    let us = mcp.call_tool("get_element", json!({"ref": "Arch::Inverter", "detail": true, "config": "CONF-US"}));
    assert_eq!(us["config"], "CONF-US", "{us}");
    let r = us["docRendered"].as_str().unwrap_or_else(|| panic!("{us}"));
    assert!(r.contains("Trips at 132 V") && r.contains("limited to 130 V"), "{r}");
    let feats = us["frontmatter"]["features"].as_array().unwrap();
    let max: Vec<_> = feats.iter().filter(|f| f["name"] == "maxV").collect();
    assert_eq!(max.len(), 1, "{us}");
    assert_eq!(max[0]["value"], json!(132));
    assert_eq!(feats.iter().find(|f| f["name"] == "limit").unwrap()["value"], json!(130), "{us}");
    assert_eq!(us["contentHash"], base["contentHash"], "contentHash stays the base file's");
    assert!(us["doc"].as_str().unwrap().contains("{{Inverter.maxV}}"), "doc stays raw: {us}");
    // a summary and a fields projection read the projection too
    let f = mcp.call_tool("get_element", json!({"ref": "Arch::Inverter", "fields": ["features"], "config": "CONF-EU"}));
    assert_eq!(f["frontmatter"]["features"][0]["value"], json!(253), "{f}");
    // errors
    let bad = mcp.call_tool_raw("get_element", json!({"ref": "Arch::Inverter", "config": "CONF-NOPE"}));
    assert!(bad.to_string().contains("CONF-NOPE"), "{bad}");
    m.write("Arch/EuOnly.md", "---\ntype: PartDef\nname: EuOnly\nappliesWhen: Features::Grid::EU\n---\n\nEU only.\n");
    drop(mcp);
    let mut mcp = common::Mcp::start(&m.root);
    mcp.initialize();
    let off = mcp.call_tool_raw("get_element", json!({"ref": "Arch::EuOnly", "config": "CONF-US"}));
    assert_eq!(off["isError"], true, "{off}");
    assert!(off.to_string().contains("not active in configuration"), "{off}");
}

#[test]
fn export_and_the_generator_request_are_projected() {
    let m = Model::new("export");
    let base = m.exported("Arch::Inverter", &[]);
    assert_eq!(varval::entries(&base, "maxV").len(), 2, "without --config the entries are as written");
    let us = m.exported("Arch::Inverter", &["--config", "CONF-US"]);
    assert_eq!(varval::entries(&us, "maxV").len(), 1);
    assert_eq!(varval::entries(&us, "maxV")[0]["value"], json!(132));
    m.write(".syscribe.toml", "[plugins.gen]\ncommand = \"true\"\nkind = \"generator\"\n");
    let req = m.json(&["generate", "gen", "--print-request", "--config", "CONF-US"]);
    let inv = req["elements"].as_array().unwrap().iter().find(|e| e["qname"] == "Arch::Inverter").cloned().unwrap();
    let max = varval::entries(&inv, "maxV");
    assert_eq!(max.len(), 1, "{inv}");
    assert_eq!(max[0]["value"], json!(132));
    assert_eq!(varval::entries(&inv, "limit")[0]["value"], json!(130), "{inv}");
}

#[test]
fn diff_reports_an_entry_whose_value_differs() {
    let m = Model::new("diff");
    let (out, code) = m.run(&["diff", "--config", "CONF-EU", "--config", "CONF-US"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Inline usages and connections that differ"), "{out}");
    assert!(out.contains("~ Arch::Inverter features:maxV: 253 V -> 132 V"), "{out}");
    assert!(out.contains("~ Arch::Inverter features:limit: 250 V -> 130 V"), "a bound value too: {out}");
    assert!(!out.contains("features:holdMs2"), "an equal entry is not listed: {out}");
    let v = m.json(&["diff", "--config", "CONF-EU", "--config", "CONF-US", "--json"]);
    let u = v["usages"].as_array().unwrap_or_else(|| panic!("{v}")).iter().find(|u| u["element"] == "Arch::Inverter").cloned().unwrap_or_else(|| panic!("{v}"));
    assert_eq!(u["onlyInA"], json!([]), "{u}");
    assert_eq!(u["onlyInB"], json!([]), "{u}");
    let changed = u["changed"].as_array().unwrap();
    let max = changed.iter().find(|c| c["entry"] == "features:maxV").unwrap_or_else(|| panic!("{u}"));
    assert_eq!(max["a"], json!({"value": 253, "unit": "V"}), "{u}");
    assert_eq!(max["b"], json!({"value": 132, "unit": "V"}), "{u}");
    // two US products differ only in the bound limit
    let v = m.json(&["diff", "--config", "CONF-US", "--config", "CONF-USX", "--json"]);
    let u = v["usages"].as_array().unwrap().iter().find(|u| u["element"] == "Arch::Inverter").cloned().unwrap();
    let keys: Vec<&str> = u["changed"].as_array().unwrap().iter().map(|c| c["entry"].as_str().unwrap()).collect();
    assert_eq!(keys, ["features:limit"], "{u}");
    // the same product against itself: nothing differs
    let v = m.json(&["diff", "--config", "CONF-US", "--config", "CONF-US", "--json"]);
    assert!(v.get("usages").is_none(), "{v}");
}
