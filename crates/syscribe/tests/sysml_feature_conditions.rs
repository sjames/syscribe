//! TC-TRS-SYSMLV2-118 (GH #644, `REQ-TRS-SYSMLV2-118`): `@SyscribeFeature` gates every kind of element a SysML
//! submodel declares and a `connect` statement, survives `export-sysml`, and is reported where it gates nothing.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const GATE: &str = "@SyscribeFeature { featureId = 'F::AutoClose'; }";

struct Model(PathBuf);

impl Model {
    fn new(sysml: &str) -> Model {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-sysmlfeat-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        let m = Model(root);
        m.w("_index.md", "---\ntype: Package\nname: Demo\n---\n");
        m.w("S/_index.md", "---\ntype: Package\nname: S\nsysmlSubmodel: true\n---\n");
        m.w("S/s.sysml", sysml);
        m.w("F/_index.md", "---\ntype: FeatureModel\nname: F\nfeatureTree:\n  - name: AutoClose\n    groupKind: optional\n---\n");
        m.w("C/_index.md", "---\ntype: Package\nname: C\n---\n");
        for (id, on) in [("CONF-WITH", true), ("CONF-WITHOUT", false)] {
            m.w(&format!("C/{id}.md"), &format!("---\ntype: Configuration\nid: {id}\nname: {id}\nstatus: draft\nfeatureModel: F\nfeatures:\n  F::AutoClose: {on}\n---\n"));
        }
        m
    }
    fn w(&self, rel: &str, c: &str) {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }
    fn run(&self, args: &[&str]) -> String {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.0).args(args).output().unwrap();
        format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
    }
    fn applies_when(&self, qname: &str) -> Option<String> {
        let v: serde_json::Value = serde_json::from_str(&self.run(&["show", qname, "--json"])).unwrap_or_else(|e| panic!("show {qname}: {e}"));
        v.get("frontmatter").unwrap_or(&v)["appliesWhen"].as_str().map(String::from)
    }
    fn errors(&self, args: &[&str]) -> Vec<String> {
        self.run(args).lines().filter(|l| l.starts_with("| E")).map(String::from).collect()
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn design() -> String {
    format!(
        "part def Sensor {{ out port out1; }}\npart def Ctl {{ in port in1; }}\npart def Closer {{\n    {GATE}\n    in port cmd;\n}}\n\
         state def AutoCloseStates {{\n    {GATE}\n    state idle;\n    state closing;\n    transition first idle then closing;\n}}\n\
         action def Beep {{\n    {GATE}\n}}\nport def Pulse {{\n    {GATE}\n}}\nitem def Note {{\n    {GATE}\n}}\npackage Extras {{\n    {GATE}\n    part def Lamp;\n}}\n\
         part def Sys {{\n    part s : Sensor;\n    part c : Ctl;\n    part k : Closer {{\n        {GATE}\n    }}\n    out port o2;\n    connect s.out1 to c.in1;\n    connect o2 to k.cmd {{\n        {GATE}\n    }}\n    connection wire connect s.out1 to k.cmd {{\n        {GATE}\n    }}\n}}\n"
    )
}

#[test]
fn the_annotation_gates_every_kind_of_definition() {
    let m = Model::new(&design());
    assert_eq!(m.errors(&["validate"]), Vec::<String>::new());
    for q in ["S::Closer", "S::AutoCloseStates", "S::Beep", "S::Pulse", "S::Note", "S::Extras", "S::Sys::k", "S::Sys::wire"] {
        assert_eq!(m.applies_when(q).as_deref(), Some("F::AutoClose"), "{q}");
    }
    assert_eq!(m.applies_when("S::Sensor"), None);
    // The product without the feature has none of them, the state machine included.
    let d = m.run(&["diff", "--config", "CONF-WITH", "--config", "CONF-WITHOUT"]);
    let only_with = d.split("Only in CONF-WITHOUT").next().unwrap();
    for q in ["S::AutoCloseStates", "S::Beep", "S::Pulse", "S::Note", "S::Closer", "S::Sys::k"] {
        assert!(only_with.contains(&format!("+ {q}\n")), "{q} only in CONF-WITH:\n{d}");
    }
    // Nothing of the marker that carries the condition reaches the model.
    assert!(!m.run(&["show", "S::AutoCloseStates", "--json"]).contains("SyscribeFeature"));
}

#[test]
fn a_condition_on_a_connect_keeps_the_other_product_valid() {
    let m = Model::new(&design());
    let v: serde_json::Value = serde_json::from_str(&m.run(&["show", "S::Sys", "--json"])).unwrap();
    let conns = v.get("frontmatter").unwrap_or(&v)["connections"].as_array().unwrap().clone();
    let gated: Vec<bool> = conns.iter().map(|c| c["appliesWhen"] == "F::AutoClose").collect();
    assert_eq!(gated.iter().filter(|g| **g).count(), 2, "{conns:?}");
    assert!(conns.iter().any(|c| c["to"] == "S::Sys::c::in1" && c.get("appliesWhen").is_none()), "{conns:?}");
    // Without the feature the part `k` is gone, and so are the connections to it: no E127.
    assert_eq!(m.errors(&["validate", "--config", "CONF-WITHOUT"]), Vec::<String>::new());
    assert_eq!(m.errors(&["validate", "--config", "CONF-WITH"]), Vec::<String>::new());
    // The same connections without their condition are the defect the issue reports.
    let bare = Model::new(&design().replace(&format!("connect o2 to k.cmd {{\n        {GATE}\n    }}"), "connect o2 to k.cmd;"));
    assert!(bare.errors(&["validate", "--config", "CONF-WITHOUT"]).iter().any(|e| e.contains("E127")));
}

#[test]
fn an_annotation_that_gates_nothing_is_reported() {
    let m = Model::new(&format!("enum def Kind {{\n    {GATE}\n    enum one;\n}}\npart def Ok {{\n    {GATE}\n}}\n// {GATE}\n/* {GATE} */\n"));
    let out = m.run(&["validate"]);
    let w543: Vec<&str> = out.lines().filter(|l| l.starts_with("| W543")).collect();
    assert_eq!(w543.len(), 1, "{out}");
    assert!(w543[0].contains("@SyscribeFeature with no effect x1"), "{}", w543[0]);
    // Every annotation with an effect, and the ones in comments, raise nothing.
    assert!(!Model::new(&design()).run(&["validate"]).contains("@SyscribeFeature with no effect"));
}

#[test]
fn export_writes_the_conditions_back() {
    let m = Model::new("part def Placeholder;\n");
    m.w("N/_index.md", "---\ntype: Package\nname: N\n---\n");
    m.w("N/M.md", "---\ntype: StateDef\nname: M\nappliesWhen: F::AutoClose\nsubStates:\n  - {name: idle, isInitial: true}\n---\nDoc.\n");
    m.w(
        "N/Sys.md",
        "---\ntype: PartDef\nname: Sys\nfeatures:\n  - {name: a, type: Port, direction: out}\n  - {name: b, type: Port, direction: in}\nconnections:\n  - {from: a, to: b, appliesWhen: \"F::AutoClose\"}\n---\nDoc.\n",
    );
    let out = m.run(&["export-sysml", "N"]);
    assert!(!out.contains("// dropped"), "{out}");
    assert!(out.contains("state def M {\n        doc /* Doc. */\n        @SyscribeFeature { featureId = 'F::AutoClose'; }"), "{out}");
    assert!(out.contains("connect a to b {\n            @SyscribeFeature { featureId = 'F::AutoClose'; }\n        }"), "{out}");
    // Read back as a submodel, the exported text carries the same conditions.
    let text: String = out.lines().filter(|l| !l.starts_with("export-sysml:")).collect::<Vec<_>>().join("\n");
    let back = Model::new(&text);
    assert_eq!(back.applies_when("S::N::M").as_deref(), Some("F::AutoClose"));
    let v: serde_json::Value = serde_json::from_str(&back.run(&["show", "S::N::Sys", "--json"])).unwrap();
    assert_eq!(v.get("frontmatter").unwrap_or(&v)["connections"][0]["appliesWhen"], "F::AutoClose");
}
