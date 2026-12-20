//! Shared fixture for the GH #601 tests (`ADR-SYS-VARVAL-001`, `REQ-TRS-VARVAL-002..006`): a grid feature with
//! EU/US alternatives, an optional `Extra`, a mandatory `Inv` with parameters bound per Configuration, and an
//! `Inverter` whose `maxV` is a gated alternative group and whose `limit`/`hold` are bound to `Inv` parameters.
#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

pub struct Model {
    pub root: PathBuf,
}

pub const FEATURES: &str = "---\ntype: FeatureModel\nname: Features\nfeatureTree:\n  - {name: Grid, mandatory: true, groupKind: alternative, isAbstract: true}\n  - {name: Grid.EU, groupKind: optional}\n  - {name: Grid.US, groupKind: optional}\n  - name: Extra\n    groupKind: optional\n    parameters:\n      - {name: boostV, type: ScalarValues::Real, unit: V, default: 10}\n  - name: Inv\n    mandatory: true\n    parameters:\n      - {name: limitV, type: ScalarValues::Real, unit: V, range: \"100..300\", default: 200}\n      - {name: holdMs, type: ScalarValues::Integer, unit: ms, default: 50}\n      - {name: req, type: ScalarValues::Integer, isRequired: true}\n      - {name: live, type: ScalarValues::Integer, bindingTime: runtime, default: 1}\n---\n\nThe feature model.\n";

pub const INVERTER: &str = "---\ntype: PartDef\nname: Inverter\nfeatures:\n  - {name: maxV, value: 253, unit: V, appliesWhen: Features::Grid::EU}\n  - {name: maxV, value: 132, unit: V, appliesWhen: Features::Grid::US}\n  - {name: limit, value: \"{{Features::Inv.limitV}}\", unit: V}\n  - {name: hold, value: \"{{Features::Inv.holdMs}}\"}\n  - {name: holdMs2, value: 100, unit: ms}\n---\n\nTrips at {{Inverter.maxV}}; limited to {{Inverter.limit}}; fixed {{Inverter.holdMs2}}.\n";

impl Model {
    pub fn new(tag: &str) -> Model {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-varval-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let m = Model { root };
        m.write("_index.md", "---\ntype: Package\nname: Root\n---\n\nRoot.\n");
        m.write("Features/_index.md", FEATURES);
        for (id, eu, us, extra, limit) in [("CONF-EU", true, false, false, 250), ("CONF-US", false, true, false, 130), ("CONF-USX", false, true, true, 140)] {
            m.write(
                &format!("Configurations/{id}.md"),
                &format!("---\ntype: Configuration\nid: {id}\nname: \"{id}\"\nstatus: draft\nfeatureModel: Features\nfeatures:\n  Features::Grid::EU: {eu}\n  Features::Grid::US: {us}\n  Features::Extra: {extra}\n  Features::Inv: true\nparameterBindings:\n  Features::Inv.limitV: {limit}\n  Features::Inv.req: 5\n---\n\nA product.\n"),
            );
        }
        m.write("Arch/_index.md", "---\ntype: Package\nname: Arch\n---\n\nThe architecture.\n");
        m.write("Arch/Inverter.md", INVERTER);
        m
    }

    pub fn write(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }

    pub fn remove(&self, rel: &str) {
        let _ = std::fs::remove_file(self.root.join(rel));
    }

    /// stdout + stderr, exit code.
    pub fn run(&self, args: &[&str]) -> (String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).args(args).output().unwrap();
        (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
    }

    /// stdout only, parsed as JSON.
    pub fn json(&self, args: &[&str]) -> serde_json::Value {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).args(args).output().unwrap();
        let s = String::from_utf8_lossy(&o.stdout).to_string();
        serde_json::from_str(&s).unwrap_or_else(|e| panic!("{args:?}: not JSON ({e}): {s}{}", String::from_utf8_lossy(&o.stderr)))
    }

    /// The exported element `qname` (`export [args]`).
    pub fn exported(&self, qname: &str, args: &[&str]) -> serde_json::Value {
        let mut a = vec!["export"];
        a.extend_from_slice(args);
        let d = self.json(&a);
        d["elements"].as_array().unwrap().iter().find(|e| e["qname"] == qname).cloned().unwrap_or_else(|| panic!("no {qname} in export {args:?}"))
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        if std::env::var_os("VARVAL_KEEP").is_none() {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
}

/// The table rows of `validate` output carrying `code`.
pub fn rows<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines().filter(|l| l.contains(&format!("| {code} |"))).collect()
}

/// The `features:` entries named `name` of an exported element.
pub fn entries(e: &serde_json::Value, name: &str) -> Vec<serde_json::Value> {
    e["frontmatter"]["features"].as_array().map(|l| l.iter().filter(|f| f["name"] == name).cloned().collect()).unwrap_or_default()
}
