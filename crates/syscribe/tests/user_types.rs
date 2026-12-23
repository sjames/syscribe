//! TC-TRS-USERTYPE-001..010 (GH #637, `ADR-SYS-USERTYPE-001`): user-defined element types declared in
//! `[types.<Name>]` tables of `.syscribe.toml` — the declaration and its `W770` defects, identity and ids,
//! typed `custom_fields:` values, lifecycles, admissible links, discovery, the authoring and reading
//! surfaces, the SysML v2 export, renames with `types migrate`, and the `examples/life/` worked model.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

/// The declarations of the ADR's worked example (with `Asset` named `Possession`, since `Asset` is a
/// built-in type) plus the two link types.
const LIFE_TOML: &str = r#"
[types.Person]
description = "Someone in the household or a contact."
statuses = []
home = "People"
[types.Person.fields.birthday]
type = "date"
[types.Person.fields.email]
type = "string"
pattern = '^[^@\s]+@[^@\s]+$'

[types.Habit]
description = "A recurring practice, tracked over time."
idPrefix = "HAB"
statuses = ["active", "paused", "retired"]
links = ["keptBy"]
home = "Habits"
sysmlKind = "occurrence"
[types.Habit.fields.cadence]
type = "enum"
values = ["daily", "weekly", "monthly"]
required = true
[types.Habit.fields.target]
type = "number"
unit = "min"
range = "1.."
[types.Habit.fields.startedOn]
type = "date"

[types.Possession]
description = "Something owned that has a value, a warranty or a service schedule."
idPrefix = "POS"
statuses = ["owned", "lent", "sold", "disposed"]
links = ["ownedBy"]
home = "Possessions"
[types.Possession.fields.purchased]
type = "date"
[types.Possession.fields.price]
type = "number"
unit = "EUR"
[types.Possession.fields.warrantyUntil]
type = "date"
[types.Possession.fields.serial]
type = "string"

[linkTypes.keptBy]
description = "The person who keeps this habit."
sourceTypes = ["Habit"]
targetTypes = ["Person"]
cardinality = "1"

[linkTypes.ownedBy]
description = "The owner of this possession."
inverse = "owns"
sourceTypes = ["Possession"]
targetTypes = ["Person"]
cardinality = "0..1"
"#;

const HAB_001: &str = "---\ntype: Habit\nid: HAB-001\nname: Morning run\nstatus: active\ncustom_fields:\n  cadence: daily\n  target: 30\n  startedOn: 2026-01-05\nlinks:\n  keptBy: People::Ana\n---\n\nRun before breakfast. Counts on days with at least {{HAB-001.target}}.\n";
const POS_004: &str = "---\ntype: Possession\nid: POS-004\nname: Cargo bike\nstatus: owned\ncustom_fields:\n  purchased: 2025-04-12\n  price: 3200\n  warrantyUntil: 2027-04-12\n  serial: \"WTU-88123-K\"\nlinks:\n  ownedBy: People::Ana\n---\n\nService every spring.\n";
const ANA: &str = "---\ntype: Person\nname: Ana\ncustom_fields:\n  birthday: 1990-03-14\n  email: ana@example.org\n---\n\nAna.\n";

struct Model {
    root: PathBuf,
}

impl Model {
    /// A model with `.syscribe.toml` = `config` and a root package.
    fn new(config: &str) -> Model {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-usertype-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let m = Model { root };
        m.write(".syscribe.toml", config);
        m.write("_index.md", "---\ntype: Package\nname: Life\n---\n\nRoot.\n");
        m
    }

    /// The life model of the ADR: Ana, HAB-001 and POS-004.
    fn life() -> Model {
        let m = Model::new(LIFE_TOML);
        m.write("People/Ana.md", ANA);
        m.write("Habits/HAB-001.md", HAB_001);
        m.write("Possessions/POS-004.md", POS_004);
        m
    }

    fn write(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.root.join(rel)).unwrap()
    }

    fn run(&self, args: &[&str]) -> (String, String, i32) {
        run(Some(&self.root), args)
    }

    /// `validate` output (stdout) and exit code.
    fn validate(&self) -> (String, i32) {
        let (o, _e, c) = self.run(&["validate"]);
        (o, c)
    }
}

fn run(model: Option<&Path>, args: &[&str]) -> (String, String, i32) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_syscribe"));
    if let Some(m) = model {
        c.arg("-m").arg(m);
    }
    let o = c.args(args).stdin(Stdio::null()).output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
}

/// The finding rows of `code` in a validate report.
fn rows<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    let needle = format!("| {code} |");
    out.lines().filter(|l| l.contains(&needle)).collect()
}

fn count(out: &str, code: &str) -> usize {
    rows(out, code).len()
}

/// Every finding code in a validate report.
fn codes(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| l.strip_prefix("| "))
        .filter_map(|l| l.split(" |").next())
        .filter(|c| c.len() == 4 && (c.starts_with('E') || c.starts_with('W') || c.starts_with('I')))
        .map(str::to_string)
        .collect()
}

// ── TC-TRS-USERTYPE-001: declaration and W770 ────────────────────────────────

#[test]
fn a_well_formed_declaration_validates_cleanly() {
    let m = Model::life();
    let (out, c) = m.validate();
    assert_eq!(c, 0, "{out}");
    assert!(codes(&out).is_empty(), "no finding at all: {out}");
}

#[test]
fn each_declaration_defect_is_one_w770_and_the_type_is_ignored() {
    let cases: &[(&str, &str, &str)] = &[
        ("habit", "[types.habit]\nidPrefix = \"HAB\"\n", "not a valid type name"),
        ("Asset", "[types.Asset]\ndescription = \"x\"\n", "built-in element type"),
        ("Unknown", "[types.Unknown]\n", "built-in element type"),
        ("Keptby", "[types.Keptby]\n[linkTypes.keptBy]\n", "link type"),
        ("Habit", "[types.Habit]\nidPrefix = \"hab\"\n", "idPrefix"),
        ("Habit", "[types.Habit]\nidPrefix = \"REQ\"\n", "built-in prefix"),
        ("Habit", "[types.Habit]\nidPrefix = \"STK\"\n[ids.prefixes]\nRequirement = [\"STK\"]\n", "[ids.prefixes]"),
        ("Habit", "[types.Habit.fields.x]\ntype = \"float\"\n", "unknown value type"),
        ("Habit", "[types.Habit.fields.x]\ntype = \"enum\"\n", "no `values`"),
        ("Habit", "[types.Habit.fields.x]\ntype = \"integer\"\ndefault = \"many\"\n", "default"),
        ("Habit", "[types.Habit]\nlinks = [\"keptBy\"]\n", "undeclared link type"),
        ("Habit", "[types.Habit]\ntraceLinks = [\"verifies\"]\n", "traceLinks"),
        ("Habit", "[types.Habit]\nrenamedFrom = [\"Routine\"]\n[types.Routine]\nrenamedFrom = [\"Habit\"]\n", "rename"),
    ];
    for (ty, toml, needle) in cases {
        let m = Model::new(toml);
        m.write(&format!("Things/{}-ok.md", ty.to_lowercase()), &format!("---\ntype: {ty}\nname: Thing\n---\n\nX.\n"));
        let (out, _c) = m.validate();
        let w = rows(&out, "W770");
        assert!(w.iter().any(|r| r.contains(needle) && r.contains(ty)), "{ty}/{needle}: a W770 naming the defect: {out}");
        if *ty != "Asset" {
            assert!(
                rows(&out, "E005").iter().any(|r| r.contains("Thing") || r.contains("Things")),
                "{ty}/{needle}: an element of the ignored type is E005: {out}"
            );
        }
    }
}

#[test]
fn an_unknown_key_is_w770_and_the_type_stays_usable() {
    let m = Model::new("[types.Habit]\nidPrefx = \"HAB\"\n");
    m.write("Things/Run.md", "---\ntype: Habit\nname: Run\n---\n\nX.\n");
    let (out, _c) = m.validate();
    assert_eq!(count(&out, "W770"), 1, "{out}");
    assert!(rows(&out, "W770")[0].contains("idPrefx"), "{out}");
    assert_eq!(count(&out, "E005"), 0, "{out}");
}

#[test]
fn a_model_without_types_raises_nothing_new() {
    let m = Model::new("");
    m.write("Things/Run.md", "---\ntype: Habit\nname: Run\n---\n\nX.\n");
    let (out, _c) = m.validate();
    for code in ["W770", "W771", "W772", "E770", "E771"] {
        assert_eq!(count(&out, code), 0, "{code}: {out}");
    }
    assert_eq!(count(&out, "E005"), 1, "{out}");
}

// ── TC-TRS-USERTYPE-002: identity and ids ───────────────────────────────────

#[test]
fn ids_of_an_id_identified_type_are_checked_and_allocated() {
    let m = Model::life();
    m.write("Habits/HAB-1.md", "---\ntype: Habit\nid: HAB-1\nname: Bad id\nstatus: active\ncustom_fields:\n  cadence: daily\nlinks:\n  keptBy: People::Ana\n---\n\nX.\n");
    let (out, _c) = m.validate();
    assert!(rows(&out, "E006").iter().any(|r| r.contains("HAB-1")), "{out}");

    let m = Model::life();
    m.write("Habits/Other/HAB-001.md", HAB_001);
    let (out, _c) = m.validate();
    assert!(count(&out, "E101") >= 1, "duplicate id: {out}");

    let m = Model::life();
    m.write("Habits/HAB-002.md", "---\ntype: Habit\nid: HAB-002\nstatus: active\ncustom_fields:\n  cadence: daily\nlinks:\n  keptBy: People::Ana\n---\n\nNo name.\n");
    let (out, _c) = m.validate();
    assert!(rows(&out, "E004").iter().any(|r| r.contains("`name`")), "{out}");

    let m = Model::new(LIFE_TOML);
    let (o, e, c) = m.run(&["next-id", "HAB-RUN"]);
    assert_eq!(c, 0, "{e}");
    assert_eq!(o.lines().next().unwrap_or(""), "HAB-RUN-001", "{o}");
}

#[test]
fn ids_prefixes_accepts_a_declared_type() {
    let m = Model::new(&format!("{LIFE_TOML}\n[ids.prefixes]\nHabit = [\"HB\"]\n"));
    m.write("People/Ana.md", ANA);
    m.write("Habits/HB-001.md", &HAB_001.replace("HAB-001", "HB-001"));
    let (out, c) = m.validate();
    assert_eq!(c, 0, "{out}");
    assert_eq!(count(&out, "W046"), 0, "{out}");
    assert_eq!(count(&out, "E006"), 0, "{out}");
}

#[test]
fn a_name_identified_type_resolves_by_qualified_name() {
    let m = Model::life();
    let (o, e, c) = m.run(&["show", "People::Ana", "--json"]);
    assert_eq!(c, 0, "{e}");
    let v: serde_json::Value = serde_json::from_str(&o).unwrap();
    assert_eq!(v["type"], "Person", "{v}");
    let (out, _c) = m.validate();
    assert_eq!(count(&out, "E632"), 0, "keptBy People::Ana resolves: {out}");
}

// ── TC-TRS-USERTYPE-003: typed fields ───────────────────────────────────────

#[test]
fn field_values_are_typed() {
    let bad = |field: &str, value: &str| {
        let m = Model::life();
        let text = HAB_001.replace(&format!("  {field}: "), &format!("  {field}: {value} #"));
        m.write("Habits/HAB-001.md", &text);
        m.validate().0
    };
    let out = bad("cadence", "daly");
    assert_eq!(count(&out, "E770"), 1, "{out}");
    assert!(rows(&out, "E770")[0].contains("cadence") && rows(&out, "E770")[0].contains("daly"), "{out}");
    assert_eq!(count(&bad("target", "\"30 kg\""), "E770"), 1);
    assert_eq!(count(&bad("target", "0"), "E770"), 1, "below the range");
    assert_eq!(count(&bad("target", "[1, 2]"), "E770"), 1, "a list where a scalar is declared");
    assert_eq!(count(&bad("startedOn", "2026-02-30"), "E770"), 1, "not a calendar date");
    let ok = bad("target", "\"30 h\"");
    assert_eq!(count(&ok, "E770"), 0, "{ok}");
}

#[test]
fn every_value_type_is_checked() {
    let toml = r#"
[types.Thing]
openFields = false
[types.Thing.fields.n]
type = "integer"
[types.Thing.fields.b]
type = "boolean"
[types.Thing.fields.at]
type = "datetime"
[types.Thing.fields.who]
type = "user"
[types.Thing.fields.tags]
type = "string"
list = true
[types.Thing.fields.code]
type = "string"
pattern = '^[A-Z]{3}$'
[users]
ana = "Ana"
"#;
    let good = "---\ntype: Thing\nname: Good\ncustom_fields:\n  n: 3\n  b: true\n  at: 2026-01-05T10:00:00Z\n  who: ana\n  tags: [a, b]\n  code: ABC\n---\n\nX.\n";
    let m = Model::new(toml);
    m.write("Things/Good.md", good);
    let (out, c) = m.validate();
    assert_eq!(c, 0, "{out}");
    assert!(codes(&out).is_empty(), "{out}");
    for (field, value) in [("n", "2.5"), ("b", "yes"), ("at", "2026-01-05"), ("who", "bob"), ("tags", "a"), ("code", "ABCD")] {
        let m = Model::new(toml);
        let text = good.replace(&format!("  {field}: "), &format!("  {field}: {value} #"));
        m.write("Things/Good.md", &text);
        let (out, _c) = m.validate();
        assert_eq!(count(&out, "E770"), 1, "{field}={value}: {out}");
    }
}

#[test]
fn required_and_undeclared_fields() {
    let m = Model::life();
    m.write("Habits/HAB-001.md", &HAB_001.replace("  cadence: daily", "  cadance: daily"));
    let (out, _c) = m.validate();
    assert_eq!(count(&out, "E004"), 1, "{out}");
    assert!(rows(&out, "E004")[0].contains("cadence"), "{out}");
    assert_eq!(count(&out, "W771"), 1, "{out}");
    assert!(rows(&out, "W771")[0].contains("cadance"), "{out}");

    // openFields switches W771 off; mg_* keys are always exempt.
    let m = Model::new(&LIFE_TOML.replace("home = \"Habits\"", "home = \"Habits\"\nopenFields = true"));
    m.write("People/Ana.md", &ANA.replace("  email:", "  mg_kind: x\n  email:"));
    m.write("Habits/HAB-001.md", &HAB_001.replace("  target: 30", "  target: 30\n  mood: good"));
    let (out, _c) = m.validate();
    assert_eq!(count(&out, "W771"), 0, "{out}");
}

#[test]
fn a_unit_value_is_converted_for_display_and_a_default_is_shown() {
    let m = Model::new(&LIFE_TOML.replace("[types.Habit.fields.startedOn]\ntype = \"date\"", "[types.Habit.fields.startedOn]\ntype = \"date\"\n[types.Habit.fields.place]\ntype = \"string\"\ndefault = \"park\""));
    m.write("People/Ana.md", ANA);
    m.write("Habits/HAB-001.md", &HAB_001.replace("  target: 30", "  target: \"30 h\""));
    let (out, c) = m.validate();
    assert_eq!(c, 0, "{out}");
    let (o, e, c) = m.run(&["show", "HAB-001"]);
    assert_eq!(c, 0, "{e}");
    assert!(o.contains("1800 min"), "{o}");
    assert!(o.contains("park") && o.contains("(default)"), "{o}");
    assert!(!m.read("Habits/HAB-001.md").contains("park"), "a default is never written");
}

// ── TC-TRS-USERTYPE-004: statuses ───────────────────────────────────────────

#[test]
fn statuses_come_from_the_declaration() {
    let m = Model::life();
    m.write("Habits/HAB-001.md", &HAB_001.replace("status: active", "status: paused"));
    assert_eq!(count(&m.validate().0, "E007"), 0);

    m.write("Habits/HAB-001.md", &HAB_001.replace("status: active", "status: done"));
    let (out, _c) = m.validate();
    assert_eq!(count(&out, "E007"), 1, "{out}");
    let r = rows(&out, "E007")[0];
    assert!(r.contains("active") && r.contains("paused") && r.contains("retired"), "{out}");

    // The default lifecycle is draft/active/retired.
    let m = Model::new("[types.Note]\n");
    for s in ["draft", "active", "retired"] {
        m.write("Notes/N.md", &format!("---\ntype: Note\nname: N\nstatus: {s}\n---\n\nX.\n"));
        assert_eq!(count(&m.validate().0, "E007"), 0, "{s}");
    }
    m.write("Notes/N.md", "---\ntype: Note\nname: N\nstatus: approved\n---\n\nX.\n");
    assert_eq!(count(&m.validate().0, "E007"), 1);

    // `statuses = []`: no lifecycle, any status is E007.
    let m = Model::life();
    m.write("People/Ana.md", &ANA.replace("name: Ana", "name: Ana\nstatus: active"));
    assert_eq!(count(&m.validate().0, "E007"), 1);
}

// ── TC-TRS-USERTYPE-005: admissible links ───────────────────────────────────

#[test]
fn links_and_trace_links_are_admitted_by_the_declaration() {
    let m = Model::life();
    m.write("Possessions/POS-004.md", &POS_004.replace("  ownedBy: People::Ana", "  ownedBy: People::Ana\n  keptBy: People::Ana"));
    let (out, _c) = m.validate();
    assert!(rows(&out, "E771").iter().any(|r| r.contains("keptBy")), "{out}");

    let m = Model::life();
    m.write("Habits/HAB-001.md", &HAB_001.replace("status: active", "status: active\nverifies: [People::Ana]"));
    let (out, _c) = m.validate();
    assert!(rows(&out, "E771").iter().any(|r| r.contains("verifies")), "{out}");

    let m = Model::life();
    m.write("Habits/HAB-001.md", &HAB_001.replace("status: active", "status: active\nfeatures:\n  - name: x"));
    let (out, _c) = m.validate();
    assert!(rows(&out, "W771").iter().any(|r| r.contains("features")), "{out}");
    assert_eq!(count(&out, "W047"), 0, "{out}");
}

#[test]
fn a_declared_control_that_satisfies_a_leaf_requirement_clears_w300() {
    let toml = "[types.Control]\nidPrefix = \"CTL\"\ntraceLinks = [\"satisfies\"]\n";
    let req = "---\ntype: Requirement\nid: REQ-LIFE-001\nname: Locks\nstatus: approved\nreqDomain: system\n---\n\nThe house shall be locked at night.\n";
    let m = Model::new(toml);
    m.write("Requirements/REQ-LIFE-001.md", req);
    let (before, _c) = m.validate();
    assert!(rows(&before, "W300").iter().any(|r| r.contains("REQ-LIFE-001")), "{before}");
    m.write("Controls/CTL-001.md", "---\ntype: Control\nid: CTL-001\nname: Night check\nstatus: active\nsatisfies: [REQ-LIFE-001]\n---\n\nCheck the doors.\n");
    let (after, _c) = m.validate();
    assert!(!rows(&after, "W300").iter().any(|r| r.contains("REQ-LIFE-001")), "{after}");
    assert_eq!(count(&after, "E771"), 0, "{after}");
}

#[test]
fn metadata_annotates_accepts_a_declared_type() {
    let m = Model::life();
    m.write(
        "Profile/Tracked.md",
        "---\ntype: MetadataDef\nname: Tracked\nannotates: [Habit]\nfeatures:\n  - name: since\n    typedBy: ScalarValues::String\n---\n\nTracked.\n",
    );
    m.write("Habits/HAB-001.md", &HAB_001.replace("status: active", "status: active\nmetadata:\n  - type: Profile::Tracked\n    since: \"2026\""));
    let (out, _c) = m.validate();
    assert_eq!(count(&out, "E318"), 0, "{out}");
    assert_eq!(count(&out, "W630"), 0, "{out}");
}

// ── TC-TRS-USERTYPE-006: discovery ──────────────────────────────────────────

#[test]
fn e005_lists_the_declared_types() {
    let m = Model::life();
    m.write("Habits/HAB-009.md", &HAB_001.replace("type: Habit", "type: Habbit").replace("HAB-001", "HAB-009"));
    let (out, _c) = m.validate();
    let r = rows(&out, "E005");
    assert_eq!(r.len(), 1, "{out}");
    assert!(r[0].contains("Habit, Person, Possession"), "{out}");

    let m = Model::new("");
    m.write("A/B.md", "---\ntype: Habbit\nname: B\n---\n\nX.\n");
    let (out, _c) = m.validate();
    assert!(rows(&out, "E005")[0].contains("[types."), "{out}");
}

#[test]
fn the_types_command_lists_the_vocabulary() {
    let m = Model::life();
    let (o, e, c) = m.run(&["types", "--json"]);
    assert_eq!(c, 0, "{e}");
    let v: serde_json::Value = serde_json::from_str(&o).unwrap();
    let types = v["types"].as_array().unwrap();
    assert_eq!(types.len(), 3, "{v}");
    let habit = types.iter().find(|t| t["name"] == "Habit").unwrap();
    assert_eq!(habit["idPrefix"], "HAB");
    assert_eq!(habit["identity"], "id");
    assert!(habit["fields"].as_array().unwrap().iter().any(|f| f["name"] == "cadence" && f["required"] == true));
    let (t, _e, c) = m.run(&["types"]);
    assert_eq!(c, 0);
    assert!(t.contains("Habit") && t.contains("Possession") && t.contains("Person"), "{t}");

    let bad = Model::new("[types.Asset]\n");
    let (o, _e, _c) = bad.run(&["types", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&o).unwrap();
    assert!(v["ignored"].as_array().unwrap().iter().any(|d| d.as_str().is_some_and(|s| s.contains("Asset"))), "{v}");
}

#[test]
fn help_search_tasks_and_agent_instructions_include_declared_types() {
    let m = Model::life();
    let (h, e, c) = m.run(&["help", "Habit"]);
    assert_eq!(c, 0, "{e}");
    assert!(h.contains("cadence") && h.contains("HAB") && h.contains("daily"), "{h}");
    let (s, _e, _c) = m.run(&["help", "--search", "recurring"]);
    assert!(s.contains("Habit"), "{s}");
    let (t, _e, _c) = m.run(&["help", "tasks"]);
    assert!(t.contains("Habit"), "{t}");

    let (a, _e, c) = m.run(&["--agent-instructions"]);
    assert_eq!(c, 0);
    assert!(a.contains("## Project element types"), "section present");
    let section = &a[a.find("## Project element types").unwrap()..];
    for ty in ["Habit", "Person", "Possession"] {
        assert!(section.contains(ty), "{ty}");
    }
    let none = Model::new("");
    let (a, _e, _c) = none.run(&["--agent-instructions"]);
    assert!(!a.contains("## Project element types"));
}

// ── TC-TRS-USERTYPE-007: authoring and reading surfaces ─────────────────────

#[test]
fn template_prints_a_skeleton_that_validates_once_filled() {
    let m = Model::life();
    let (t, e, c) = m.run(&["template", "Habit"]);
    assert_eq!(c, 0, "{e}");
    assert!(t.contains("type: Habit") && t.contains("cadence") && t.contains("daily | weekly | monthly"), "{t}");
    assert!(t.contains("Habits"), "home is the suggested location: {t}");
    assert!(t.contains("id: HAB-PREFIX-001"), "{t}");
    let filled = t.replace("<name>", "New habit").replace("cadence: <cadence>", "cadence: weekly").replace("keptBy: <Person>", "keptBy: People::Ana");
    m.write("Habits/HAB-PREFIX-001.md", &filled);
    let (out, c) = m.validate();
    assert_eq!(c, 0, "{filled}\n{out}");
    assert!(codes(&out).is_empty(), "{filled}\n{out}");
}

#[test]
fn set_checks_a_declared_field_before_writing() {
    let m = Model::life();
    let before = m.read("Habits/HAB-001.md");
    let (_o, e, c) = m.run(&["set", "HAB-001", "custom.cadence=daly"]);
    assert_eq!(c, 1, "{e}");
    assert!(e.contains("E770") || e.contains("daily"), "{e}");
    assert_eq!(m.read("Habits/HAB-001.md"), before, "nothing written");

    let (_o, e, c) = m.run(&["set", "HAB-001", "custom.cadence=weekly"]);
    assert_eq!(c, 0, "{e}");
    assert!(m.read("Habits/HAB-001.md").contains("cadence: weekly"));
    let (out, c) = m.validate();
    assert_eq!(c, 0, "{out}");

    let (_o, e, c) = m.run(&["set", "HAB-001", "status=paused"]);
    assert_eq!(c, 0, "{e}");
    let (_o, _e, c) = m.run(&["set", "HAB-001", "status=done"]);
    assert_eq!(c, 1, "a status outside the lifecycle is refused");
}

#[test]
fn list_show_find_and_where_accept_a_declared_type() {
    let m = Model::life();
    m.write("Habits/HAB-002.md", &HAB_001.replace("HAB-001", "HAB-002").replace("target: 30", "target: 10").replace("Morning run", "Stretch"));
    let (o, e, c) = m.run(&["list", "Habit", "--json"]);
    assert_eq!(c, 0, "{e}");
    let v: serde_json::Value = serde_json::from_str(&o).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 2, "{v}");
    let (o, e, c) = m.run(&["list", "Habit", "--where", "custom.target>20", "--json"]);
    assert_eq!(c, 0, "{e}");
    let v: serde_json::Value = serde_json::from_str(&o).unwrap();
    let ids: Vec<&str> = v.as_array().unwrap().iter().filter_map(|e| e["id"].as_str()).collect();
    assert_eq!(ids, vec!["HAB-001"], "{v}");
    let (o, _e, c) = m.run(&["list", "Habit", "--where", "custom.startedOn>=2026-01-01", "--json"]);
    assert_eq!(c, 0);
    assert_eq!(serde_json::from_str::<serde_json::Value>(&o).unwrap().as_array().unwrap().len(), 2);

    let (s, _e, c) = m.run(&["show", "HAB-001"]);
    assert_eq!(c, 0);
    assert!(s.contains("cadence") && s.contains("30 min") && s.contains("2026-01-05"), "{s}");
    assert!(s.contains("{{HAB-001.target}}") || s.contains("30 min"), "{s}");
    let (j, _e, _c) = m.run(&["show", "HAB-001", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&j).unwrap();
    assert_eq!(v["type"], "Habit", "{v}");
    assert!(v["docRendered"].as_str().is_none_or(|d| d.contains("30 min")), "{v}");
}

#[test]
fn a_declared_field_is_a_value_reference() {
    let m = Model::life();
    let (out, _c) = m.validate();
    assert_eq!(count(&out, "E331"), 0, "{out}");
    let (o, _e, c) = m.run(&["refs", "HAB-001.target"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("HAB-001"), "{o}");
}

#[test]
fn export_html_renders_the_declared_fields() {
    let m = Model::life();
    let out = m.root.join("site");
    let (_o, e, c) = m.run(&["export-html", "--out", out.to_str().unwrap()]);
    assert_eq!(c, 0, "{e}");
    let mut found = false;
    for entry in walk(&out) {
        let t = std::fs::read_to_string(&entry).unwrap_or_default();
        if t.contains("HAB-001") && t.contains("cadence") && t.contains("daily") {
            found = true;
        }
    }
    assert!(found, "an exported page shows HAB-001's fields");
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else {
                out.push(p);
            }
        }
    }
    out
}

#[test]
fn capabilities_lists_user_types() {
    let (o, _e, c) = run(None, &["capabilities", "--json"]);
    assert_eq!(c, 0);
    let v: serde_json::Value = serde_json::from_str(&o).unwrap();
    assert_eq!(v["modelFormat"]["userTypes"]["since"], "0.67.0", "{v}");
}

// ── TC-TRS-USERTYPE-008: SysML v2 export ────────────────────────────────────

#[test]
fn export_sysml_emits_semantic_metadata_keywords() {
    let m = Model::life();
    let (o, e, c) = m.run(&["export-sysml"]);
    assert_eq!(c, 0, "{e}");
    assert!(o.contains("metadata def Habit :> SemanticMetadata"), "{o}");
    assert!(o.contains("#Habit occurrence 'HAB-001'"), "{o}");
    assert!(o.contains("#Possession item 'POS-004'"), "{o}");
    assert!(o.contains("cadence"), "{o}");
}

// ── TC-TRS-USERTYPE-009: renames and types migrate ──────────────────────────

#[test]
fn renamed_names_are_w772_and_migrate_rewrites_them() {
    let toml = LIFE_TOML
        .replace("[types.Habit.fields.cadence]", "[types.Habit.renamed]\nfields = { freq = \"cadence\" }\nstatuses = { ongoing = \"active\" }\n[types.Habit.fields.cadence]")
        .replace("[types.Person]\n", "[types.Person]\nrenamedFrom = [\"Contact\"]\n");
    let m = Model::new(&toml);
    m.write("People/Ana.md", &ANA.replace("type: Person", "type: Contact"));
    m.write("Habits/HAB-001.md", &HAB_001.replace("cadence: daily", "freq: daily").replace("status: active", "status: ongoing"));
    let (out, _c) = m.validate();
    assert_eq!(count(&out, "W772"), 3, "{out}");
    assert_eq!(count(&out, "E004"), 0, "{out}");
    assert_eq!(count(&out, "E005"), 0, "{out}");
    assert_eq!(count(&out, "E007"), 0, "{out}");

    let before_h = m.read("Habits/HAB-001.md");
    let before_p = m.read("People/Ana.md");
    let (o, e, c) = m.run(&["types", "migrate", "--dry-run"]);
    assert_eq!(c, 0, "{e}");
    assert!(o.contains("HAB-001") && o.contains("freq"), "{o}");
    assert_eq!(m.read("Habits/HAB-001.md"), before_h, "--dry-run writes nothing");
    assert_eq!(m.read("People/Ana.md"), before_p, "--dry-run writes nothing");

    let (_o, e, c) = m.run(&["types", "migrate"]);
    assert_eq!(c, 0, "{e}");
    let h = m.read("Habits/HAB-001.md");
    assert!(h.contains("cadence: daily") && h.contains("status: active") && !h.contains("freq"), "{h}");
    assert!(m.read("People/Ana.md").contains("type: Person"));
    let (out, c) = m.validate();
    assert_eq!(c, 0, "{out}");
    assert!(codes(&out).is_empty(), "{out}");
}

#[test]
fn migrate_drop_removes_an_undeclared_field() {
    let m = Model::life();
    m.write("Habits/HAB-001.md", &HAB_001.replace("  target: 30", "  target: 30\n  mood:\n    - good\n    - calm"));
    assert_eq!(count(&m.validate().0, "W771"), 1);
    let (_o, e, c) = m.run(&["types", "migrate", "Habit", "--drop", "mood"]);
    assert_eq!(c, 0, "{e}");
    let h = m.read("Habits/HAB-001.md");
    assert!(!h.contains("mood") && !h.contains("calm") && h.contains("target: 30"), "{h}");
    assert!(codes(&m.validate().0).is_empty());
}

// ── TC-TRS-USERTYPE-010: the life example ───────────────────────────────────

#[test]
fn the_life_example_validates_with_no_error() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/life/model");
    let (o, e, c) = run(Some(&root), &["validate"]);
    assert_eq!(c, 0, "{o}\n{e}");
    assert!(rows(&o, "E005").is_empty(), "{o}");
    let (t, _e, c) = run(Some(&root), &["types", "--json"]);
    assert_eq!(c, 0);
    let v: serde_json::Value = serde_json::from_str(&t).unwrap();
    assert_eq!(v["types"].as_array().unwrap().len(), 5, "{v}");
}

// ── TC-TRS-USERTYPE-008: the baseline manifest records the vocabulary ───────

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git").arg("-C").arg(dir).args(args).output().expect("git").status.success();
    assert!(ok, "git {args:?}");
}

#[test]
fn a_baseline_records_the_vocabulary_and_verify_warns_when_it_changes() {
    let m = Model::life();
    git(&m.root, &["init", "-q"]);
    git(&m.root, &["config", "user.email", "t@t"]);
    git(&m.root, &["config", "user.name", "t"]);
    git(&m.root, &["add", "-A"]);
    git(&m.root, &["commit", "-qm", "init"]);
    let (o, e, c) = m.run(&["baseline", "create", "--tag", "t1"]);
    assert_eq!(c, 0, "{o}{e}");
    git(&m.root, &["add", "-A"]);
    git(&m.root, &["commit", "-qm", "baseline"]);
    let manifest = walk(&m.root.join("baselines")).into_iter().find(|p| p.extension().is_some_and(|x| x == "json")).expect("a manifest");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(manifest).unwrap()).unwrap();
    assert!(v["vocabularyDigest"].as_str().is_some_and(|d| d.starts_with("blake3:")), "{v}");
    let (o, _e, c) = m.run(&["baseline", "verify", "--all"]);
    assert_eq!(c, 0, "{o}");
    assert!(!o.contains("vocabulary"), "{o}");
    // A changed declaration: a warning, not a failure.
    m.write(".syscribe.toml", &format!("{LIFE_TOML}\n[types.Person.fields.nickname]\ntype = \"string\"\n"));
    let (o, _e, c) = m.run(&["baseline", "verify", "--all"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("vocabulary in .syscribe.toml changed since the seal"), "{o}");
}

// ── TC-TRS-USERTYPE-010: stereotype templates and help (owner decision 2) ────

const SAFETY_DEF: &str = "---\ntype: MetadataDef\nname: SafetyGoalTag\nannotates:\n  - Requirement\nfeatures:\n  - name: asil\n    typedBy: ScalarValues::String\n    enumValues: [QM, A, B, C, D]\n    multiplicity: \"1\"\n  - name: ftti\n    typedBy: ScalarValues::Real\n    unit: ms\n---\n\nMarks a safety goal.\n";

#[test]
fn a_stereotype_has_a_template_and_a_help_page() {
    let m = Model::new("");
    m.write("Profiles/SafetyGoalTag.md", SAFETY_DEF);
    let (o, e, c) = m.run(&["template", "Requirement", "--stereotype", "SafetyGoalTag"]);
    assert_eq!(c, 0, "{e}");
    assert!(o.contains("metadata:\n  - type: Profiles::SafetyGoalTag"), "{o}");
    assert!(o.contains("    asil: QM   #"), "{o}");
    assert!(o.contains("    # ftti: \"0 ms\""), "{o}");
    let fm_end = o.match_indices("\n---").nth(0).map(|(i, _)| i).unwrap();
    assert!(o.find("metadata:").unwrap() < fm_end, "metadata inside the frontmatter: {o}");
    // Not admitted by annotates: refused.
    let (_o, e, c) = m.run(&["template", "PartDef", "--stereotype", "SafetyGoalTag"]);
    assert_eq!(c, 1);
    assert!(e.contains("annotates Requirement, not PartDef"), "{e}");
    // An unknown stereotype names the defined ones.
    let (_o, e, c) = m.run(&["template", "Requirement", "--stereotype", "Nope"]);
    assert_eq!(c, 1);
    assert!(e.contains("Profiles::SafetyGoalTag"), "{e}");
    // help <MetadataDef>
    let (o, _e, c) = m.run(&["help", "SafetyGoalTag"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("Annotates: Requirement"), "{o}");
    assert!(o.contains("| asil |"), "{o}");
    assert!(o.contains("template Requirement --stereotype SafetyGoalTag"), "{o}");
}
