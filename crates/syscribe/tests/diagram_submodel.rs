//! TC-TRS-VIS-035 (GH #650, GH #651, `REQ-TRS-VIS-035`): the derived BDD and IBD of a SysML submodel have their
//! ports, their connections and every typed part, as the same content in the native format has.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

struct Model(PathBuf);

impl Model {
    fn new() -> Model {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-diagsub-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        let m = Model(root);
        m.w("_index.md", "---\ntype: Package\nname: Demo\n---\n");
        m.w("V/_index.md", "---\ntype: Package\nname: V\n---\n");
        m
    }
    fn w(&self, rel: &str, c: &str) {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }
    /// A SysML submodel `S`: a sensor feeding a controller, and a motor.
    fn submodel(&self) {
        self.w("S/_index.md", "---\ntype: Package\nname: S\nsysmlSubmodel: true\n---\n");
        self.w(
            "S/s.sysml",
            "part def Sensor { out port out1; }\npart def Ctl { in port in1; }\npart def Motor;\npart def Sys {\n    part s : Sensor;\n    part c : Ctl;\n    part m : Motor;\n    connect s.out1 to c.in1;\n}\n",
        );
    }
    fn diagram(&self, name: &str, kind: &str, subject: &str) -> String {
        self.w(&format!("V/{name}.md"), &format!("---\ntype: Diagram\nname: {name}\ndiagramKind: {kind}\nsubject: {subject}\n---\n"));
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.0).args(["diagram", "export", &format!("V::{name}"), "--format", "mermaid"]).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into()
    }
    fn errors(&self) -> usize {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.0).arg("validate").output().unwrap();
        String::from_utf8_lossy(&o.stdout).lines().filter(|l| l.starts_with("| E")).count()
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(Path::new(&self.0));
    }
}

#[test]
fn the_ibd_of_a_submodel_has_ports_and_connections() {
    let m = Model::new();
    m.submodel();
    assert_eq!(m.errors(), 0);
    let d = m.diagram("I", "IBD", "S::Sys");
    assert!(d.contains("s_s_sys_s_out1((out1))") && d.contains("s_s_sys_c_in1((in1))"), "ports: {d}");
    // The ports sit inside their usages.
    assert!(d.contains("subgraph s_s_sys_s[\"s : Sensor\"]") && d.contains("subgraph s_s_sys_c[\"c : Ctl\"]"), "{d}");
    assert_eq!(d.matches("s_s_sys_s_out1 --- s_s_sys_c_in1").count(), 1, "the connection, once: {d}");
    assert!(d.contains("m : Motor"), "{d}");
}

#[test]
fn the_bdd_of_a_submodel_has_port_lines() {
    let m = Model::new();
    m.submodel();
    let d = m.diagram("B", "BDD", "S::Sys");
    assert!(d.contains("port out1 (out)") && d.contains("port in1 (in)"), "{d}");
    for edge in ["s_s_sys *-- s_s_sensor : s", "s_s_sys *-- s_s_ctl : c", "s_s_sys *-- s_s_motor : m"] {
        assert!(d.contains(edge), "{edge}: {d}");
    }
}

#[test]
fn a_feature_of_the_same_name_does_not_hide_a_part_type() {
    let m = Model::new();
    m.submodel();
    // A feature named as the part's type, and one named as a port's owner, elsewhere in the model.
    m.w("F/_index.md", "---\ntype: FeatureModel\nname: F\nfeatureTree:\n  - name: Motor\n  - name: Sensor\n---\n");
    assert_eq!(m.errors(), 0);
    let b = m.diagram("B", "BDD", "S::Sys");
    assert!(b.contains("class s_s_motor[\"Motor\"]") && b.contains("s_s_sys *-- s_s_motor : m"), "{b}");
    assert!(b.contains("s_s_sys *-- s_s_sensor : s") && b.contains("port out1 (out)"), "{b}");
    // The IBD resolves the type the same way, so the sensor keeps its port and the connection.
    let i = m.diagram("I", "IBD", "S::Sys");
    assert!(i.contains("s_s_sys_s_out1((out1))") && i.contains("s_s_sys_s_out1 --- s_s_sys_c_in1"), "{i}");
}

#[test]
fn a_native_model_with_port_files_is_drawn_the_same() {
    let m = Model::new();
    m.w("S/_index.md", "---\ntype: Package\nname: S\n---\n");
    m.w("S/Sensor/_index.md", "---\ntype: PartDef\nname: Sensor\n---\n");
    m.w("S/Sensor/out1.md", "---\ntype: Port\nname: out1\ndirection: out\n---\n");
    // An inline port and a port file of one name: the inline one is drawn, once.
    m.w("S/Ctl/_index.md", "---\ntype: PartDef\nname: Ctl\nfeatures:\n  - {name: in1, type: Port, direction: in}\n---\n");
    m.w("S/Ctl/in1.md", "---\ntype: Port\nname: in1\ndirection: out\n---\n");
    m.w(
        "S/Sys.md",
        "---\ntype: PartDef\nname: Sys\nfeatures:\n  - {name: s, type: Part, typedBy: S::Sensor}\n  - {name: c, type: Part, typedBy: S::Ctl}\nconnections:\n  - {from: \"S::Sys::s::out1\", to: \"S::Sys::c::in1\"}\n---\n",
    );
    let d = m.diagram("I", "IBD", "S::Sys");
    assert!(d.contains("s_s_sys_s_out1((out1))"), "{d}");
    assert_eq!(d.matches("((in1))").count(), 1, "one in1: {d}");
    assert_eq!(d.matches("s_s_sys_s_out1 --- s_s_sys_c_in1").count(), 1, "{d}");
    let b = m.diagram("B", "BDD", "S::Sys");
    assert!(b.contains("port out1 (out)") && b.matches("port in1").count() == 1 && b.contains("port in1 (in)"), "{b}");
}
