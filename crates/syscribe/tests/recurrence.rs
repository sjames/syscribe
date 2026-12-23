//! TC-TRS-RECUR-001..008 (GH #638, `ADR-SYS-RECUR-001`): recurring checks and expiry dates — the `recurs:`
//! grammar and `E780`, the floating and fixed schedules, the done date of each recurring type (TestCase
//! results with `lastPass`, PlanningItem `completions:`, the ReviewRecord `repeats:` chain, a user type's
//! `doneField`), expiry dates, `syscribe due`, `validate --as-of`, the interactions (`next`, `done`,
//! `baseline show --due`) and discoverability.
//!
//! Every agenda assertion passes an explicit `--as-of`: no test depends on the day it runs.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

const TOML: &str = r#"
[types.Possession]
idPrefix = "POS"
statuses = ["owned", "sold"]
recurs = true
[types.Possession.fields.warrantyUntil]
type = "date"
expires = true

[types.Paperwork]
idPrefix = "DOC"
statuses = ["valid", "expired", "archived"]
[types.Paperwork.fields.expiresOn]
type = "date"
expires = true
lead = "P6M"

[types.Habit]
idPrefix = "HAB"
statuses = ["active", "paused"]
recurs = true
doneField = "lastReviewed"
[types.Habit.fields.lastReviewed]
type = "date"

[types.Note]
idPrefix = "NOTE"
statuses = []
"#;

const REQ: &str = "---\ntype: Requirement\nid: REQ-HOME-001\nname: \"The household shall keep its checks current\"\nstatus: draft\nreqDomain: system\n---\n\nThe household shall keep its checks current.\n";

struct Model {
    root: PathBuf,
}

impl Model {
    fn new() -> Model {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-recur-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let m = Model { root };
        m.write(".syscribe.toml", TOML);
        m.write("_index.md", "---\ntype: Package\nname: Home\n---\n\nRoot.\n");
        m.write("Goals/REQ-HOME-001.md", REQ);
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

    /// A recurring PlanningItem `PI-HOME-<n>` with the given extra frontmatter lines.
    fn pi(&self, n: &str, extra: &str) {
        self.write(
            &format!("Goals/PI-HOME-{n}.md"),
            &format!("---\ntype: PlanningItem\nid: PI-HOME-{n}\nname: \"Chore {n}\"\nstatus: todo\nachieves: [REQ-HOME-001]\n{extra}---\n\nA chore.\n"),
        );
    }

    fn run(&self, args: &[&str]) -> (String, String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).args(args).stdin(Stdio::null()).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
    }

    fn validate(&self, extra: &[&str]) -> (String, i32) {
        let mut a = vec!["validate"];
        a.extend_from_slice(extra);
        let (o, _e, c) = self.run(&a);
        (o, c)
    }

    /// `due --json --as-of <d>` parsed.
    fn due(&self, as_of: &str, extra: &[&str]) -> Value {
        let mut a = vec!["due", "--json", "--as-of", as_of];
        a.extend_from_slice(extra);
        let (o, e, c) = self.run(&a);
        assert!(c == 0 || c == 2, "due exited {c}: {o}{e}");
        serde_json::from_str(&o).unwrap_or_else(|err| panic!("due --json is not JSON ({err}): {o}{e}"))
    }

    /// The agenda item of element `id` (the first, when an element has several entries).
    fn item(&self, as_of: &str, id: &str) -> Value {
        let d = self.due(as_of, &[]);
        d["items"].as_array().unwrap_or_else(|| panic!("{d}")).iter().find(|i| i["id"] == id).cloned().unwrap_or_else(|| panic!("{id} not on the agenda: {d}"))
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn rows<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    let needle = format!("| {code} |");
    out.lines().filter(|l| l.contains(&needle)).collect()
}

fn count(out: &str, code: &str) -> usize {
    rows(out, code).len()
}

fn run_bare(args: &[&str]) -> (String, String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(args).stdin(Stdio::null()).output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
}

fn life() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/life/model")
}

// ── TC-TRS-RECUR-001: the recurs: grammar and E780 ──────────────────────────

#[test]
fn period_forms_validate_cleanly() {
    let m = Model::new();
    m.pi("001", "recurs: P6M\n");
    m.pi("002", "recurs: every 6 months\n");
    m.pi("003", "recurs:\n  every: P1Y\n  on: \"03-01\"\n");
    m.pi("004", "recurs: yearly\n");
    m.pi("005", "recurs:\n  every: P2W\n  on: friday\n  since: 2026-01-02\n  grace: P1D\n  lead: P3D\n  until: 2030-12-31\n");
    let (out, c) = m.validate(&[]);
    assert_eq!(c, 0, "{out}");
    for code in ["E780", "W047", "W771"] {
        assert_eq!(count(&out, code), 0, "{code}: {out}");
    }
}

#[test]
fn malformed_periods_are_e780() {
    let m = Model::new();
    m.pi("001", "recurs: P1Y6M\n");
    m.pi("002", "recurs: P0D\n");
    m.pi("003", "recurs: fortnightly\n");
    m.pi("004", "recurs:\n  every: P1W\n  on: \"03-01\"\n");
    m.pi("005", "recurs:\n  every: P1M\n  since: 2026-13-01\n");
    m.pi("006", "recurs:\n  every: P1M\n  since: 2026-05-01\n  until: 2026-01-01\n");
    m.pi("007", "recurs:\n  every: P1M\n  often: yes\n");
    m.pi("008", "recurs: PT8H\n");
    let (out, c) = m.validate(&[]);
    assert_eq!(c, 1, "{out}");
    let e = rows(&out, "E780");
    assert_eq!(e.len(), 8, "{out}");
    for n in ["001", "002", "003", "004", "005", "006", "007", "008"] {
        assert!(e.iter().any(|l| l.contains(&format!("PI-HOME-{n}"))), "PI-HOME-{n}: {e:?}");
    }
}

#[test]
fn recurs_where_it_is_not_admitted_is_w047_or_w771() {
    let m = Model::new();
    m.write("Goals/REQ-HOME-002.md", &REQ.replace("REQ-HOME-001", "REQ-HOME-002").replace("status: draft\n", "status: draft\nrecurs: P1Y\n"));
    m.write("Notes/NOTE-001.md", "---\ntype: Note\nid: NOTE-001\nname: A note\nrecurs: P1M\n---\n\nText.\n");
    // completions: on a TestCase and repeats: on a Requirement are not admitted either
    m.write("Goals/REQ-HOME-003.md", &REQ.replace("REQ-HOME-001", "REQ-HOME-003").replace("status: draft\n", "status: draft\nrepeats: RR-HOME-001\n"));
    let (out, _) = m.validate(&[]);
    let w047 = rows(&out, "W047");
    assert!(w047.iter().any(|l| l.contains("recurs")), "{out}");
    assert!(w047.iter().any(|l| l.contains("repeats")), "{out}");
    assert!(rows(&out, "W771").iter().any(|l| l.contains("recurs")), "{out}");
}

#[test]
fn month_arithmetic_clamps_from_the_anchor() {
    let m = Model::new();
    m.pi("001", "recurs: P1M\ncompletions:\n  - date: 2026-01-31\n");
    m.pi("002", "recurs: P2M\ncompletions:\n  - date: 2026-01-31\n");
    m.pi("003", "recurs: P1Y\ncompletions:\n  - date: 2028-02-29\n");
    assert_eq!(m.item("2026-01-31", "PI-HOME-001")["nextDue"], "2026-02-28");
    assert_eq!(m.item("2026-01-31", "PI-HOME-002")["nextDue"], "2026-03-31");
    assert_eq!(m.item("2028-03-01", "PI-HOME-003")["nextDue"], "2029-02-28");
}

// ── TC-TRS-RECUR-002: floating and fixed schedules, grace, lead, until ──────

#[test]
fn a_floating_schedule_counts_from_the_last_completion() {
    let m = Model::new();
    m.pi("001", "recurs:\n  every: P1Y\n  grace: P30D\ncompletions:\n  - date: 2025-04-20\n  - date: 2026-04-11\n");
    let i = m.item("2026-12-23", "PI-HOME-001");
    assert_eq!(i["nextDue"], "2027-04-11", "{i}");
    assert_eq!(i["lastDone"], "2026-04-11", "{i}");
    assert_eq!(i["state"], "ok", "{i}");
    assert_eq!(i["every"], "P1Y", "{i}");
    assert_eq!(m.item("2027-03-15", "PI-HOME-001")["state"], "soon");
    assert_eq!(m.item("2027-04-20", "PI-HOME-001")["state"], "due");
    assert_eq!(m.item("2027-05-12", "PI-HOME-001")["state"], "overdue");
    assert_eq!(m.item("2027-03-15", "PI-HOME-001")["daysLeft"], 27);
}

#[test]
fn a_fixed_schedule_follows_the_calendar_and_early_completion_counts() {
    let m = Model::new();
    m.pi("001", "recurs:\n  every: P1M\n  on: \"01\"\n  lead: P3D\ncompletions:\n  - date: 2026-11-29\n");
    let i = m.item("2026-12-05", "PI-HOME-001");
    assert_eq!(i["nextDue"], "2027-01-01", "{i}");
    assert_eq!(i["anchor"], "fixed", "{i}");
    // a late completion of the 1 December occurrence does not skip January
    m.pi("002", "recurs:\n  every: P1M\n  on: \"01\"\n  lead: P3D\ncompletions:\n  - date: 2026-12-15\n");
    assert_eq!(m.item("2026-12-20", "PI-HOME-002")["nextDue"], "2027-01-01");
    // a yearly fixed date
    m.pi("003", "recurs:\n  every: P1Y\n  on: \"07-31\"\ncompletions:\n  - date: 2026-07-20\n");
    assert_eq!(m.item("2026-12-20", "PI-HOME-003")["nextDue"], "2027-07-31");
}

#[test]
fn never_done_since_and_until() {
    let m = Model::new();
    m.pi("001", "recurs: P1M\n");
    let i = m.item("2026-12-23", "PI-HOME-001");
    assert_eq!(i["state"], "never", "{i}");
    m.pi("002", "recurs:\n  every: P1M\n  since: 2027-02-01\n");
    let i = m.item("2026-12-23", "PI-HOME-002");
    assert_eq!(i["nextDue"], "2027-02-01", "{i}");
    assert_eq!(i["state"], "ok", "{i}");
    m.pi("003", "recurs:\n  every: P1M\n  until: 2026-06-30\ncompletions:\n  - date: 2026-06-15\n");
    assert_eq!(m.item("2026-12-23", "PI-HOME-003")["state"], "ended");
    // a recurring item set done has ended
    m.write("Goals/PI-HOME-004.md", "---\ntype: PlanningItem\nid: PI-HOME-004\nname: Ended chore\nstatus: done\nachieves: [REQ-HOME-001]\nrecurs: P1M\ncompletions:\n  - date: 2026-06-15\nevidence:\n  - path: _index.md\n---\n\nDone.\n");
    assert_eq!(m.item("2026-12-23", "PI-HOME-004")["state"], "ended");
}

// ── TC-TRS-RECUR-003: the done date of each type ─────────────────────────────

const TC: &str = "---\ntype: TestCase\nid: TC-HOME-001\nname: \"Proof test of the alarm\"\nstatus: active\ntestLevel: L4\nverifies: [REQ-HOME-001]\nrecurs:\n  every: P1Y\n  grace: P1M\n---\n\nPress the button.\n\n```gherkin\nFeature: Alarm proof test\n\nScenario: The alarm sounds\n  Given the alarm is armed\n  When the test button is pressed\n  Then the alarm sounds\n```\n";

#[test]
fn a_testcase_counts_from_its_last_pass_and_a_later_failure_is_failing() {
    let m = Model::new();
    m.write("Tests/TC-HOME-001.md", TC);
    m.write("pass.json", r#"[{"testCase": "TC-HOME-001", "verdict": "pass", "provenance": {"finishedAt": "2026-03-01T23:30:00-05:00"}}]"#);
    m.write("fail.json", r#"[{"testCase": "TC-HOME-001", "verdict": "fail", "provenance": {"startedAt": "2026-06-01T10:00:00Z"}}]"#);
    let (o, e, c) = m.run(&["ingest-results", "--format", "records", m.root.join("pass.json").to_str().unwrap()]);
    assert_eq!(c, 0, "{o}{e}");
    let i = m.item("2026-04-01", "TC-HOME-001");
    assert_eq!(i["lastDone"], "2026-03-01", "the date in the timestamp's own offset: {i}");
    assert_eq!(i["doneSource"], "finishedAt", "{i}");
    assert_eq!(i["nextDue"], "2027-03-01", "{i}");
    let (o, e, c) = m.run(&["ingest-results", "--format", "records", m.root.join("fail.json").to_str().unwrap()]);
    assert_eq!(c, 0, "{o}{e}");
    let side = m.read(".syscribe/results.json");
    assert!(side.contains("lastPass") && side.contains("ingestedOn"), "{side}");
    let i = m.item("2026-07-01", "TC-HOME-001");
    assert_eq!(i["lastDone"], "2026-03-01", "the pass survives the later failure: {i}");
    assert_eq!(i["state"], "failing", "{i}");
}

#[test]
fn an_undated_pass_counts_from_the_ingest_date() {
    let m = Model::new();
    m.write("Tests/TC-HOME-001.md", TC);
    m.write("pass.json", r#"[{"testCase": "TC-HOME-001", "verdict": "pass"}]"#);
    let (o, e, c) = m.run(&["ingest-results", "--format", "records", m.root.join("pass.json").to_str().unwrap()]);
    assert_eq!(c, 0, "{o}{e}");
    let i = m.item("2030-01-01", "TC-HOME-001");
    assert_eq!(i["doneSource"], "ingested", "{i}");
    assert!(i["lastDone"].as_str().is_some_and(|d| d.len() == 10), "{i}");
}

#[test]
fn completions_count_only_when_done_and_a_malformed_entry_is_e781() {
    let m = Model::new();
    m.pi("001", "recurs: P1M\ncompletions:\n  - date: 2026-10-01\n  - date: 2026-11-01\n    outcome: skipped\n  - date: 2026-11-05\n    outcome: failed\n");
    let i = m.item("2026-11-10", "PI-HOME-001");
    assert_eq!(i["lastDone"], "2026-10-01", "{i}");
    assert_eq!(i["nextDue"], "2026-11-01", "{i}");
    m.pi("002", "recurs: P1M\ncompletions:\n  - date: 2026-10-01\n    outcome: maybe\n");
    m.pi("003", "recurs: P1M\ncompletions:\n  - date: yesterday\n");
    m.pi("004", "recurs: P1M\ncompletions:\n  - date: 2026-10-01\n    by: Not A User\n");
    let (out, _) = m.validate(&[]);
    let e = rows(&out, "E781");
    assert_eq!(e.len(), 3, "{out}");
    for n in ["002", "003", "004"] {
        assert!(e.iter().any(|l| l.contains(&format!("PI-HOME-{n}"))), "{n}: {e:?}");
    }
}

#[test]
fn set_completion_add_appends_an_entry() {
    let m = Model::new();
    m.pi("001", "recurs: P1M\n");
    let (o, e, c) = m.run(&["set", "PI-HOME-001", "completion.add", "date=2026-12-01", "note=Batteries fine", "evidence.path=_index.md", "--by", "ana"]);
    assert_eq!(c, 0, "{o}{e}");
    let text = m.read("Goals/PI-HOME-001.md");
    assert!(text.contains("completions:") && text.contains("2026-12-01") && text.contains("by: ana") && text.contains("Batteries fine"), "{text}");
    assert_eq!(m.item("2026-12-05", "PI-HOME-001")["lastDone"], "2026-12-01");
    // a malformed entry is refused, nothing is written
    let (_, e, c) = m.run(&["set", "PI-HOME-001", "completion.add", "date=2026-12-41"]);
    assert_eq!(c, 1, "{e}");
    let (_, e, c) = m.run(&["set", "PI-HOME-001", "completion.add", "outcome=maybe"]);
    assert_eq!(c, 1, "{e}");
    // an item that does not recur takes no completion
    m.write("Goals/PI-HOME-009.md", "---\ntype: PlanningItem\nid: PI-HOME-009\nname: Once\nstatus: todo\nachieves: [REQ-HOME-001]\n---\n\nOnce.\n");
    let (_, e, c) = m.run(&["set", "PI-HOME-009", "completion.add", "date=2026-12-01"]);
    assert_eq!(c, 1, "{e}");
    assert!(e.contains("recurs"), "{e}");
    // set recurs= stores what was typed and refuses a malformed period
    let (o, e, c) = m.run(&["set", "PI-HOME-009", "recurs=every 3 months"]);
    assert_eq!(c, 0, "{o}{e}");
    assert!(m.read("Goals/PI-HOME-009.md").contains("recurs: every 3 months"));
    let (_, e, c) = m.run(&["set", "PI-HOME-009", "recurs=fortnightly"]);
    assert_eq!(c, 1, "{e}");
}

const RR: &str = "---\ntype: ReviewRecord\nid: RR-HOME-00N\nname: \"Annual review N\"\nstatus: closed\nreviewType: design_review\nreviewDate: \"DATE\"\nreviews:\n  - REQ-HOME-001\nEXTRA---\n\nReview.\n";

fn rr(n: &str, date: &str, status: &str, extra: &str) -> String {
    RR.replace("00N", &format!("00{n}")).replace("review N", &format!("review {n}")).replace("DATE", date).replace("status: closed", &format!("status: {status}")).replace("EXTRA", extra)
}

#[test]
fn a_review_recurs_through_its_repeats_chain() {
    let m = Model::new();
    m.write("Reviews/RR-HOME-001.md", &rr("1", "2025-06-01", "closed", "recurs: P1Y\n"));
    m.write("Reviews/RR-HOME-002.md", &rr("2", "2026-06-01", "closed", "repeats: RR-HOME-001\n"));
    m.write("Reviews/RR-HOME-003.md", &rr("3", "2026-09-01", "waived", "repeats: RR-HOME-001\n"));
    let i = m.item("2026-12-23", "RR-HOME-001");
    assert_eq!(i["lastDone"], "2026-06-01", "the waived record does not count: {i}");
    assert_eq!(i["nextDue"], "2027-06-01", "{i}");
    // only the head is on the agenda
    let d = m.due("2026-12-23", &[]);
    assert!(!d["items"].as_array().unwrap().iter().any(|i| i["id"] == "RR-HOME-002"), "{d}");
    // repeats: of a record that does not recur, or of nothing, is E782
    m.write("Reviews/RR-HOME-004.md", &rr("4", "2026-06-01", "closed", "repeats: RR-HOME-002\n"));
    m.write("Reviews/RR-HOME-005.md", &rr("5", "2026-06-01", "closed", "repeats: RR-HOME-099\n"));
    let (out, _) = m.validate(&[]);
    let e = rows(&out, "E782");
    assert_eq!(e.len(), 2, "{out}");
}

#[test]
fn a_user_type_counts_from_completions_or_its_done_field() {
    let m = Model::new();
    m.write("Possessions/POS-001.md", "---\ntype: Possession\nid: POS-001\nname: Cargo bike\nstatus: owned\nrecurs:\n  every: P1Y\n  grace: P30D\ncompletions:\n  - date: 2025-04-20\n  - date: 2026-04-11\n    by: ana\ncustom_fields:\n  warrantyUntil: 2027-04-12\n---\n\nBike.\n");
    m.write("Habits/HAB-001.md", "---\ntype: Habit\nid: HAB-001\nname: Weekly review\nstatus: active\nrecurs: weekly\ncustom_fields:\n  lastReviewed: 2026-12-20\n---\n\nReview.\n");
    m.write("Habits/HAB-002.md", "---\ntype: Habit\nid: HAB-002\nname: Weekly tidy\nstatus: active\nrecurs: weekly\n---\n\nTidy.\n");
    let (out, c) = m.validate(&[]);
    assert_eq!(c, 0, "{out}");
    let i = m.item("2026-12-23", "POS-001");
    assert_eq!(i["nextDue"], "2027-04-11", "{i}");
    let i = m.item("2026-12-23", "HAB-001");
    assert_eq!(i["lastDone"], "2026-12-20", "{i}");
    assert_eq!(i["doneSource"], "lastReviewed", "{i}");
    assert_eq!(i["nextDue"], "2026-12-27", "{i}");
    // the done field is unset: W782 under --as-of
    let (out, _) = m.validate(&["--as-of", "2026-12-23"]);
    assert!(rows(&out, "W782").iter().any(|l| l.contains("HAB-002")), "{out}");
    // a Habit (doneField) takes no completions: log
    m.write("Habits/HAB-003.md", "---\ntype: Habit\nid: HAB-003\nname: Weekly plan\nstatus: active\nrecurs: weekly\ncompletions:\n  - date: 2026-12-20\n---\n\nPlan.\n");
    let (out, _) = m.validate(&[]);
    assert!(rows(&out, "W771").iter().any(|l| l.contains("completions")), "{out}");
}

// ── TC-TRS-RECUR-004: expiry dates ───────────────────────────────────────────

#[test]
fn expiry_dates_feed_the_agenda() {
    let m = Model::new();
    m.write("Paperwork/DOC-001.md", "---\ntype: Paperwork\nid: DOC-001\nname: Passport\nstatus: valid\ncustom_fields:\n  expiresOn: 2027-03-14\n---\n\nPassport.\n");
    m.write("Paperwork/DOC-002.md", "---\ntype: Paperwork\nid: DOC-002\nname: Old passport\nstatus: archived\ncustom_fields:\n  expiresOn: 2020-03-14\n---\n\nOld.\n");
    let i = m.item("2026-12-23", "DOC-001");
    assert_eq!(i["kind"], "expiry", "{i}");
    assert_eq!(i["field"], "expiresOn", "{i}");
    assert_eq!(i["nextDue"], "2027-03-14", "{i}");
    assert_eq!(i["state"], "expiring", "{i}");
    assert_eq!(m.item("2026-09-01", "DOC-001")["state"], "ok");
    assert_eq!(m.item("2027-03-15", "DOC-001")["state"], "expired");
    let d = m.due("2026-12-23", &[]);
    assert!(!d["items"].as_array().unwrap().iter().any(|i| i["id"] == "DOC-002"), "an archived document is off the agenda: {d}");
    let (out, _) = m.validate(&["--as-of", "2026-12-23"]);
    assert_eq!(count(&out, "I781"), 1, "{out}");
    let (out, _) = m.validate(&["--as-of", "2027-03-15"]);
    assert_eq!(count(&out, "W781"), 1, "{out}");
}

#[test]
fn expires_on_a_field_that_is_not_a_date_is_w770() {
    let m = Model::new();
    m.write(".syscribe.toml", &format!("{TOML}\n[types.Thing]\nidPrefix = \"THG\"\n[types.Thing.fields.label]\ntype = \"string\"\nexpires = true\n[types.Gadget]\nidPrefix = \"GAD\"\ndoneField = \"nope\"\nrecurs = true\n"));
    let (out, _) = m.validate(&[]);
    let w = rows(&out, "W770");
    assert!(w.iter().any(|l| l.contains("expires")), "{out}");
    assert!(w.iter().any(|l| l.contains("doneField")), "{out}");
}

const TE: &str = "---\ntype: TestEnvironment\nid: TE-HOME-001\nname: \"Bench\"\nstatus: available\nenvironmentKind: bench\ncalibrationStatus: valid\ncalibrationDue: 2026-01-01\n---\n\nBench.\n";

#[test]
fn a_calibration_due_date_is_an_expiry_and_a_stale_valid_status_is_w783() {
    let m = Model::new();
    m.write("Rigs/TE-HOME-001.md", TE);
    m.write("Tests/TC-HOME-001.md", &TC.replace("verifies: [REQ-HOME-001]\n", "verifies: [REQ-HOME-001]\nrunsOn: [TE-HOME-001]\n"));
    m.write("pass.json", r#"[{"testCase": "TC-HOME-001", "verdict": "pass", "provenance": {"environment": "TE-HOME-001", "finishedAt": "2026-05-01T09:00:00Z"}}]"#);
    let (o, e, c) = m.run(&["ingest-results", "--format", "records", m.root.join("pass.json").to_str().unwrap()]);
    assert_eq!(c, 0, "{o}{e}");
    let i = m.item("2026-06-01", "TE-HOME-001");
    assert_eq!(i["state"], "expired", "{i}");
    assert_eq!(i["field"], "calibrationDue", "{i}");
    let (out, _) = m.validate(&["--as-of", "2026-06-01"]);
    assert_eq!(count(&out, "W783"), 1, "{out}");
    // the authored status still drives the result view: the rig's pass counts
    let i = m.item("2026-06-01", "TC-HOME-001");
    assert_eq!(i["lastDone"], "2026-05-01", "{i}");
    let (out, _) = m.validate(&[]);
    assert_eq!(count(&out, "W783"), 0, "{out}");
}

// ── TC-TRS-RECUR-005: syscribe due ──────────────────────────────────────────

fn chores() -> Model {
    let m = Model::new();
    m.pi("001", "priority: high\nrecurs:\n  every: P1M\n  on: \"01\"\n  lead: P3D\ncompletions:\n  - date: 2026-12-01\n");
    m.pi("002", "recurs:\n  every: P1Y\n  grace: P30D\ncompletions:\n  - date: 2026-04-11\n");
    m.write("Paperwork/DOC-001.md", "---\ntype: Paperwork\nid: DOC-001\nname: Passport\nstatus: valid\ncustom_fields:\n  expiresOn: 2027-03-14\n---\n\nPassport.\n");
    m
}

#[test]
fn due_lists_the_agenda_sorted_by_date() {
    let m = chores();
    let d = m.due("2026-12-23", &[]);
    assert_eq!(d["asOf"], "2026-12-23", "{d}");
    let ids: Vec<&str> = d["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["PI-HOME-001", "DOC-001", "PI-HOME-002"], "{d}");
    let (o, _e, c) = m.run(&["due", "--as-of", "2026-12-23"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("PI-HOME-001") && o.contains("soon") && o.contains("2027-01-01"), "{o}");
    assert!(o.contains("expiring") && o.contains("2027-03-14"), "{o}");
    // --type
    let d = m.due("2026-12-23", &["--type", "Paperwork"]);
    assert_eq!(d["items"].as_array().unwrap().len(), 1, "{d}");
    // --within widens the soon window
    let d = m.due("2026-12-23", &["--within", "P180D"]);
    let i = d["items"].as_array().unwrap().iter().find(|i| i["id"] == "PI-HOME-002").cloned().unwrap();
    assert_eq!(i["state"], "soon", "{d}");
    // today is accepted
    let (_, e, c) = m.run(&["due", "--as-of", "today", "--json"]);
    assert_eq!(c, 0, "{e}");
    let (_, e, c) = m.run(&["due", "--as-of", "2026-02-30"]);
    assert_eq!(c, 1, "{e}");
}

#[test]
fn due_overdue_is_a_gate() {
    let m = chores();
    let (o, _e, c) = m.run(&["due", "--as-of", "2026-12-23", "--overdue"]);
    assert_eq!(c, 0, "{o}");
    let (o, _e, c) = m.run(&["due", "--as-of", "2027-06-01", "--overdue"]);
    assert_eq!(c, 2, "{o}");
    assert!(o.contains("PI-HOME-002") && o.contains("overdue"), "{o}");
}

#[test]
fn due_writes_an_icalendar_todo_list() {
    let m = chores();
    let (o, e, c) = m.run(&["due", "--as-of", "2026-12-23", "--format", "ics"]);
    assert_eq!(c, 0, "{o}{e}");
    assert!(o.starts_with("BEGIN:VCALENDAR\r\n"), "{o}");
    assert_eq!(o.matches("BEGIN:VTODO").count(), 3, "{o}");
    assert!(o.contains("DUE;VALUE=DATE:20270101"), "{o}");
    assert!(o.contains("RRULE:FREQ=MONTHLY;INTERVAL=1;BYMONTHDAY=1"), "{o}");
    assert!(o.contains("RRULE:FREQ=YEARLY;INTERVAL=1"), "{o}");
    assert!(o.trim_end().ends_with("END:VCALENDAR"), "{o}");
}

#[test]
fn due_with_a_configuration_leaves_out_what_it_deselects() {
    let m = chores();
    m.write("Features/_index.md", "---\ntype: FeatureModel\nname: Features\nfeatureTree:\n  - name: Alarm\n---\n\nFeatures.\n");
    m.write("Configurations/CONF-HOME-001.md", "---\ntype: Configuration\nid: CONF-HOME-001\nname: No alarm\nstatus: draft\nfeatureModel: Features\nfeatures:\n  Features::Alarm: false\n---\n\nNo alarm.\n");
    m.pi("001", "appliesWhen: Features::Alarm\nrecurs:\n  every: P1M\n  on: \"01\"\ncompletions:\n  - date: 2026-12-01\n");
    let d = m.due("2026-12-23", &[]);
    assert!(d["items"].as_array().unwrap().iter().any(|i| i["id"] == "PI-HOME-001"), "{d}");
    let d = m.due("2026-12-23", &["--config", "CONF-HOME-001"]);
    assert!(!d["items"].as_array().unwrap().iter().any(|i| i["id"] == "PI-HOME-001"), "{d}");
}

// ── TC-TRS-RECUR-006: validate --as-of ───────────────────────────────────────

#[test]
fn plain_validate_reads_no_clock_and_as_of_adds_the_agenda_codes() {
    let m = chores();
    m.write("Tests/TC-HOME-001.md", TC);
    let (out, c) = m.validate(&[]);
    assert_eq!(c, 0, "{out}");
    for code in ["W780", "W781", "W782", "W783", "I780", "I781"] {
        assert_eq!(count(&out, code), 0, "{code}: {out}");
    }
    // the TestCase was never run: W780 (never done), the passport is expiring, the alarm test is soon
    let (out, c) = m.validate(&["--as-of", "2026-12-23"]);
    assert_eq!(c, 0, "{out}");
    assert!(rows(&out, "W780").iter().any(|l| l.contains("TC-HOME-001")), "{out}");
    assert!(rows(&out, "I780").iter().any(|l| l.contains("PI-HOME-001")), "{out}");
    assert_eq!(count(&out, "I781"), 1, "{out}");
    let (out, c) = m.validate(&["--as-of", "2027-06-01", "--deny", "W780"]);
    assert_eq!(c, 2, "{out}");
    assert!(rows(&out, "W780").iter().any(|l| l.contains("PI-HOME-002")), "{out}");
    let (_, c) = m.validate(&["--as-of", "June"]);
    assert_eq!(c, 1);
}

#[test]
fn a_draft_element_raises_no_agenda_finding() {
    let m = Model::new();
    m.write("Tests/TC-HOME-001.md", &TC.replace("status: active", "status: draft"));
    let (out, _) = m.validate(&["--as-of", "2027-06-01"]);
    assert_eq!(count(&out, "W780"), 0, "{out}");
    // it is still on the agenda
    assert_eq!(m.item("2027-06-01", "TC-HOME-001")["state"], "never");
}

#[test]
fn w943_is_reported_only_under_as_of() {
    let m = Model::new();
    m.write(
        "Risks/RISK-HOME-001.md",
        "---\ntype: ResidualRisk\nid: RISK-HOME-001\nname: \"Accepted\"\nstatus: proposed\nfaultSet: [REQ-HOME-001]\nexpires: 2020-01-01\n---\n\nRisk.\n",
    );
    let (out, _) = m.validate(&[]);
    assert_eq!(count(&out, "W943"), 0, "{out}");
    let (out, _) = m.validate(&["--as-of", "2026-12-23"]);
    assert_eq!(count(&out, "W943"), 1, "{out}");
    let (out, _) = m.validate(&["--as-of", "2019-12-23"]);
    assert_eq!(count(&out, "W943"), 0, "{out}");
    assert_eq!(m.item("2026-12-23", "RISK-HOME-001")["state"], "expired");
}

/// A model in a git repository whose every date-bearing check carries the date `d`: an expired-or-not
/// ResidualRisk (`W943`), an architecture-rule waiver (`W664`), and accepted ADRs edited in the working tree
/// with amendments dated `d` (`W324`) — one recorded only in the committed file, one added with the edit.
fn dated(d: &str) -> Model {
    let m = Model::new();
    m.write(".syscribe.toml", &format!("{TOML}\n[traceability]\nrequire_amendments = true\n"));
    m.write(
        "Risks/RISK-HOME-001.md",
        &format!("---\ntype: ResidualRisk\nid: RISK-HOME-001\nname: \"Accepted\"\nstatus: proposed\nfaultSet: [REQ-HOME-001]\nexpires: {d}\n---\n\nRisk.\n"),
    );
    m.write("P/_index.md", "---\ntype: Package\nname: P\n---\n\nParts.\n");
    for (n, layer) in [("A", "layer: ui\n"), ("B", "layer: domain\n"), ("C", "layer: platform\n")] {
        m.write(
            &format!("P/{n}.md"),
            &format!("---\ntype: PartDef\nname: {n}\ndomain: software\n{layer}features:\n  - {{name: o, type: Port, direction: out}}\n  - {{name: i, type: Port, direction: in}}\n---\n\n{n}.\n"),
        );
    }
    m.write(
        "P/Top.md",
        "---\ntype: PartDef\nname: Top\ndomain: system\nfeatures:\n  - {name: a, typedBy: P::A}\n  - {name: b, typedBy: P::B}\n  - {name: c, typedBy: P::C}\nconnections:\n  - {from: b.o, to: a.i}\n  - {from: c.o, to: a.i}\n---\n\nTop.\n",
    );
    m.write(
        "Rules/AR-ARC-001.md",
        &format!("---\ntype: ArchitectureRule\nid: AR-ARC-001\nname: the rule\nkind: allow-only\nfrom: {{layer: ui}}\nto: {{layer: domain}}\nwaivers:\n  - {{element: P::A, rationale: \"legacy\", expires: \"{d}\"}}\n---\n\nWhy.\n"),
    );
    let adr = |id: &str, body: &str, dates: &[&str]| {
        let am: String = dates.iter().map(|x| format!("  - date: {x}\n    by: owner\n    reason: widened\n    kind: clarification\n")).collect();
        let am = if am.is_empty() { String::new() } else { format!("amendments:\n{am}") };
        format!("---\ntype: ADR\nid: {id}\nname: Decision\nstatus: accepted\n{am}---\n\n## Decision\n\n{body}\n")
    };
    m.write("Decisions/ADR-HOME-001.md", &adr("ADR-HOME-001", "Use X for A.", &[d]));
    m.write("Decisions/ADR-HOME-002.md", &adr("ADR-HOME-002", "Use Y for A.", &[]));
    let git = |a: &[&str]| {
        // a fixed commit date: the history is git state, the same whatever day the test runs
        let o = Command::new("git")
            .arg("-C")
            .arg(&m.root)
            .args(a)
            .env("GIT_AUTHOR_DATE", "2026-01-01T12:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-01-01T12:00:00Z")
            .output()
            .unwrap();
        assert!(o.status.success(), "git {a:?}: {}", String::from_utf8_lossy(&o.stderr));
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.email", "owner@example.com"]);
    git(&["config", "user.name", "Owner"]);
    git(&["config", "commit.gpgsign", "false"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "base"]);
    m.write("Decisions/ADR-HOME-001.md", &adr("ADR-HOME-001", "Use X for A and B.", &[d]));
    m.write("Decisions/ADR-HOME-002.md", &adr("ADR-HOME-002", "Use Y for A and B.", &[d]));
    m
}

/// `validate <extra>` of `m` with its root, its commit and the date `d` written out of the text.
fn normalised(m: &Model, d: &str, extra: &[&str]) -> String {
    let (out, _) = m.validate(extra);
    let sha = Command::new("git").arg("-C").arg(&m.root).args(["rev-parse", "--short=10", "HEAD"]).output().unwrap();
    let sha = String::from_utf8_lossy(&sha.stdout).trim().to_string();
    out.replace(&m.root.display().to_string(), "<ROOT>").replace(&sha, "<SHA>").replace(d, "<D>")
}

#[test]
fn plain_validate_is_identical_on_any_two_days() {
    // REQ-TRS-RECUR-006 / ADR-SYS-RECUR-001 addendum 5: plain `validate` reads no clock. Moving every date of the
    // model from far in the past to far in the future is the same as moving the clock across all of them: the
    // output must not change. `--as-of` is where the dates count.
    let (past, future) = ("2000-01-01", "2999-12-31");
    let (a, b) = (dated(past), dated(future));
    let (pa, pb) = (normalised(&a, past, &[]), normalised(&b, future, &[]));
    assert_eq!(pa, pb, "plain validate depends on the day:\n--- dated {past}\n{pa}\n--- dated {future}\n{pb}");
    for code in ["W943", "I781"] {
        assert_eq!(count(&pa, code), 0, "{pa}");
    }
    assert!(!rows(&pa, "W664").iter().any(|l| l.contains("expired")), "{pa}");
    // the date-free W324 is still there: ADR-HOME-001's uncommitted edit has no amendment added with it
    assert!(rows(&pa, "W324").iter().any(|l| l.contains("ADR-HOME-001")), "{pa}");
    assert!(!rows(&pa, "W324").iter().any(|l| l.contains("ADR-HOME-002")), "{pa}");
    // as of a date between the two, the past model has expired and the future one has not
    let (qa, qb) = (normalised(&a, past, &["--as-of", "2500-01-01"]), normalised(&b, future, &["--as-of", "2500-01-01"]));
    for code in ["W943", "W664"] {
        assert_eq!(count(&qa, code), 1, "{code}: {qa}");
        assert_eq!(count(&qb, code), 0, "{code}: {qb}");
    }
    assert!(rows(&qa, "W324").iter().any(|l| l.contains("ADR-HOME-002")), "{qa}");
    assert!(!rows(&qb, "W324").iter().any(|l| l.contains("ADR-HOME-002")), "{qb}");
}

// ── TC-TRS-RECUR-007: interactions ───────────────────────────────────────────

#[test]
fn next_offers_due_recurring_items_first_and_hides_those_not_yet_due() {
    let m = Model::new();
    m.pi("001", "priority: high\n");
    m.pi("002", "priority: high\nrecurs: P1M\ncompletions:\n  - date: 2026-10-01\n");
    m.pi("003", "priority: high\nrecurs: P1Y\ncompletions:\n  - date: 2026-12-01\n");
    let (o, e, c) = m.run(&["next", "--json", "--as-of", "2026-12-23"]);
    assert_eq!(c, 0, "{o}{e}");
    let v: Value = serde_json::from_str(&o).unwrap();
    let ids: Vec<&str> = v["candidates"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["PI-HOME-002", "PI-HOME-001"], "{o}");
    assert!(v["skipped"].as_array().unwrap().iter().any(|s| s["id"] == "PI-HOME-003"), "{o}");
    assert_eq!(v["candidates"][0]["due"]["state"], "overdue", "{o}");
}

#[test]
fn done_on_a_recurring_item_prints_the_completion_command() {
    let m = Model::new();
    m.pi("001", "recurs: P1M\ncompletions:\n  - date: 2026-10-01\n");
    let (o, e, _) = m.run(&["done", "PI-HOME-001"]);
    assert!(o.contains("completion.add"), "{o}{e}");
    assert!(!o.contains("status=done"), "{o}");
}

#[test]
fn baseline_show_due_evaluates_as_of_the_baseline_date() {
    let m = chores();
    let (o, e, c) = m.run(&["baseline", "create", "--id", "BL-HOME-01", "--tag", "REL-HOME-01", "--name", "Release", "--date", "2027-06-01", "--allow-dirty"]);
    assert_eq!(c, 0, "{o}{e}");
    let (o, e, c) = m.run(&["baseline", "show", "BL-HOME-01", "--due"]);
    assert_eq!(c, 0, "{o}{e}");
    assert!(o.contains("as of 2027-06-01"), "{o}");
    assert!(o.contains("PI-HOME-002") && o.contains("overdue"), "{o}");
}

// ── TC-TRS-RECUR-008: discoverability and the life example ──────────────────

#[test]
fn recurrence_is_discoverable() {
    let (o, _, c) = run_bare(&["help", "due"]);
    assert_eq!(c, 0);
    assert!(o.contains("--as-of") && o.contains("recurs"), "{o}");
    for kw in ["recur", "overdue", "expiry"] {
        let (o, _, _) = run_bare(&["help", "--search", kw]);
        assert!(o.contains("due"), "{kw}: {o}");
    }
    let (o, _, _) = run_bare(&["help", "tasks"]);
    assert!(o.to_lowercase().contains("schedule a recurring check") && o.to_lowercase().contains("log an occurrence"), "{o}");
    for code in ["E780", "E781", "E782", "W780", "W781", "W782", "W783", "I780", "I781"] {
        let (o, _, c) = run_bare(&["explain", code]);
        assert_eq!(c, 0, "{code}");
        assert!(o.contains(code), "{code}: {o}");
    }
    for t in ["PlanningItem", "TestCase", "ReviewRecord"] {
        let (o, _, _) = run_bare(&["template", t]);
        assert!(o.contains("recurs"), "{t}: {o}");
    }
    let (o, _, _) = run_bare(&["help", "PlanningItem"]);
    assert!(o.contains("completions"), "{o}");
    let (o, _, _) = run_bare(&["--agent-instructions"]);
    assert!(o.contains("syscribe -m <root> due") || o.contains(" due "), "{o}");
}

#[test]
fn the_life_example_has_an_agenda() {
    let root = life();
    let (o, _, c) = run_bare(&["-m", root.to_str().unwrap(), "validate"]);
    assert_eq!(c, 0, "{o}");
    let (o, e, c) = run_bare(&["-m", root.to_str().unwrap(), "due", "--as-of", "2026-12-23", "--json"]);
    assert_eq!(c, 0, "{o}{e}");
    let d: Value = serde_json::from_str(&o).unwrap();
    let state = |id: &str, field: Option<&str>| -> String {
        d["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["id"] == id && i["field"] == serde_json::json!(field))
            .map(|i| i["state"].as_str().unwrap().to_string())
            .unwrap_or_else(|| panic!("{id} {field:?}: {d}"))
    };
    assert_eq!(state("PI-LIFE-004", None), "soon");
    assert_eq!(state("DOC-002", Some("expiresOn")), "expiring");
    assert_eq!(state("POS-001", None), "ok");
    assert_eq!(state("POS-001", Some("warrantyUntil")), "ok");
    let (_, _, c) = run_bare(&["-m", root.to_str().unwrap(), "due", "--as-of", "2027-06-01", "--overdue"]);
    assert_eq!(c, 2);
}
