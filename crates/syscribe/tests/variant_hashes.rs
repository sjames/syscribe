//! TC-TRS-VARVAL-008 (REQ-TRS-VARVAL-008, GH #601, `ADR-SYS-VARVAL-001` rule 8): the base model hashes gated and
//! bound entries as written, so a `parameterBindings:` change raises no `W090` and changes no owner's base hash; a
//! `frozenScope.config` baseline and an evidence-transfer slice read the projected, substituted entries, so a
//! binding change drifts only the Configuration it changes; editing one alternative drifts the base and the
//! products where it is active.

mod varval;

use std::path::Path;
use std::process::Command;

use serde_json::Value;
use varval::Model;

fn git(root: &Path, args: &[&str]) {
    let o = Command::new("git")
        .current_dir(root)
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

fn commit(m: &Model, msg: &str) {
    git(&m.root, &["add", "-A"]);
    git(&m.root, &["commit", "-q", "-m", msg]);
}

fn conf(id: &str, eu: bool, extra: bool, limit: u32) -> String {
    format!(
        "---\ntype: Configuration\nid: {id}\nname: \"{id}\"\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::Grid::EU: {eu}\n  Features::Grid::US: {}\n  Features::Extra: {extra}\n  Features::Inv: true\nparameterBindings:\n  Features::Inv.limitV: {limit}\n  Features::Inv.req: 5\n---\n\nA product.\n",
        !eu
    )
}

/// The GH #601 fixture under git, with a subtype of `Inverter` (a trace link to it, baselined) and a release
/// baseline for the whole model and for the `Arch` package of each product.
fn repo() -> Model {
    let m = Model::new("hash");
    m.write("Arch/Sub.md", "---\ntype: PartDef\nname: Sub\nsupertype: Arch::Inverter\n---\n\nA specialised inverter.\n");
    git(&m.root, &["init", "-q"]);
    commit(&m, "init");
    let (o, c) = m.run(&["suspect", "accept", "--all-unbaselined"]);
    assert_eq!(c, 0, "{o}");
    commit(&m, "baselined links");
    for (id, scope) in [("BL-FULL", None), ("BL-EU", Some("config=CONF-EU;package=Arch")), ("BL-US", Some("config=CONF-US;package=Arch")), ("BL-USX", Some("config=CONF-USX;package=Arch"))] {
        let mut a = vec!["baseline", "create", "--tag", id, "--id", id];
        if let Some(s) = scope {
            a.extend(["--frozen-scope", s]);
        }
        let (o, c) = m.run(&a);
        assert_eq!(c, 0, "{o}");
        commit(&m, id);
    }
    m
}

/// The qualified names/ids listed under "changed" in `baseline diff <BL> --current`.
fn changed(m: &Model, bl: &str) -> Vec<String> {
    let (o, c) = m.run(&["baseline", "diff", bl, "--current"]);
    assert_eq!(c, 0, "{o}");
    let sec = o.split("## changed").nth(1).unwrap_or("");
    sec.lines().filter_map(|l| l.trim().strip_prefix('[')).filter_map(|l| l.split_once("] ").map(|(_, id)| id.to_string())).collect()
}

fn w090(m: &Model) -> Vec<String> {
    let (o, _) = m.run(&["validate"]);
    varval::rows(&o, "W090").into_iter().map(str::to_string).collect()
}

#[test]
fn a_binding_change_drifts_only_the_products_it_changes() {
    let m = repo();
    let (o, c) = m.run(&["baseline", "verify", "--all"]);
    assert_eq!(c, 0, "{o}");
    m.write("Configurations/CONF-US.md", &conf("CONF-US", false, false, 135));
    let us = changed(&m, "BL-US");
    assert!(us.iter().any(|i| i == "Arch::Inverter"), "the bound limit is substituted in CONF-US: {us:?}");
    for bl in ["BL-EU", "BL-USX"] {
        let other = changed(&m, bl);
        assert!(!other.iter().any(|i| i == "Arch::Inverter"), "{bl}: {other:?}");
    }
    let full = changed(&m, "BL-FULL");
    assert!(!full.iter().any(|i| i == "Arch::Inverter"), "the base model hashes the placeholder: {full:?}");
    assert!(w090(&m).is_empty(), "a binding change is no suspect link: {:?}", w090(&m));
}

#[test]
fn editing_one_alternative_drifts_the_base_and_the_products_where_it_is_active() {
    let m = repo();
    m.write("Arch/Inverter.md", &varval::INVERTER.replace("value: 132", "value: 133"));
    let full = changed(&m, "BL-FULL");
    assert!(full.iter().any(|i| i == "Arch::Inverter"), "{full:?}");
    assert!(w090(&m).iter().any(|l| l.contains("Sub.md")), "the owner's base hash changed: {:?}", w090(&m));
    for bl in ["BL-US", "BL-USX"] {
        assert!(changed(&m, bl).iter().any(|i| i == "Arch::Inverter"), "{bl}");
    }
    assert!(!changed(&m, "BL-EU").iter().any(|i| i == "Arch::Inverter"), "the US alternative is not in the EU product");
}

/// Evidence transfer (`ADR-SYS-EVXFER-001`): a record of `CONF-US` transfers to `CONF-USX` only while both bind the
/// limit the same way, because the slice reads the substituted entry.
#[test]
fn an_evidence_slice_reads_the_substituted_value() {
    let m = Model::new("slice");
    for (id, eu, extra, limit) in [("CONF-EU", true, false, 250), ("CONF-US", false, false, 130), ("CONF-USX", false, true, 140)] {
        m.write(&format!("Configurations/{id}.md"), &conf(id, eu, extra, limit));
    }
    m.write(".syscribe.toml", "[results]\ntransfer = \"credit\"\n");
    m.write("Requirements/REQ-VV-003.md", "---\ntype: Requirement\nid: REQ-VV-003\nname: \"Limit\"\nstatus: approved\nreqDomain: system\nreqClass: system\n---\n\nThe inverter shall limit its output.\n");
    m.write("Arch/Inverter.md", &varval::INVERTER.replace("name: Inverter\n", "name: Inverter\nsatisfies: [REQ-VV-003]\n"));
    m.write(
        "Verification/TC-VV-003.md",
        "---\ntype: TestCase\nid: TC-VV-003\nname: \"Limit\"\nstatus: active\ntestLevel: L2\nverifies: [REQ-VV-003]\n---\n\n```gherkin\nFeature: f\n  Scenario: S\n    Then ok\n```\n",
    );
    let rec = m.root.join("rec.json");
    std::fs::write(&rec, r#"[{"testCase":"TC-VV-003","scenario":"S","verdict":"pass","provenance":{"build":{"commit":"abc123"}}}]"#).unwrap();
    let (o, c) = m.run(&["ingest-results", "--format", "records", "--config", "CONF-US", rec.to_str().unwrap()]);
    assert_eq!(c, 0, "{o}");
    let reasons = |cfg: &str| -> Vec<String> {
        let v: Value = m.json(&["results", "transfer", "--config", cfg, "--json"]);
        v["candidates"].as_array().unwrap().iter().map(|c| format!("{}: {}", c["state"].as_str().unwrap(), c["reason"].as_str().unwrap_or(""))).collect()
    };
    assert_eq!(reasons("CONF-USX"), ["refused: slice differs: Arch::Inverter differs"]);
    m.write("Configurations/CONF-USX.md", &conf("CONF-USX", false, true, 130));
    assert_eq!(reasons("CONF-USX"), ["transferred: "], "the same substituted limit: the same slice");
    assert_eq!(reasons("CONF-EU"), ["refused: slice differs: Arch::Inverter differs"], "maxV differs");
}
