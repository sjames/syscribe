//! TC-TRS-DATA-005 / REQ-TRS-DATA-005 (GH #628): `*` as an open end of a `range:` — on an `AttributeDef` and on a
//! `features:` entry that narrows its type — checked on the given end only, narrowed by closing an open end and never
//! by opening a closed one, and listed in the capability registry as `oneSidedRange`.
//!
//! Written before the implementation.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::data_types::{payload_range_violation, Interval};
use syscribe_model::resolver::Resolver;
use syscribe_model::walker::walk_model;

struct Model {
    root: PathBuf,
}

impl Model {
    /// A model with package `D` holding `files` (path under `D/`, content), and `.syscribe.toml` when given.
    fn new(files: &[(&str, String)], toml: Option<&str>) -> Model {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-osr-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        let m = Model { root };
        m.write("_index.md", "---\ntype: Package\nname: Root\n---\n\nRoot.\n");
        m.write("D/_index.md", "---\ntype: Package\nname: D\n---\n\nTypes.\n");
        for (p, c) in files {
            m.write(&format!("D/{p}"), c);
        }
        if let Some(t) = toml {
            m.write(".syscribe.toml", t);
        }
        m
    }

    fn write(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }

    fn run(&self, args: &[&str]) -> String {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).args(args).stdin(Stdio::null()).output().unwrap();
        format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
    }

    fn validate(&self) -> String {
        self.run(&["validate"])
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn attr(name: &str, fm: &str) -> (&'static str, String) {
    (Box::leak(format!("{name}.md").into_boxed_str()), format!("---\ntype: AttributeDef\nname: {name}\n{fm}---\n\n{name}.\n"))
}

/// A part definition `D::User` with the given inline `features:` entries (flow mappings).
fn user(entries: &[&str]) -> (&'static str, String) {
    let feats: String = entries.iter().map(|e| format!("  - {e}\n")).collect();
    ("User.md", format!("---\ntype: PartDef\nname: User\ntestExempt: \"a fixture\"\nfeatures:\n{feats}---\n\nU.\n"))
}

fn rows<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines().filter(|l| l.contains(&format!("| {code} |"))).collect()
}

const OPEN: &[&str] = &["[0, *)", "(0, *)", "(*, 85]", "(*, 85)", "0..*", "*..85", "[ -40 , * )", "-1.5..*"];

// ── forms ────────────────────────────────────────────────────────────────────

#[test]
fn the_parser_reads_an_open_end_as_unbounded() {
    let i = Interval::parse("0..*").unwrap();
    assert!(i.contains(0.0) && i.contains(1e300) && !i.contains(-0.001));
    let i = Interval::parse("(0, *)").unwrap();
    assert!(!i.contains(0.0) && i.contains(1e-9) && i.contains(1e300));
    let i = Interval::parse("*..85").unwrap();
    assert!(i.contains(85.0) && i.contains(-1e300) && !i.contains(85.5));
    let i = Interval::parse("(*, 85)").unwrap();
    assert!(!i.contains(85.0) && i.contains(84.9));
    for bad in ["[0, *]", "[*, 85]", "(*, *)", "*..*", "[0, inf)", "(0, +inf)", "0..inf", "(-inf, 5]", "0..", "..5", "[0, ∞)"] {
        assert!(Interval::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn every_open_form_validates_on_a_type_and_on_an_entry() {
    for r in OPEN {
        let m = Model::new(&[attr("T", &format!("range: \"{r}\"\n")), user(&[&format!("{{name: v, type: Attribute, range: \"{r}\"}}")])], None);
        let out = m.validate();
        assert!(rows(&out, "E680").is_empty(), "{r}: {out}");
    }
}

#[test]
fn a_square_bracket_on_an_open_end_both_ends_open_and_inf_are_e680_naming_star() {
    for (r, why) in [
        ("[0, *]", "round"),
        ("[*, 85]", "round"),
        ("(*, *)", "both ends"),
        ("*..*", "both ends"),
        ("[0, inf)", "`*`"),
        ("(0, +inf)", "`*`"),
        ("0..inf", "`*`"),
        ("(-inf, 85]", "`*`"),
        ("[0, ∞)", "`*`"),
    ] {
        let m = Model::new(&[attr("T", &format!("range: \"{r}\"\n")), user(&[&format!("{{name: v, type: Attribute, range: \"{r}\"}}")])], None);
        let out = m.validate();
        let e = rows(&out, "E680");
        assert_eq!(e.len(), 2, "{r}: one on the type, one on the entry: {out}");
        assert!(e.iter().all(|l| l.contains(why) && l.contains("`*`")), "{r}: {e:?}");
    }
}

// ── values ───────────────────────────────────────────────────────────────────

#[test]
fn a_default_is_checked_against_the_given_end_only() {
    for (r, ok, bad) in [("(0, *)", "1e9", "0"), ("0..*", "0", "-1"), ("(*, 85]", "-1000", "86"), ("(*, 85)", "84.9", "85")] {
        let good = Model::new(&[attr("T", &format!("range: \"{r}\"\ndefault: {ok}\n"))], None);
        let out = good.validate();
        assert!(rows(&out, "E681").is_empty(), "{r} default {ok}: {out}");
        let wrong = Model::new(&[attr("T", &format!("range: \"{r}\"\ndefault: {bad}\n"))], None);
        let out = wrong.validate();
        let e = rows(&out, "E681");
        assert_eq!(e.len(), 1, "{r} default {bad}: {out}");
        assert!(e[0].contains(r), "the message gives the range as written: {e:?}");
    }
}

#[test]
fn a_bound_value_is_checked_against_the_given_end_only() {
    let m = Model::new(
        &[
            attr("Temp", "range: \"(*, 85]\"\n"),
            attr("Mass", "range: \"[0, *)\"\nunit: kg\n"),
            user(&[
                "{name: cold, typedBy: D::Temp, value: -273}",
                "{name: hot, typedBy: D::Temp, value: 90}",
                "{name: heavy, typedBy: D::Mass, value: \"2000 g\"}",
                "{name: negative, typedBy: D::Mass, value: \"-1 g\"}",
                "{name: narrowed, type: Attribute, range: \"(0, *)\", value: 0}",
            ]),
        ],
        None,
    );
    let out = m.validate();
    let e = rows(&out, "E682");
    assert_eq!(e.len(), 3, "{out}");
    assert!(e.iter().any(|l| l.contains("hot") && l.contains("(*, 85]")), "{e:?}");
    assert!(e.iter().any(|l| l.contains("negative") && l.contains("[0, *)")), "{e:?}");
    assert!(e.iter().any(|l| l.contains("narrowed")), "{e:?}");
    assert!(!e.iter().any(|l| l.contains("cold") || l.contains("heavy")), "{e:?}");
}

#[test]
fn a_payload_literal_is_checked_against_the_given_end_only() {
    let m = Model::new(&[attr("Level", "range: \"(*, 250]\"\nunit: m\n")], None);
    let els = walk_model(&m.root).unwrap();
    let r = Resolver::new(&els);
    assert!(payload_range_violation(&els, &r, "D::Level", None, "-1e6 m").is_none());
    assert!(payload_range_violation(&els, &r, "D::Level", None, "250").is_none());
    let why = payload_range_violation(&els, &r, "D::Level", None, "0.3 km").expect("300 m is above 250");
    assert!(why.contains("(*, 250]"), "{why}");
}

#[test]
fn a_value_bound_to_a_feature_parameter_is_checked_against_the_given_end_per_configuration() {
    let m = Model::new(&[], None);
    m.write("Types/_index.md", "---\ntype: Package\nname: Types\n---\n\nTypes.\n");
    m.write("Types/Channel.md", "---\ntype: AttributeDef\nname: Channel\nsupertype: ScalarValues::Integer\nrange: \"[120, *)\"\n---\n\nA channel.\n");
    m.write("Features/_index.md", "---\ntype: Package\nname: Features\n---\n\nFeatures.\n");
    m.write(
        "Features/Radio.md",
        "---\ntype: FeatureDef\nid: FEAT-RADIO-001\nname: Radio\ngroupKind: optional\nparameters:\n  - { name: channel, type: ScalarValues::Integer, range: \"1..200\", isRequired: true }\n---\n\nA radio.\n",
    );
    m.write("Parts/_index.md", "---\ntype: Package\nname: Parts\n---\n\nParts.\n");
    m.write("Parts/RadioDef.md", "---\ntype: PartDef\nname: RadioDef\nfeatures:\n  - { name: channel, typedBy: ScalarValues::Integer }\ntestExempt: \"a fixture\"\n---\n\nA radio.\n");
    m.write(
        "Parts/MainRadio.md",
        "---\ntype: Part\nname: MainRadio\ntypedBy: Parts::RadioDef\nappliesWhen: Features::Radio\nfeatures:\n  - name: channel\n    redefines: RadioDef::channel\n    typedBy: Types::Channel\n    value: \"{{Features::Radio.channel}}\"\n---\n\nThe main radio.\n",
    );
    for (id, v) in [("CONF-DEMO-001", 11), ("CONF-DEMO-002", 150)] {
        m.write(
            &format!("Configurations/{id}.md"),
            &format!("---\ntype: Configuration\nid: {id}\nname: \"{id}\"\nstatus: draft\nfeatureModel: Features\nfeatures:\n  Features::Radio: true\nparameterBindings:\n  Features::Radio.channel: {v}\n---\n\nA product.\n"),
        );
    }
    let out = m.validate();
    let e = rows(&out, "E682");
    assert_eq!(e.len(), 1, "{out}");
    assert!(e[0].contains("which is 11 in CONF-DEMO-001, outside the range [120, *) of Types::Channel"), "{e:?}");
    assert!(!e[0].contains("CONF-DEMO-002"), "{e:?}");
}

// ── narrowing ────────────────────────────────────────────────────────────────

#[test]
fn a_subtype_may_close_an_open_end_and_not_open_a_closed_one() {
    let base = attr("Mass", "range: \"[0, *)\"\n");
    for sub in ["[0, 100]", "(0, *)", "[0, *)", "5..*", "10..20"] {
        let m = Model::new(&[base.clone(), attr("Small", &format!("supertype: D::Mass\nrange: \"{sub}\"\n"))], None);
        let out = m.validate();
        assert!(rows(&out, "E683").is_empty(), "{sub}: {out}");
    }
    for sub in ["(*, 100]", "*..5", "[-1, *)"] {
        let m = Model::new(&[base.clone(), attr("Small", &format!("supertype: D::Mass\nrange: \"{sub}\"\n"))], None);
        let out = m.validate();
        let e = rows(&out, "E683");
        assert_eq!(e.len(), 1, "{sub}: {out}");
        assert!(e[0].contains("Small.md") && e[0].contains("[0, *)"), "{e:?}");
    }
    // a closed end of the supertype may not be opened
    let m = Model::new(&[attr("Temp", "range: \"[-40, 85]\"\n"), attr("Hot", "supertype: D::Temp\nrange: \"(*, 85]\"\n")], None);
    let out = m.validate();
    let e = rows(&out, "E683");
    assert_eq!(e.len(), 1, "{out}");
    assert!(e[0].contains("(*, 85] is not within [-40, 85]"), "{e:?}");
}

#[test]
fn an_entry_and_a_redefinition_may_close_an_open_end_and_not_open_a_closed_one() {
    let m = Model::new(
        &[
            attr("Mass", "range: \"[0, *)\"\n"),
            user(&["{name: ok, type: Attribute, typedBy: D::Mass, range: \"[1, 10]\"}", "{name: wide, type: Attribute, typedBy: D::Mass, range: \"(*, 10]\"}", "{name: t, type: Attribute, range: \"(*, 85]\"}"]),
            ("Narrow.md", "---\ntype: Part\nname: Narrow\ntypedBy: D::User\nfeatures:\n  - {name: t, range: \"[-40, 85]\"}\n---\n\nN.\n".to_string()),
            ("Opened.md", "---\ntype: Part\nname: Opened\ntypedBy: D::User\nfeatures:\n  - {name: t, range: \"[0, *)\"}\n---\n\nO.\n".to_string()),
        ],
        None,
    );
    let out = m.validate();
    let e = rows(&out, "E683");
    assert_eq!(e.len(), 2, "{out}");
    assert!(e.iter().any(|l| l.contains("User.md") && l.contains("wide") && l.contains("(*, 10]")), "{e:?}");
    assert!(e.iter().any(|l| l.contains("Opened.md") && l.contains("[0, *)") && l.contains("(*, 85]")), "{e:?}");
}

// ── output ───────────────────────────────────────────────────────────────────

#[test]
fn show_json_gives_the_range_as_written() {
    let m = Model::new(&[attr("Mass", "range: \"[0, *)\"\nunit: kg\n")], None);
    let out = m.run(&["show", "D::Mass", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert!(v.to_string().contains("\"[0, *)\""), "{v}");
}

// ── capability ───────────────────────────────────────────────────────────────

#[test]
fn the_registry_lists_one_sided_range_and_validate_advises_requiring_it() {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(["capabilities", "--json"]).stdin(Stdio::null()).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let c = &v["modelFormat"]["oneSidedRange"];
    assert_eq!(c["since"], "0.67.0", "{v}");
    assert_eq!(c["ref"], "GH #628", "{c}");

    let toml = "[syscribe]\nminVersion = \"0.66.0\"\n";
    for (what, files) in [
        ("type", vec![attr("Mass", "range: \"[0, *)\"\n")]),
        ("entry", vec![user(&["{name: m, type: Attribute, range: \"0..*\"}"])]),
    ] {
        let m = Model::new(&files, Some(toml));
        let out = m.validate();
        assert!(rows(&out, "W329").iter().any(|l| l.contains("oneSidedRange")), "{what}: {out}");
        let listed = Model::new(&files, Some("[syscribe]\nminVersion = \"0.66.0\"\nrequires = [\"oneSidedRange\"]\n"));
        assert!(!listed.validate().contains("oneSidedRange"), "{what}");
    }
    // a two-sided range uses nothing new
    let m = Model::new(&[attr("Mass", "range: \"[0, 100]\"\n")], Some(toml));
    assert!(!m.validate().contains("oneSidedRange"));
}
