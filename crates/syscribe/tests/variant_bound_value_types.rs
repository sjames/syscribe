//! TC-TRS-VARVAL-009 (REQ-TRS-VARVAL-009, GH #625): `validate` without `--config` checks a value bound to a feature
//! parameter against its data type in every stored Configuration and names the Configurations; the `--config` lens
//! names its own, once. The fixture is the issue's example (`fixtures/bound_value_types/model`): CONF-DEMO-001 binds
//! the channel to 11, CONF-DEMO-002 to 150 (outside `Types::Channel`'s `[1, 100]`), CONF-DEMO-003 does not select the
//! radio. Each test works on its own copy.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/bound_value_types/model");

const CHANNEL_002: &str = "feature 'channel' of 'Parts::MainRadio' is bound to {{Features::Radio.channel}}, which is 150 in CONF-DEMO-002, outside the range [1, 100] of Types::Channel";

struct Model {
    root: PathBuf,
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let t = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), t).unwrap();
        }
    }
}

impl Model {
    fn new(tag: &str) -> Model {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-bvt-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        copy_dir(Path::new(FIXTURE), &root);
        Model { root }
    }

    fn write(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).arg("validate").args(args).output().unwrap();
        (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The table rows of `validate` output carrying `code`.
fn rows<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines().filter(|l| l.contains(&format!("| {code} |"))).collect()
}

#[test]
fn plain_validate_names_the_configuration_whose_value_is_out_of_range() {
    let m = Model::new("plain");
    let (out, code) = m.run(&[]);
    assert_eq!(code, 1, "{out}");
    let e682 = rows(&out, "E682");
    assert_eq!(e682.len(), 1, "{out}");
    assert!(e682[0].contains("MainRadio.md") && e682[0].contains(CHANNEL_002), "{out}");
    assert!(!e682[0].contains("CONF-DEMO-001") && !e682[0].contains("CONF-DEMO-003"), "{out}");
}

#[test]
fn the_lens_names_its_configuration_once() {
    let m = Model::new("lens");
    let (out, code) = m.run(&["--config", "CONF-DEMO-002"]);
    assert_eq!(code, 1, "{out}");
    let e682 = rows(&out, "E682");
    assert_eq!(e682.len(), 1, "one finding, not one from the base check and one from the projection: {out}");
    assert!(e682[0].contains(CHANNEL_002), "{out}");
    for conf in ["CONF-DEMO-001", "CONF-DEMO-003"] {
        let (out, code) = m.run(&["--config", conf]);
        assert_eq!(code, 0, "{conf}: {out}");
        assert!(rows(&out, "E682").is_empty(), "{conf}: {out}");
    }
    let (out, code) = m.run(&["--all-configs"]);
    assert_eq!(code, 1, "{out}");
    let row = |c: &str| out.lines().find(|l| l.starts_with(&format!("| {c} |"))).unwrap_or_else(|| panic!("{c}: {out}")).to_string();
    assert!(row("CONF-DEMO-002").contains("| 1 |") && row("CONF-DEMO-002").contains("error"), "one error: {out}");
    assert!(row("CONF-DEMO-001").contains("pass") && row("CONF-DEMO-003").contains("pass"), "{out}");
}

#[test]
fn configurations_that_give_the_same_value_share_one_finding() {
    let m = Model::new("share");
    m.write(
        "Configurations/CONF-DEMO-004.md",
        "---\ntype: Configuration\nid: CONF-DEMO-004\nname: \"Demo 004\"\nstatus: draft\nfeatureModel: Features\nfeatures:\n  Features::Radio: true\nparameterBindings:\n  Features::Radio.channel: 150\n---\n\nAnother product.\n",
    );
    let (out, _) = m.run(&[]);
    let e682 = rows(&out, "E682");
    assert_eq!(e682.len(), 1, "{out}");
    assert!(e682[0].contains("which is 150 in CONF-DEMO-002, CONF-DEMO-004, outside"), "{out}");
}

#[test]
fn a_value_still_open_at_a_staged_configuration_is_not_checked() {
    let m = Model::new("staged");
    // The channel is decided between compile and load; its default, 150, is outside Types::Channel.
    m.write(
        "Features/Radio.md",
        "---\ntype: FeatureDef\nid: FEAT-RADIO-001\nname: Radio\ngroupKind: optional\nparameters:\n  - { name: channel, type: ScalarValues::Integer, range: \"1..200\", default: 150, bindingTime: compile, latestBindingTime: load }\n---\n\nAn optional radio.\n",
    );
    // staged at compile, the channel still open there: nothing to check
    m.write(
        "Configurations/CONF-DEMO-004.md",
        "---\ntype: Configuration\nid: CONF-DEMO-004\nname: \"Demo 004\"\nstatus: draft\nfeatureModel: Features\nbindingStage: compile\nfeatures:\n  Features::Radio: true\n---\n\nBuilt with the radio; its channel is chosen at deployment.\n",
    );
    // unstaged, no binding: the default is its value, and is checked
    m.write(
        "Configurations/CONF-DEMO-005.md",
        "---\ntype: Configuration\nid: CONF-DEMO-005\nname: \"Demo 005\"\nstatus: draft\nfeatureModel: Features\nfeatures:\n  Features::Radio: true\n---\n\nThe radio at its default channel.\n",
    );
    let (out, _) = m.run(&[]);
    let e682 = rows(&out, "E682");
    assert_eq!(e682.len(), 1, "{out}");
    assert!(e682[0].contains("which is 150 in CONF-DEMO-002, CONF-DEMO-005, outside"), "{out}");
    assert!(!out.lines().filter(|l| l.contains("| E68")).any(|l| l.contains("CONF-DEMO-004")), "{out}");
    let (out, _) = m.run(&["--config", "CONF-DEMO-004"]);
    assert!(rows(&out, "E682").is_empty(), "{out}");
}

#[test]
fn a_configuration_that_does_not_select_the_feature_is_not_checked() {
    let m = Model::new("deselect");
    // CONF-DEMO-003 binds a channel out of range, but does not select the radio
    m.write(
        "Configurations/CONF-DEMO-003.md",
        "---\ntype: Configuration\nid: CONF-DEMO-003\nname: \"Demo 003\"\nstatus: draft\nfeatureModel: Features\nfeatures:\n  Features::Radio: false\n---\n\nA product without the radio.\n",
    );
    // an entry gated off in CONF-DEMO-002 is not checked there either
    m.write(
        "Parts/MainRadio.md",
        "---\ntype: Part\nname: MainRadio\ntypedBy: Parts::RadioDef\nappliesWhen: Features::Radio\nfeatures:\n  - name: channel\n    redefines: RadioDef::channel\n    typedBy: Types::Channel\n    value: \"{{Features::Radio.channel}}\"\n    appliesWhen: not Features::Radio\n---\n\nThe main radio.\n",
    );
    let (out, _) = m.run(&[]);
    assert!(rows(&out, "E682").is_empty(), "{out}");
}

#[test]
fn pattern_and_enumeration_types_are_checked_per_configuration() {
    let m = Model::new("pattern");
    m.write(
        "Features/Radio.md",
        "---\ntype: FeatureDef\nid: FEAT-RADIO-001\nname: Radio\ngroupKind: optional\nparameters:\n  - { name: channel, type: ScalarValues::Integer, range: \"1..200\", isRequired: true }\n  - { name: callsign, type: ScalarValues::String, isRequired: true }\n  - { name: band, type: ScalarValues::String, isRequired: true }\n---\n\nAn optional radio.\n",
    );
    m.write("Types/Callsign.md", "---\ntype: AttributeDef\nname: Callsign\nsupertype: ScalarValues::String\npattern: \"[A-Z]{3}\"\n---\n\nThree capitals.\n");
    m.write("Types/Band.md", "---\ntype: EnumerationDef\nname: Band\nvalues: [low, high]\n---\n\nA band.\n");
    m.write(
        "Parts/RadioDef.md",
        "---\ntype: PartDef\nname: RadioDef\nfeatures:\n  - { name: channel, typedBy: ScalarValues::Integer }\n  - { name: callsign, typedBy: Types::Callsign }\n  - { name: band, typedBy: Types::Band }\ntestExempt: \"a test fixture\"\n---\n\nA radio.\n",
    );
    m.write(
        "Parts/MainRadio.md",
        "---\ntype: Part\nname: MainRadio\ntypedBy: Parts::RadioDef\nappliesWhen: Features::Radio\nfeatures:\n  - { name: callsign, redefines: RadioDef::callsign, value: \"{{Features::Radio.callsign}}\" }\n  - { name: band, redefines: RadioDef::band, value: \"{{Features::Radio.band}}\" }\n---\n\nThe main radio.\n",
    );
    for (id, call, band) in [("001", "ABC", "low"), ("002", "abcd", "mid")] {
        m.write(
            &format!("Configurations/CONF-DEMO-{id}.md"),
            &format!("---\ntype: Configuration\nid: CONF-DEMO-{id}\nname: \"Demo {id}\"\nstatus: draft\nfeatureModel: Features\nfeatures:\n  Features::Radio: true\nparameterBindings:\n  Features::Radio.channel: 11\n  Features::Radio.callsign: {call}\n  Features::Radio.band: {band}\n---\n\nA product.\n"),
        );
    }
    for args in [&[][..], &["--config", "CONF-DEMO-002"][..]] {
        let (out, code) = m.run(args);
        assert_eq!(code, 1, "{args:?}: {out}");
        let e682 = rows(&out, "E682");
        assert_eq!(e682.len(), 1, "{args:?}: {out}");
        assert!(
            e682[0].contains("feature 'callsign' of 'Parts::MainRadio' is bound to {{Features::Radio.callsign}}, which is abcd in CONF-DEMO-002, and does not match the pattern '[A-Z]{3}' of Types::Callsign"),
            "{args:?}: {out}"
        );
        let e684 = rows(&out, "E684");
        assert_eq!(e684.len(), 1, "{args:?}: {out}");
        assert!(
            e684[0].contains("feature 'band' of 'Parts::MainRadio' is bound to {{Features::Radio.band}}, which is 'mid' in CONF-DEMO-002, not a literal of its enumeration 'Types::Band'"),
            "{args:?}: {out}"
        );
    }
    let (out, code) = m.run(&["--config", "CONF-DEMO-001"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn an_attribute_value_and_an_attribute_def_default_are_checked_per_configuration() {
    let m = Model::new("attr");
    m.write("Parts/MainRadio/power.md", "---\ntype: Attribute\nname: power\ntypedBy: Types::Channel\nvalue: \"{{Features::Radio.channel}}\"\nappliesWhen: Features::Radio\n---\n\nThe power step.\n");
    m.write("Types/Preset.md", "---\ntype: AttributeDef\nname: Preset\nsupertype: ScalarValues::Integer\nrange: \"[1, 100]\"\ndefault: \"{{Features::Radio.channel}}\"\nappliesWhen: Features::Radio\n---\n\nThe preset channel.\n");
    let (out, _) = m.run(&[]);
    assert!(rows(&out, "E682").iter().any(|l| l.contains("power.md") && l.contains("which is 150 in CONF-DEMO-002, outside")), "{out}");
    let e681 = rows(&out, "E681");
    assert_eq!(e681.len(), 1, "{out}");
    assert!(e681[0].contains("Types::Preset: default is bound to {{Features::Radio.channel}}, which is 150 in CONF-DEMO-002, outside the range [1, 100] of Types::Preset"), "{out}");
    let (out, _) = m.run(&["--config", "CONF-DEMO-002"]);
    assert_eq!(rows(&out, "E681").len(), 1, "{out}");
    assert_eq!(rows(&out, "E682").iter().filter(|l| l.contains("power.md")).count(), 1, "{out}");
}
