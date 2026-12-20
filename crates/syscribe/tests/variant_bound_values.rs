//! TC-TRS-VARVAL-003 (REQ-TRS-VARVAL-004, GH #601, `ADR-SYS-VARVAL-001` rule 4 and owner decisions 4 and 6): the
//! `value:`/`default:` of a `features:` entry, an `Attribute`'s `value:` and an `AttributeDef`'s `default:` may be a
//! whole-value feature-parameter placeholder; the projection substitutes it (typed, the unit taken from the
//! parameter when the entry has none); the placeholder diagnostics apply with the entry's condition, plus the
//! parameter's range (`E247`) and unit (`E254`); the owner is a consumer of the parameter.

mod varval;

use varval::{entries, rows, Model};

#[test]
fn the_projection_substitutes_a_bound_value() {
    let m = Model::new("subst");
    m.write("Arch/Inverter/gain.md", "---\ntype: Attribute\nname: gain\nvalue: \"{{Features::Inv.limitV}}\"\nunit: V\n---\n\nGain.\n");
    m.write("Arch/Limits.md", "---\ntype: AttributeDef\nname: Limits\ndefault: \"{{Features::Inv.holdMs}}\"\nunit: ms\n---\n\nLimits.\n");
    let base = m.exported("Arch::Inverter", &[]);
    assert_eq!(entries(&base, "limit")[0]["value"], "{{Features::Inv.limitV}}", "the base model keeps the placeholder");
    for (conf, limit) in [("CONF-EU", 250), ("CONF-US", 130)] {
        let e = m.exported("Arch::Inverter", &["--config", conf]);
        let l = &entries(&e, "limit")[0];
        assert_eq!(l["value"], serde_json::json!(limit), "{conf}: typed number: {e}");
        assert_eq!(l["unit"], "V");
        let h = &entries(&e, "hold")[0];
        assert_eq!(h["value"], serde_json::json!(50), "the default: {e}");
        assert_eq!(h["unit"], "ms", "an entry with no unit takes the parameter's");
        let g = m.exported("Arch::Inverter::gain", &["--config", conf]);
        assert_eq!(g["frontmatter"]["value"], serde_json::json!(limit), "{g}");
        let d = m.exported("Arch::Limits", &["--config", conf]);
        assert_eq!(d["frontmatter"]["default"], serde_json::json!(50), "{d}");
    }
    let (out, code) = m.run(&["validate"]);
    assert_eq!(code, 0, "{out}");
    for code in ["E240", "E241", "E242", "E243", "E247", "E254", "E681", "E682"] {
        assert!(rows(&out, code).is_empty(), "{code}: {out}");
    }
}

#[test]
fn the_placeholder_diagnostics_apply_to_a_bound_value() {
    let m = Model::new("diag");
    m.write(
        "Arch/Diag.md",
        "---\ntype: PartDef\nname: Diag\nfeatures:\n  - {name: typo, value: \"{{Features::Inv.limtV}}\", unit: V}\n  - {name: boost, value: \"{{Features::Extra.boostV}}\", unit: V}\n  - {name: boostGated, value: \"{{Features::Extra.boostV}}\", unit: V, appliesWhen: Features::Extra}\n  - {name: live, value: \"{{Features::Inv.live}}\"}\n  - {name: milli, value: \"{{Features::Inv.limitV}}\", unit: mV}\n  - {name: si, value: \"{{Features::Inv.limitV}}\", unit: SI::V}\n  - {name: free, value: \"{{Features::Inv.req}}\", unit: kW}\n  - {name: text, value: \"limit {{Features::Inv.limitV}} V\"}\n---\n\nDiagnostics.\n",
    );
    let (out, code) = m.run(&["validate"]);
    assert_eq!(code, 1, "{out}");
    assert!(rows(&out, "E241").iter().any(|l| l.contains("Diag.md") && l.contains("limtV")), "{out}");
    let e242 = rows(&out, "E242");
    assert!(e242.iter().any(|l| l.contains("Diag.md") && l.contains("boost") && l.contains("CONF-EU")), "{out}");
    assert!(!e242.iter().any(|l| l.contains("boostGated")), "the entry's own condition counts: {out}");
    assert_eq!(e242.iter().filter(|l| l.contains("Diag.md")).count(), 1, "{out}");
    assert!(rows(&out, "W246").iter().any(|l| l.contains("Diag.md") && l.contains("live")), "{out}");
    let e254 = rows(&out, "E254");
    assert_eq!(e254.len(), 1, "{out}");
    assert!(e254[0].contains("milli") && e254[0].contains("mV") && e254[0].contains("`V`"), "{out}");
    // a parameter that declares no unit takes the entry's (owner refinement): no E254 for `free`
    assert!(!e254.iter().any(|l| l.contains("free")), "{out}");
    // text around a placeholder is a string value, as today: no finding of its own
    assert!(!out.lines().any(|l| l.contains("Diag.md") && l.contains("`text`")), "{out}");
}

#[test]
fn a_bound_value_outside_the_parameter_range_is_e247() {
    let m = Model::new("range");
    m.write(
        "Configurations/CONF-HI.md",
        "---\ntype: Configuration\nid: CONF-HI\nname: \"CONF-HI\"\nstatus: draft\nfeatureModel: Features\nfeatures:\n  Features::Grid::EU: true\n  Features::Grid::US: false\n  Features::Extra: true\n  Features::Inv: true\nparameterBindings:\n  Features::Inv.limitV: 350\n  Features::Inv.req: 5\n---\n\nOut of range.\n",
    );
    let (out, _) = m.run(&["validate"]);
    let e247 = rows(&out, "E247");
    assert!(e247.iter().any(|l| l.contains("Inverter.md") && l.contains("limit") && l.contains("CONF-HI") && l.contains("100..300")), "{out}");
}

#[test]
fn an_unbound_required_parameter_is_reported() {
    let m = Model::new("unbound");
    m.write("Arch/Req.md", "---\ntype: PartDef\nname: Req\nfeatures:\n  - {name: r, value: \"{{Features::Extra.missing}}\"}\n---\n\nUnknown.\n");
    m.write(
        "Features/_index.md",
        &varval::FEATURES.replace("      - {name: boostV, type: ScalarValues::Real, unit: V, default: 10}", "      - {name: boostV, type: ScalarValues::Real, unit: V, default: 10}\n      - {name: open, type: ScalarValues::Real, isRequired: true}"),
    );
    m.write("Arch/Open.md", "---\ntype: PartDef\nname: Open\nfeatures:\n  - {name: o, value: \"{{Features::Extra.open}}\", appliesWhen: Features::Extra}\n---\n\nOpen.\n");
    let (out, _) = m.run(&["validate"]);
    assert!(rows(&out, "W245").iter().any(|l| l.contains("Open.md") && l.contains("CONF-USX")), "{out}");
    assert!(rows(&out, "E241").iter().any(|l| l.contains("Req.md")), "{out}");
}

#[test]
fn the_owner_is_a_consumer_of_the_parameter() {
    let m = Model::new("consumer");
    let v = m.json(&["feature", "Features::Inv", "--json"]);
    let c = &v["parameterConsumers"];
    assert!(c["limitV"].as_array().is_some_and(|l| l.iter().any(|x| x == "Arch::Inverter")), "{v}");
    assert!(c["holdMs"].as_array().is_some_and(|l| l.iter().any(|x| x == "Arch::Inverter")), "{v}");
    // `links` names the parameter's feature, `refs <F>` the owner
    let (links, _) = m.run(&["links", "Arch::Inverter"]);
    assert!(links.contains("Features::Inv"), "{links}");
    let (refs, _) = m.run(&["refs", "Features::Inv"]);
    assert!(refs.contains("Arch::Inverter"), "{refs}");
    // the generator request's consumedBy
    m.write(".syscribe.toml", "[plugins.gen]\ncommand = \"true\"\nkind = \"generator\"\n");
    let req = m.json(&["generate", "gen", "--print-request", "--config", "CONF-EU"]);
    let params = req["variability"]["parameters"].as_array().unwrap_or_else(|| panic!("{req}"));
    let limit = params.iter().find(|p| p["name"] == "limitV").unwrap_or_else(|| panic!("{req}"));
    assert!(limit["consumedBy"].as_array().is_some_and(|l| l.iter().any(|x| x == "Arch::Inverter")), "{limit}");
}
