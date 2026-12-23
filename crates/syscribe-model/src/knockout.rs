//! Knockout screens for design values (GH #585, `ADR-SYS-KNOCKOUT-001`, `REQ-TRS-KNOCKOUT-001..010`).
//!
//! A gene-essentiality screen knocks out one gene at a time and records which phenotypes change. The
//! model equivalent: change one design value at a time, in memory, and record which in-process checks
//! change their outcome. A value whose change nothing notices is a value nothing in the model checks.
//!
//! **Subjects** ([`Subject`]) are the scalar slots that can be written as `{{X.y}}`: every attribute of
//! [`crate::value_refs::attributes_of`] (design values) and every feature parameter `<Feature>.<param>`
//! that is not derived or bound to another. Numbers, booleans and enumeration literals are screened;
//! anything else is `not-screened` with the reason.
//!
//! **Probes** follow a fixed ladder in three rings ([`ladder`]), computed in decimal on the written text:
//! near (×1.1, ×0.9), far (×2, ×0.5 and the bounds of a declared range) and knockout (0, −v). A probe
//! replaces the one scalar in a copy of the holder's frontmatter; the model files are never written.
//!
//! **Detectors** judge a probe: D1 the constraint checks, D2 the budget roll-up, D3 the
//! `parameterConstraints:` of the lens's Configuration, D4 the executable scenarios whose subject reads
//! the value, and, on request, D5 the validation findings (through the incremental `Revalidator`, with
//! [`EXCLUDED_FINDING_CODES`] left out). **Indicators** are recorded and never count: I1 mentions as
//! `{{X.y}}`, I2 a change of the Configuration's build variables, I3 numeric literals equal to the value
//! in machines, scenario steps and the constraint expressions the holder links to.
//!
//! **Grades** ([`Grade`]), best to worst: killed, loose, exported, mentioned-only, unnoticed,
//! not-screened. `knockout --record` keeps them in `<model>/.syscribe/knockout.json`, each with a hash over
//! the elements it rests on ([`record`], [`Records::fresh`]). `validate` raises `W333` (opt-in,
//! `[references] knockout = true`) for a cited or bound value that the cheap checks (D1–D3) and any fresh
//! record leave `unnoticed` or `mentioned-only` ([`w333_findings`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_yaml::Value as Y;

use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;
use crate::validator::{Finding, Severity};
use crate::value_refs as vr;

/// Finding codes D5 never counts: they react to any edit of content, so every value would be killed.
pub const EXCLUDED_FINDING_CODES: &[&str] = &["W090", "W091", "W096", "W520", "E520", "W324", "W095", "E331", "W333"];
/// How many records `knockout.json` keeps per subject.
pub const RECORD_KEEP: usize = 100;
/// The most bisection runs `--slack` makes in one direction.
pub const MAX_BISECT: usize = 20;
/// The lens label of the base (150 %) model.
pub const BASE_LENS: &str = "base";

// ── grades, rings, detectors ─────────────────────────────────────────────────

/// The grade of one subject, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Grade {
    /// A decisive detector noticed a near-ring probe.
    Killed,
    /// Only far- or knockout-ring probes were noticed: the value is checked, with slack.
    Loose,
    /// Nothing noticed a probe, but the value reaches the build (I2).
    Exported,
    /// Nothing noticed or exports it, but a Requirement or TestCase mentions it (I1).
    MentionedOnly,
    Unnoticed,
    /// Not a numeric, boolean or enumeration value, or inactive in the lens.
    NotScreened,
}

impl Grade {
    pub fn label(self) -> &'static str {
        match self {
            Grade::Killed => "killed",
            Grade::Loose => "loose",
            Grade::Exported => "exported",
            Grade::MentionedOnly => "mentioned-only",
            Grade::Unnoticed => "unnoticed",
            Grade::NotScreened => "not-screened",
        }
    }

    /// Whether the grade counts as verified for the score (`loose` only unless `knockout_ring = "near"`).
    pub fn verified(self, near_only: bool) -> bool {
        self == Grade::Killed || (self == Grade::Loose && !near_only)
    }

    /// `unnoticed` and `mentioned-only`: nothing checks the value.
    pub fn survivor(self) -> bool {
        matches!(self, Grade::Unnoticed | Grade::MentionedOnly)
    }

    /// Whether `validate` raises `W333` for a claimed value with this grade (owner decisions 3 and 7).
    pub fn warns(self, near_only: bool) -> bool {
        self.survivor() || (near_only && self == Grade::Loose)
    }
}

/// The ring of a probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ring {
    Near,
    Far,
    Knockout,
}

impl Ring {
    pub fn label(self) -> &'static str {
        match self {
            Ring::Near => "near",
            Ring::Far => "far",
            Ring::Knockout => "knockout",
        }
    }

    /// `--rings near|far|all`: the outermost ring screened.
    pub fn parse_outermost(s: &str) -> Result<Ring, String> {
        match s {
            "near" => Ok(Ring::Near),
            "far" => Ok(Ring::Far),
            "all" | "knockout" => Ok(Ring::Knockout),
            other => Err(format!("--rings expects near, far or all, got '{other}'")),
        }
    }
}

/// What judged a probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DetectorKind {
    Constraint,
    Budget,
    ParameterConstraint,
    Scenario,
    Finding,
}

impl DetectorKind {
    pub fn label(self) -> &'static str {
        match self {
            DetectorKind::Constraint => "constraint",
            DetectorKind::Budget => "budget",
            DetectorKind::ParameterConstraint => "parameterConstraint",
            DetectorKind::Scenario => "scenario",
            DetectorKind::Finding => "finding",
        }
    }
}

/// The detectors a screen runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Detectors {
    pub constraints: bool,
    pub budgets: bool,
    pub params: bool,
    pub scenarios: bool,
    /// D5, `--findings`.
    pub findings: bool,
}

impl Default for Detectors {
    fn default() -> Self {
        Detectors { constraints: true, budgets: true, params: true, scenarios: true, findings: false }
    }
}

impl Detectors {
    /// D1–D3: what `validate` computes.
    pub fn cheap() -> Self {
        Detectors { scenarios: false, ..Default::default() }
    }

    /// `--detectors constraints,budgets,params,scenarios` (D5 stays as `--findings` sets it).
    pub fn parse(list: &str) -> Result<Self, String> {
        let mut d = Detectors { constraints: false, budgets: false, params: false, scenarios: false, findings: false };
        for t in list.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            match t {
                "constraints" => d.constraints = true,
                "budgets" => d.budgets = true,
                "params" => d.params = true,
                "scenarios" => d.scenarios = true,
                other => return Err(format!("--detectors: unknown detector '{other}' (expected constraints, budgets, params, scenarios)")),
            }
        }
        Ok(d)
    }
}

/// Builds fresh plants for one run of a TestCase whose `plants:` drive a machine (the CLI's FMI hook).
pub type PlantFactoryBox = Box<dyn Fn() -> Result<crate::plant::CoSim, Vec<String>>>;
/// `(lens elements, TestCase, machine)` → a plant factory, `None` when the TestCase declares none.
pub type PlantHook<'a> = dyn Fn(&[RawElement], &RawElement, &crate::ir::Machine) -> Result<Option<PlantFactoryBox>, String> + 'a;

/// What to screen and how.
pub struct Request<'a> {
    pub model_root: &'a Path,
    /// The Configuration (id or qualified name); `None` screens the base model.
    pub config: Option<String>,
    /// `<Elem>.<attr>` / `<Feature>.<param>` arguments; empty screens the whole lens.
    pub subjects: Vec<String>,
    /// Restrict the whole-lens screen to holders under this package.
    pub under: Option<String>,
    pub detectors: Detectors,
    /// The outermost ring screened.
    pub rings: Ring,
    pub slack: bool,
    /// `[references] knockout_ring = "near"`: `loose` does not count.
    pub near_only: bool,
    pub max_subjects: Option<usize>,
    pub deadline: Option<Instant>,
    pub plants: Option<&'a PlantHook<'a>>,
    /// The configuration D5 validates with; `None` loads it from the model root.
    pub validate_config: Option<crate::config::ValidateConfig>,
}

impl<'a> Request<'a> {
    pub fn new(model_root: &'a Path) -> Self {
        Request {
            model_root,
            config: None,
            subjects: Vec::new(),
            under: None,
            detectors: Detectors::default(),
            rings: Ring::Knockout,
            slack: false,
            near_only: false,
            max_subjects: None,
            deadline: None,
            plants: None,
            validate_config: None,
        }
    }
}

// ── report ───────────────────────────────────────────────────────────────────

/// One probe and what noticed it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeReport {
    pub ring: Ring,
    pub value: String,
    /// The decisive detectors whose outcome flipped (`kind:id`).
    pub noticed_by: Vec<String>,
    /// I2: the probe changed the Configuration's build variables.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub exported: bool,
    #[serde(skip)]
    num: Option<f64>,
}

/// One detector that noticed the subject, with the first probe that flipped it in each direction.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectorHit {
    pub kind: DetectorKind,
    pub id: String,
    /// The element whose check it is.
    pub element: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub up: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub down: Option<String>,
    /// A boolean or enumeration probe that flipped it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other: Option<String>,
}

/// An element that renders the subject as `{{X.y}}` (I1).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mention {
    pub element: String,
    #[serde(rename = "type")]
    pub element_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip)]
    qname: String,
}

impl Mention {
    /// A Requirement or TestCase: what makes a value `mentioned-only`.
    pub fn is_claim(&self) -> bool {
        matches!(self.element_type.as_str(), "Requirement" | "TestCase")
    }
}

/// A numeric literal equal to the subject's value where it should be read (I3).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnwiredCopy {
    pub element: String,
    #[serde(rename = "type")]
    pub element_type: String,
    /// `machine`, `scenario` or `constraint`.
    #[serde(rename = "in")]
    pub place: &'static str,
    pub literal: String,
    /// The line it is on, trimmed.
    pub context: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Indicators {
    pub mentions: Vec<Mention>,
    pub exported: bool,
    /// The build variables a probe changed.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub exported_vars: Vec<String>,
    pub copies: Vec<UnwiredCopy>,
}

/// `[last survived, first killed]` on one side of the value.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub survived: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub killed: Option<String>,
    /// `--slack`: the value at which a check first flips, refined by bisection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flip: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bisections: Option<usize>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bracket {
    pub up: Side,
    pub down: Side,
}

/// One screened subject.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectReport {
    /// `Elem.attr` or `<Feature>.<param>`.
    pub subject: String,
    /// `designValue` or `featureParameter`.
    pub kind: &'static str,
    pub holder: String,
    pub file: String,
    pub value: Option<String>,
    pub unit: Option<String>,
    pub grade: Grade,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// In the score's population (cited as `{{X.y}}`, or a feature parameter).
    pub counted: bool,
    pub probes: Vec<ProbeReport>,
    pub detectors: Vec<DetectorHit>,
    pub indicators: Indicators,
    pub bracket: Bracket,
    /// Qualified names the record hash rests on.
    #[serde(skip)]
    pub members: Vec<String>,
}

impl SubjectReport {
    /// The detector kinds that noticed it.
    pub fn kinds(&self) -> Vec<DetectorKind> {
        let mut k: Vec<DetectorKind> = self.detectors.iter().map(|d| d.kind).collect();
        k.sort();
        k.dedup();
        k
    }

    /// A near-ring probe was noticed.
    pub fn near_noticed(&self) -> bool {
        self.probes.iter().any(|p| p.ring == Ring::Near && !p.noticed_by.is_empty())
    }
}

/// One scenario left out of D4.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioNote {
    pub test_case: String,
    pub scenario: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// The screen of one lens.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// `base` or the Configuration id.
    pub lens: String,
    pub subjects: Vec<SubjectReport>,
    /// Scenarios that fail or error on the unperturbed lens (excluded from D4).
    pub baseline_failing: Vec<ScenarioNote>,
    /// Scenarios D4 cannot run (plants without a plant hook).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_run: Vec<ScenarioNote>,
    /// Constraint checks unresolved on the unperturbed lens: they cannot notice anything.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unresolved_checks: Vec<String>,
    /// D5's excluded codes, with `--findings`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluded_codes: Option<Vec<&'static str>>,
    /// Attributes with no value (not listed unless named).
    pub no_value: usize,
    /// The subject cap or the time budget cut the screen short.
    pub truncated: bool,
    pub score: f64,
    /// Counted subjects that are graded (the score's denominator).
    pub counted: usize,
    pub verified: usize,
}

/// Score over `subjects`: (verified) / (counted − not-screened); 100 when nothing is counted.
pub fn score_of(grades: impl IntoIterator<Item = (bool, Grade)>, near_only: bool) -> (f64, usize, usize) {
    let mut counted = 0;
    let mut verified = 0;
    for (c, g) in grades {
        if !c || g == Grade::NotScreened {
            continue;
        }
        counted += 1;
        if g.verified(near_only) {
            verified += 1;
        }
    }
    let score = if counted == 0 { 100.0 } else { 100.0 * verified as f64 / counted as f64 };
    (score, counted, verified)
}

// ── decimals ─────────────────────────────────────────────────────────────────

/// A decimal `m / 10^s`.
#[derive(Debug, Clone, Copy)]
struct Dec {
    m: i128,
    s: u32,
}

fn pow10(n: u32) -> i128 {
    10i128.pow(n.min(30))
}

fn div_round(n: i128, q: i128) -> i128 {
    let (n, q) = if q < 0 { (-n, -q) } else { (n, q) };
    if n >= 0 {
        (n + q / 2) / q
    } else {
        -((-n + q / 2) / q)
    }
}

impl Dec {
    fn rescale(self, s: u32) -> i128 {
        if s >= self.s {
            self.m * pow10(s - self.s)
        } else {
            div_round(self.m, pow10(self.s - s))
        }
    }

    fn eq(self, o: Dec) -> bool {
        let s = self.s.max(o.s);
        self.rescale(s) == o.rescale(s)
    }

    fn cmp(self, o: Dec) -> std::cmp::Ordering {
        let s = self.s.max(o.s);
        self.rescale(s).cmp(&o.rescale(s))
    }

    fn f(self) -> f64 {
        self.m as f64 / pow10(self.s) as f64
    }

    /// `self × num / den` rounded half away from zero to `places`.
    fn ratio(self, num: i128, den: i128, places: u32) -> Dec {
        let (mut n, mut q) = (self.m * num, den);
        if places >= self.s {
            n *= pow10(places - self.s);
        } else {
            q *= pow10(self.s - places);
        }
        Dec { m: div_round(n, q), s: places }
    }

    fn add(self, o: Dec) -> Dec {
        let s = self.s.max(o.s);
        Dec { m: self.rescale(s) + o.rescale(s), s }
    }

    fn neg(self) -> Dec {
        Dec { m: -self.m, s: self.s }
    }

    fn from_f64(x: f64, places: u32) -> Dec {
        Dec { m: (x * pow10(places) as f64).round() as i128, s: places }
    }

    fn zero() -> Dec {
        Dec { m: 0, s: 0 }
    }

    /// Formatted with trailing zeros removed down to `min_places` decimals.
    fn fmt(self, min_places: u32) -> String {
        let (mut m, mut s) = (self.m, self.s);
        while s > min_places && m % 10 == 0 {
            m /= 10;
            s -= 1;
        }
        let neg = m < 0;
        let digits = m.unsigned_abs().to_string();
        let body = if s == 0 {
            digits
        } else {
            let s = s as usize;
            let padded = if digits.len() <= s { format!("{}{digits}", "0".repeat(s + 1 - digits.len())) } else { digits };
            let (a, b) = padded.split_at(padded.len() - s);
            format!("{a}.{b}")
        };
        if neg && body.chars().any(|c| c != '0' && c != '.') {
            format!("-{body}")
        } else {
            body
        }
    }
}

/// A plain number as written: sign, magnitude and the unit word after it.
#[derive(Debug, Clone)]
struct NumText {
    dec: Dec,
    /// Digits after the decimal point.
    places: u32,
    /// What follows the number (a unit word with its spacing), kept on every probe.
    suffix: String,
}

fn num_re() -> &'static regex::Regex {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| {
        regex::Regex::new(r"^\s*([+-]?)([0-9]{1,3}(?:[ ,_'][0-9]{3})+(?:\.[0-9]+)?|[0-9]+(?:\.[0-9]+)?)(\s*[A-Za-zµ°%][A-Za-z0-9µ°%/^·*]*)?\s*$").expect("number regex")
    })
}

fn parse_num(text: &str) -> Option<NumText> {
    let c = num_re().captures(text)?;
    let digits: String = c[2].chars().filter(|ch| ch.is_ascii_digit() || *ch == '.').collect();
    let (int, frac) = digits.split_once('.').unwrap_or((&digits, ""));
    let places = frac.len() as u32;
    let mut m: i128 = format!("{int}{frac}").parse().ok()?;
    if &c[1] == "-" {
        m = -m;
    }
    Some(NumText { dec: Dec { m, s: places }, places, suffix: c.get(3).map(|x| x.as_str().to_string()).unwrap_or_default() })
}

/// A declared range's ends, `None` for an open (`*`) end (GH #628): `lo..hi`, `lo..=hi`, or the bracketed forms of an
/// `AttributeDef`/`features:` entry `range:` (`[lo, hi)`, `(*, hi]`, …). Whether an end is open does not matter here:
/// a far probe at a bound is clamped to it either way.
fn parse_range(s: &str) -> Option<(Option<Dec>, Option<Dec>)> {
    let t = s.trim();
    let bracketed = t.len() >= 2 && t.starts_with(['[', '(']) && t.ends_with([']', ')']);
    let (lo, hi) = if bracketed { t[1..t.len() - 1].split_once(',')? } else { t.split_once("..")? };
    let hi = if bracketed { hi } else { hi.trim().trim_start_matches('=') };
    let end = |x: &str| if x.trim() == "*" { Some(None) } else { parse_num(x.trim()).map(|n| Some(n.dec)) };
    match (end(lo)?, end(hi)?) {
        (None, None) => None,
        r => Some(r),
    }
}

// ── subjects ─────────────────────────────────────────────────────────────────

/// Where a subject's value is written.
#[derive(Debug, Clone)]
enum Slot {
    /// A `features:` entry, by its index path (outermost first) and its `name:` (GH #601, `REQ-TRS-VARVAL-007`
    /// #slot: by position, so two same-name entries are told apart; the name guards against a file that differs).
    Feature(Vec<usize>, String),
    /// A frontmatter field (`value`, `default`, a budget field).
    Field(String),
    /// A tagged value of an explicit stereotype application.
    Tagged { label: String, key: String },
    /// The Configuration's `parameterBindings` entry (keys that name the parameter today are replaced).
    Binding { feature: String, param: String, keys: Vec<String> },
    /// The feature's own parameter declaration (`value:` when fixed, else `default:`).
    ParamDecl { param: String },
}

/// What kind of value a subject holds.
#[derive(Debug, Clone)]
enum VKind {
    Num { n: NumText, integer: bool, yaml_number: bool },
    Bool(bool),
    Enum { others: Vec<String> },
}

/// One knockout subject in a lens.
#[derive(Debug, Clone)]
struct Subject {
    key: String,
    kind: &'static str,
    /// Qualified name of the element whose frontmatter holds the value (for a feature parameter under a
    /// Configuration, the Configuration).
    holder: String,
    /// The element shown as the holder (the owner of an `Attribute` child; the FeatureDef of a parameter).
    shown: String,
    file: String,
    value: Option<String>,
    unit: Option<String>,
    slot: Slot,
    vkind: Result<VKind, String>,
    range: Option<(Option<Dec>, Option<Dec>)>,
    /// Feature parameter: `(feature qname, param)`; design value: `(file, own path)`.
    ident: (String, String),
    members: Vec<String>,
    /// The slot in the projected view when it differs from [`Subject::slot`] (a Configuration lens drops the
    /// entries gated out, so a `features:` entry has another index there).
    view_slot: Option<Slot>,
    /// On the base model, a member of an alternative group (GH #601): the holder with the group's other members
    /// removed, so the checks read this alternative, and the slot in it.
    alt: Option<(RawElement, Slot)>,
    /// The feature-parameter placeholder the value is bound to: not screened itself (the parameter is).
    bound: Option<String>,
}

fn is(e: &RawElement, t: ElementType) -> bool {
    e.frontmatter.element_type.as_ref() == Some(&t)
}

fn type_label(e: &RawElement) -> String {
    e.frontmatter.element_type.as_ref().map(|t| format!("{t:?}")).unwrap_or_else(|| "-".into())
}

fn is_draft(e: &RawElement) -> bool {
    e.frontmatter.status.as_deref() == Some("draft")
}

fn yscalar(v: &Y) -> Option<String> {
    match v {
        Y::String(s) => Some(s.trim().to_string()),
        Y::Number(n) => Some(n.to_string()),
        Y::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The `features:` entry at index path `at`, if any and if it is named `name`.
fn feature_entry<'a>(list: &'a [Y], at: &[usize], name: &str) -> Option<&'a serde_yaml::Mapping> {
    let (first, rest) = at.split_first()?;
    let m = list.get(*first)?.as_mapping()?;
    if rest.is_empty() {
        return (m.get("name").and_then(Y::as_str) == Some(name)).then_some(m);
    }
    feature_entry(m.get("features")?.as_sequence()?, rest, name)
}

fn feature_entry_mut<'a>(list: &'a mut [Y], at: &[usize], name: &str) -> Option<&'a mut serde_yaml::Mapping> {
    let (first, rest) = at.split_first()?;
    let m = list.get_mut(*first)?.as_mapping_mut()?;
    if rest.is_empty() {
        return (m.get("name").and_then(Y::as_str) == Some(name)).then_some(m);
    }
    feature_entry_mut(m.get_mut("features")?.as_sequence_mut()?, rest, name)
}

/// Remove the `features:` entries at `paths` (index paths of the same depth, as alternative groups have).
fn remove_feature_entries(list: &mut Vec<Y>, paths: &[Vec<usize>]) {
    fn remove_at(list: &mut Vec<Y>, p: &[usize]) {
        match p {
            [] => {}
            [last] => {
                if *last < list.len() {
                    list.remove(*last);
                }
            }
            [first, rest @ ..] => {
                if let Some(Y::Sequence(sub)) = list.get_mut(*first).and_then(Y::as_mapping_mut).and_then(|m| m.get_mut("features")) {
                    remove_at(sub, rest);
                }
            }
        }
    }
    let mut ps: Vec<&Vec<usize>> = paths.iter().collect();
    ps.sort();
    for p in ps.into_iter().rev() {
        remove_at(list, p);
    }
}

/// The literals of an `EnumerationDef` a type reference names.
fn enum_literals(elements: &[RawElement], resolver: &Resolver, type_ref: &str) -> Option<Vec<String>> {
    let d = resolver.resolve_ref(elements, type_ref).filter(|d| is(d, ElementType::EnumerationDef))?;
    let lits: Vec<String> = d.frontmatter.values.iter().flatten().filter_map(|v| v.get("name").and_then(Y::as_str).map(str::to_string)).collect();
    (!lits.is_empty()).then_some(lits)
}

fn integer_typed(type_ref: Option<&str>) -> bool {
    type_ref.is_some_and(|t| t.rsplit("::").next() == Some("Integer"))
}

/// Classify a value: number, boolean or enumeration literal, else why it is not screened.
fn classify(value: Option<&str>, yaml_number: bool, type_ref: Option<&str>, enum_lits: Option<Vec<String>>) -> Result<VKind, String> {
    let Some(v) = value else { return Err("no value".into()) };
    if let Some(lits) = enum_lits {
        let bare = v.rsplit("::").next().unwrap_or(v);
        if lits.iter().any(|l| l == bare) {
            let prefix = v.strip_suffix(bare).unwrap_or("");
            let others = lits.iter().filter(|l| l.as_str() != bare).map(|l| format!("{prefix}{l}")).collect();
            return Ok(VKind::Enum { others });
        }
        return Err(format!("'{v}' is not one of the enumeration's literals"));
    }
    match v {
        "true" => return Ok(VKind::Bool(true)),
        "false" => return Ok(VKind::Bool(false)),
        _ => {}
    }
    match parse_num(v) {
        Some(n) => {
            let integer = integer_typed(type_ref) || (n.places == 0 && !v.contains('.'));
            Ok(VKind::Num { integer, yaml_number: yaml_number && n.suffix.is_empty(), n })
        }
        None => Err(format!("'{v}' is not a plain number, a boolean or an enumeration literal")),
    }
}

/// The YAML value of a slot in `e`, for a design value.
fn slot_yaml(e: &RawElement, slot: &Slot) -> Option<Y> {
    let fm = &e.frontmatter;
    match slot {
        Slot::Feature(at, name) => {
            let m = feature_entry(fm.features.as_deref()?, at, name)?;
            m.get("value").or_else(|| m.get("default")).cloned()
        }
        Slot::Field(f) => field_get(e, f),
        Slot::Tagged { label, key } => tagged_entry(fm.metadata.as_deref()?, label).and_then(|m| m.get(key.as_str()).cloned()),
        _ => None,
    }
}

fn field_get(e: &RawElement, f: &str) -> Option<Y> {
    let fm = &e.frontmatter;
    Some(match f {
        "value" => fm.value.clone()?,
        "default" => fm.default.clone()?,
        "ram" => fm.ram.clone()?,
        "flash" => fm.flash.clone()?,
        "nvm" => fm.nvm.clone()?,
        "stack" => fm.stack.clone()?,
        "ramCapacity" => fm.ram_capacity.clone()?,
        "flashCapacity" => fm.flash_capacity.clone()?,
        "nvmCapacity" => fm.nvm_capacity.clone()?,
        "margin" => fm.margin.clone()?,
        "period" => fm.period.clone()?,
        "deadline" => fm.deadline.clone()?,
        "priority" => fm.priority.clone()?,
        "cpuMargin" => fm.cpu_margin.clone()?,
        "wcet" => Y::String(fm.wcet.clone()?),
        "failureRate" => Y::Number(serde_yaml::Number::from(fm.failure_rate?)),
        "diagnosticCoverage" => Y::Number(serde_yaml::Number::from(fm.diagnostic_coverage?)),
        _ => return None,
    })
}

fn field_set(e: &mut RawElement, f: &str, v: Y) -> bool {
    let fm = &mut e.frontmatter;
    let num = |v: &Y| v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()));
    match f {
        "value" => fm.value = Some(v),
        "default" => fm.default = Some(v),
        "ram" => fm.ram = Some(v),
        "flash" => fm.flash = Some(v),
        "nvm" => fm.nvm = Some(v),
        "stack" => fm.stack = Some(v),
        "ramCapacity" => fm.ram_capacity = Some(v),
        "flashCapacity" => fm.flash_capacity = Some(v),
        "nvmCapacity" => fm.nvm_capacity = Some(v),
        "margin" => fm.margin = Some(v),
        "period" => fm.period = Some(v),
        "deadline" => fm.deadline = Some(v),
        "priority" => fm.priority = Some(v),
        "cpuMargin" => fm.cpu_margin = Some(v),
        "wcet" => fm.wcet = yscalar(&v),
        "failureRate" => fm.failure_rate = num(&v),
        "diagnosticCoverage" => fm.diagnostic_coverage = num(&v),
        _ => return false,
    }
    true
}

/// The explicit `metadata:` application whose definition's last segment is `label`.
fn tagged_entry<'a>(list: &'a [Y], label: &str) -> Option<&'a serde_yaml::Mapping> {
    list.iter().filter_map(Y::as_mapping).find(|m| app_label(m).as_deref() == Some(label))
}

fn app_label(m: &serde_yaml::Mapping) -> Option<String> {
    ["type", "apply", "def"].iter().find_map(|k| m.get(*k).and_then(Y::as_str)).map(|d| d.rsplit("::").next().unwrap_or(d).to_string())
}

fn set_tagged(list: &mut [Y], label: &str, key: &str, v: Y) -> bool {
    for entry in list.iter_mut() {
        if let Y::String(s) = entry {
            if s.rsplit("::").next() == Some(label) {
                let mut m = serde_yaml::Mapping::new();
                m.insert(Y::from("type"), Y::String(s.clone()));
                *entry = Y::Mapping(m);
            }
        }
        if let Y::Mapping(m) = entry {
            if app_label(m).as_deref() == Some(label) {
                m.insert(Y::from(key), v);
                return true;
            }
        }
    }
    false
}

fn set_param_decl(list: &mut [Y], param: &str, v: Y) -> bool {
    for p in list.iter_mut().filter_map(Y::as_mapping_mut) {
        if p.get("name").and_then(Y::as_str) == Some(param) {
            let key = if p.contains_key("value") { "value" } else { "default" };
            p.insert(Y::from(key), v);
            return true;
        }
    }
    false
}

fn set_binding(map: &mut Option<Y>, feature: &str, param: &str, keys: &[String], v: Y) {
    if !matches!(map, Some(Y::Mapping(_))) {
        *map = Some(Y::Mapping(serde_yaml::Mapping::new()));
    }
    if let Some(Y::Mapping(m)) = map {
        for k in keys {
            m.remove(k.as_str());
        }
        m.insert(Y::String(format!("{feature}.{param}")), v);
    }
}

/// Write `v` into `slot` of `e` (in memory).
fn apply(e: &mut RawElement, slot: &Slot, v: Y) -> bool {
    match slot {
        Slot::Feature(at, name) => {
            let Some(list) = e.frontmatter.features.as_mut() else { return false };
            let Some(m) = feature_entry_mut(list, at, name) else { return false };
            let key = if m.contains_key("value") { "value" } else { "default" };
            m.insert(Y::from(key), v);
            true
        }
        Slot::Field(f) => field_set(e, f, v),
        Slot::Tagged { label, key } => e.frontmatter.metadata.as_mut().is_some_and(|l| set_tagged(l, label, key, v)),
        Slot::Binding { feature, param, keys } => {
            set_binding(&mut e.frontmatter.parameter_bindings, feature, param, keys, v.clone());
            if let Some(inh) = e.frontmatter.inherited.as_mut() {
                set_binding(&mut inh.parameter_bindings, feature, param, keys, v);
            }
            true
        }
        Slot::ParamDecl { param } => e.frontmatter.parameters.as_mut().is_some_and(|l| set_param_decl(l, param, v)),
    }
}

/// The holder's file text with `slot` set to `v` (D5's overlay); `None` when the file does not carry the
/// slot as written (an exploded or inherited value).
fn edited_text(file: &str, slot: &Slot, v: &Y) -> Option<String> {
    let content = std::fs::read_to_string(file).ok()?;
    let (Some(yaml), body) = crate::frontmatter::split_frontmatter(&content) else { return None };
    let mut root: Y = serde_yaml::from_str(yaml).ok()?;
    let m = root.as_mapping_mut()?;
    let ok = match slot {
        Slot::Feature(at, name) => m.get_mut("features").and_then(Y::as_sequence_mut).and_then(|l| feature_entry_mut(l, at, name)).map(|f| {
            let key = if f.contains_key("value") { "value" } else { "default" };
            f.insert(Y::from(key), v.clone());
        }),
        Slot::Field(f) => m.contains_key(f.as_str()).then(|| {
            m.insert(Y::from(f.as_str()), v.clone());
        }),
        Slot::Tagged { label, key } => m.get_mut("metadata").and_then(Y::as_sequence_mut).and_then(|l| set_tagged(l, label, key, v.clone()).then_some(())),
        Slot::Binding { feature, param, keys } => {
            let mut b = m.get("parameterBindings").cloned();
            set_binding(&mut b, feature, param, keys, v.clone());
            m.insert(Y::from("parameterBindings"), b.unwrap_or(Y::Null));
            Some(())
        }
        Slot::ParamDecl { param } => m.get_mut("parameters").and_then(Y::as_sequence_mut).and_then(|l| set_param_decl(l, param, v.clone()).then_some(())),
    };
    ok?;
    let yaml = serde_yaml::to_string(&root).ok()?;
    Some(format!("---\n{yaml}---\n{body}"))
}

// ── probes ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct Probe {
    ring: Ring,
    text: String,
    y: Y,
    num: Option<Dec>,
}

fn num_yaml(d: Dec, min_places: u32, yaml_number: bool, suffix: &str) -> (String, Y) {
    let body = d.fmt(min_places);
    let text = format!("{body}{suffix}");
    let y = if yaml_number {
        if !body.contains('.') {
            body.parse::<i64>().map(|i| Y::Number(i.into())).unwrap_or_else(|_| Y::String(text.clone()))
        } else {
            body.parse::<f64>().map(|f| Y::Number(f.into())).unwrap_or_else(|_| Y::String(text.clone()))
        }
    } else {
        Y::String(text.clone())
    };
    (text, y)
}

fn affine_unit(unit: Option<&str>, suffix: &str) -> Option<(f64, f64)> {
    let u = unit.map(|u| u.strip_prefix("SI::").unwrap_or(u).to_string()).filter(|u| !u.is_empty()).unwrap_or_else(|| suffix.trim().to_string());
    let u = match u.as_str() {
        "°C" | "℃" => "degC".to_string(),
        "°F" | "℉" => "degF".to_string(),
        _ => u,
    };
    if u.is_empty() {
        return None;
    }
    crate::expr::unit_affine(&u).filter(|(_, off, _)| *off != 0.0).map(|(s, o, _)| (s, o))
}

/// The probe ladder of a subject, up to `outermost`.
fn ladder(s: &Subject, kind: &VKind, outermost: Ring) -> Vec<Probe> {
    let mut out: Vec<Probe> = Vec::new();
    match kind {
        VKind::Bool(b) => out.push(Probe { ring: Ring::Near, text: (!b).to_string(), y: Y::Bool(!b), num: None }),
        VKind::Enum { others } => {
            for o in others {
                out.push(Probe { ring: Ring::Near, text: o.clone(), y: Y::String(o.clone()), num: None });
            }
        }
        VKind::Num { n, integer, yaml_number } => {
            let v = n.dec;
            let d = n.places;
            let near_places = if *integer { 0 } else { d + 1 };
            let affine = affine_unit(s.unit.as_deref(), &n.suffix);
            let scale = |num: i128, den: i128, places: u32| -> Dec {
                match affine {
                    Some((sc, off)) => {
                        let k = v.f() * sc + off;
                        Dec::from_f64((k * num as f64 / den as f64 - off) / sc, places)
                    }
                    None => v.ratio(num, den, places),
                }
            };
            let mut cand: Vec<(Ring, Dec)> = Vec::new();
            let unit = Dec { m: 1, s: if *integer { 0 } else { d } };
            if v.m == 0 {
                cand.push((Ring::Near, unit));
                cand.push((Ring::Near, unit.neg()));
            } else {
                let mut up = scale(11, 10, near_places);
                let mut down = scale(9, 10, near_places);
                if *integer {
                    let one = Dec { m: 1, s: 0 };
                    let (hi, lo) = if v.m > 0 { (&mut up, &mut down) } else { (&mut down, &mut up) };
                    if hi.eq(v) {
                        *hi = v.add(one);
                    }
                    if lo.eq(v) {
                        *lo = v.add(one.neg());
                    }
                }
                cand.push((Ring::Near, up));
                cand.push((Ring::Near, down));
                cand.push((Ring::Far, scale(2, 1, near_places)));
                cand.push((Ring::Far, scale(1, 2, near_places)));
            }
            if let Some((lo, hi)) = s.range {
                cand.extend(lo.into_iter().chain(hi).map(|b| (Ring::Far, b)));
            }
            cand.push((Ring::Knockout, Dec::zero()));
            let non_negative = s.range.is_some_and(|(lo, _)| lo.is_some_and(|lo| lo.m >= 0));
            if affine.is_none() && !non_negative && v.m != 0 {
                cand.push((Ring::Knockout, v.neg()));
            }
            let mut seen: Vec<Dec> = Vec::new();
            for (ring, mut p) in cand {
                if ring > outermost {
                    continue;
                }
                if let Some((lo, hi)) = s.range {
                    if let Some(lo) = lo.filter(|lo| p.cmp(*lo) == std::cmp::Ordering::Less) {
                        p = lo;
                    } else if let Some(hi) = hi.filter(|hi| p.cmp(*hi) == std::cmp::Ordering::Greater) {
                        p = hi;
                    }
                }
                if p.eq(v) || seen.iter().any(|x| x.eq(p)) {
                    continue;
                }
                seen.push(p);
                let (text, y) = num_yaml(p, 0, *yaml_number, &n.suffix);
                out.push(Probe { ring, text, y, num: Some(p) });
            }
        }
    }
    out
}

// ── lens ─────────────────────────────────────────────────────────────────────

/// The Configuration a lens projects onto.
#[derive(Debug, Clone)]
struct Cfg {
    qname: String,
    label: String,
    sel: crate::projection::Selection,
    full_idx: usize,
}

fn find_config<'a>(elements: &'a [RawElement], arg: &str) -> Option<(usize, &'a RawElement)> {
    elements.iter().enumerate().find(|(_, e)| is(e, ElementType::Configuration) && (e.frontmatter.id.as_deref() == Some(arg) || e.qualified_name == arg))
}

/// A synthetic Configuration with no bindings: its environment is every parameter's fixed value or default.
fn defaults_config() -> RawElement {
    RawElement {
        qualified_name: "__knockout_defaults__".into(),
        file_path: String::new(),
        frontmatter: crate::frontmatter::parse_frontmatter("type: Configuration\n").unwrap_or_default(),
        doc: String::new(),
        parse_issue: None,
        derived: Default::default(),
        derive_findings: Vec::new(),
        locale_docs: Default::default(),
        about_notes: Vec::new(),
        imported: None,
    }
}

// ── outcomes ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Pass,
    Fail,
    Undecided,
}

#[derive(Debug, Clone)]
struct Item {
    kind: DetectorKind,
    element: String,
    state: State,
}

#[derive(Debug, Clone, Default)]
struct Outcomes {
    items: BTreeMap<String, Item>,
    vars: Option<crate::build_config::BuildVars>,
    findings: Option<BTreeSet<(String, String, String)>>,
}

/// One executable subject (D4), built on the unperturbed lens.
struct Exec {
    qname: String,
    hash: Option<String>,
    /// TestCase qualified names, with their id.
    tcs: Vec<(String, String)>,
}

enum Built {
    Machine(crate::ir::Machine),
    Composite(crate::system_run::SystemModel),
    Action(crate::act_ir::ActionProgram),
}

impl Built {
    fn hash(&self) -> &str {
        match self {
            Built::Machine(m) => &m.hash,
            Built::Composite(c) => &c.hash,
            Built::Action(a) => &a.hash,
        }
    }
}

fn build(view: &[RawElement], resolver: &Resolver, qname: &str, model_root: &Path) -> Result<Built, String> {
    let e = resolver.get(view, qname).ok_or_else(|| format!("{qname} is not in the lens"))?;
    if matches!(e.frontmatter.element_type, Some(ElementType::Part | ElementType::PartDef)) {
        crate::system_run::SystemModel::build_in(view, qname, model_root).map(Built::Composite).map_err(|e| e.join("; "))
    } else if matches!(e.frontmatter.element_type, Some(ElementType::ActionDef | ElementType::Action)) {
        crate::act_ir::lower_action(view, qname).map(Built::Action).map_err(|d| d.iter().map(|(c, m)| format!("{c}: {m}")).collect::<Vec<_>>().join("; "))
    } else {
        crate::ir::lower(view, qname).map(Built::Machine).map_err(|d| d.iter().map(|(c, m)| format!("{c}: {m}")).collect::<Vec<_>>().join("; "))
    }
}

/// What a probe must change for D4 to re-run a subject's scenarios: the subject's lowered form and the
/// step lines of its TestCases with their design values substituted (GH #590, REQ-TRS-KNOCKOUT-011). In a
/// Configuration lens the steps' feature-parameter placeholders are already the projected values, so a step
/// that reads a probed parameter makes its subject a reader too (GH #609, REQ-TRS-PHOLD-004). Titles are not
/// hashed: they are never substituted.
fn exec_hash(view: &[RawElement], resolver: &Resolver, built: &Result<Built, String>, tcs: &[(String, String)]) -> Option<String> {
    let b = built.as_ref().ok()?;
    let mut h = blake3::Hasher::new();
    h.update(b.hash().as_bytes());
    for (tq, _) in tcs {
        if let Some(tc) = resolver.get(view, tq) {
            h.update(b"\0");
            h.update(vr::step_lines(&vr::scenario_text(view, resolver, &tc.doc, false).0).as_bytes());
        }
    }
    Some(h.finalize().to_hex().to_string())
}

fn tc_label(tc: &RawElement) -> String {
    tc.frontmatter.id.clone().unwrap_or_else(|| tc.qualified_name.clone())
}

/// Run the scenarios of `tc` on `built`: `(title, status, message)`; `not-run` for plants D4 cannot build.
fn run_tc(view: &[RawElement], built: &Built, tc: &RawElement, plants: Option<&PlantHook<'_>>) -> Vec<(String, &'static str, Option<String>)> {
    use crate::sm_scen::Status;
    let opts = crate::sm_run::Options::default();
    // design values `{{Elem.attr}}` in steps take their (probed) value (GH #590)
    let scenarios = crate::sm_scen::extract_scenarios(&vr::scenario_doc(view, &tc.doc));
    let has_plants = crate::plant_cfg::declares_plants(&tc.frontmatter);
    let factory: Result<Option<PlantFactoryBox>, String> = match (has_plants, built, plants) {
        (false, _, _) => Ok(None),
        (true, Built::Machine(m), Some(hook)) => hook(view, tc, m).and_then(|f| f.ok_or_else(|| "no plants".to_string()).map(Some)),
        (true, _, _) => Err("the scenario uses plants, which this screen cannot instantiate here".into()),
    };
    scenarios
        .iter()
        .map(|sc| {
            let v = match (&factory, built) {
                (Err(why), _) => return (sc.title.clone(), "not-run", Some(why.clone())),
                (Ok(Some(f)), Built::Machine(m)) => crate::sm_scen::run_scenario_with(m, sc, &opts, Some(&**f)),
                (_, Built::Machine(m)) => crate::sm_scen::run_scenario(m, sc, &opts),
                (_, Built::Composite(m)) => crate::system_scen::run_system_scenario(m, sc, &opts),
                (_, Built::Action(p)) => crate::act_scen::run_action_scenario(p, sc, &crate::act_run::ActOptions::default()),
            };
            let st = match v.status {
                Status::Pass => "pass",
                Status::Fail => "fail",
                Status::Error => "error",
            };
            (sc.title.clone(), st, v.message)
        })
        .collect()
}

// ── the engine ───────────────────────────────────────────────────────────────

struct Engine<'r, 'a> {
    req: &'r Request<'a>,
    orig: &'r [RawElement],
    full: Vec<RawElement>,
    /// The projection with placeholders left symbolic (a Configuration lens).
    raw: Option<Vec<RawElement>>,
    /// The substituted projection (a Configuration lens).
    view: Vec<RawElement>,
    cfg: Option<Cfg>,
    margin: f64,
    base: Outcomes,
    execs: Vec<Exec>,
    /// Scenario key → (TestCase qname, label); only those that pass on the unperturbed lens.
    passing: BTreeMap<String, (String, String)>,
    readers: HashMap<String, Vec<usize>>,
    pkg_of_constraint: HashMap<String, String>,
    revalidator: Option<(crate::incremental::Revalidator, crate::config::ValidateConfig)>,
    baseline_failing: Vec<ScenarioNote>,
    not_run: Vec<ScenarioNote>,
}

impl<'r, 'a> Engine<'r, 'a> {
    fn new(orig: &'r [RawElement], req: &'r Request<'a>) -> Result<Self, String> {
        let mut cfg = None;
        let mut raw = None;
        let mut view = Vec::new();
        if let Some(arg) = req.config.as_deref() {
            let Some((i, c)) = find_config(orig, arg) else {
                return Err(format!("'{arg}' is not a Configuration of this model"));
            };
            let sel = crate::variability::canon_selection(&c.frontmatter.feature_selections(), &crate::variability::feature_id_to_qname(orig));
            crate::projection::set_current_config(Some(c.qualified_name.clone()));
            let r = crate::projection::project_raw(orig, &sel);
            let mut v = r.clone();
            crate::placeholders::substitute(&mut v, orig, &sel);
            view = v;
            raw = Some(r);
            cfg = Some(Cfg { qname: c.qualified_name.clone(), label: c.frontmatter.id.clone().unwrap_or_else(|| c.qualified_name.clone()), sel, full_idx: i });
        }
        let mut pkg_of_constraint = HashMap::new();
        for e in orig {
            for c in e.frontmatter.parameter_constraints.iter().flatten() {
                if let Some(id) = c.get("id").and_then(Y::as_str) {
                    pkg_of_constraint.entry(id.to_string()).or_insert_with(|| e.qualified_name.clone());
                }
            }
        }
        let mut eng = Engine {
            req,
            orig,
            full: orig.to_vec(),
            raw,
            view,
            cfg,
            margin: crate::budgets::project_margin(Some(req.model_root)),
            base: Outcomes::default(),
            execs: Vec::new(),
            passing: BTreeMap::new(),
            readers: HashMap::new(),
            pkg_of_constraint,
            revalidator: None,
            baseline_failing: Vec::new(),
            not_run: Vec::new(),
        };
        if req.detectors.findings {
            let mut vc = req.validate_config.clone().unwrap_or_else(|| crate::config::ValidateConfig::with_model_root(req.model_root));
            vc.references.knockout = false;
            eng.revalidator = Some((crate::incremental::Revalidator::new(req.model_root, orig), vc));
        }
        eng.base = eng.outcomes(None);
        if req.detectors.scenarios {
            eng.baseline_scenarios();
        }
        Ok(eng)
    }

    fn lens_label(&self) -> String {
        self.cfg.as_ref().map(|c| c.label.clone()).unwrap_or_else(|| BASE_LENS.into())
    }

    fn view(&self) -> &[RawElement] {
        if self.cfg.is_some() {
            &self.view
        } else {
            &self.full
        }
    }

    /// The elements of the lens with placeholders left symbolic.
    fn lens_raw(&self) -> &[RawElement] {
        self.raw.as_deref().unwrap_or(self.orig)
    }

    /// D1–D3, I2 and D5 on the current (possibly perturbed) state. `overlay` is D5's edited file.
    fn outcomes(&self, overlay: Option<(PathBuf, String)>) -> Outcomes {
        let view = self.view();
        let resolver = Resolver::new(view);
        let mut out = Outcomes::default();
        let d = &self.req.detectors;
        if d.constraints {
            let mut env = crate::constraints::attribute_env(view);
            match &self.cfg {
                Some(c) => {
                    if let Some(ce) = view.iter().find(|e| e.qualified_name == c.qname) {
                        env.extend(crate::constraints::config_env(view, &resolver, ce));
                    }
                }
                None => env.extend(crate::constraints::config_env(view, &resolver, &defaults_config())),
            }
            for r in crate::constraints::check_all(view, &env) {
                let state = match r.status {
                    crate::constraints::Status::Pass => State::Pass,
                    crate::constraints::Status::Fail | crate::constraints::Status::Error => State::Fail,
                    crate::constraints::Status::Unresolved => State::Undecided,
                };
                let owner = r.id.split('#').next().unwrap_or(&r.id);
                let element = resolver
                    .resolve_ref(view, owner)
                    .or_else(|| owner.rsplit_once("::").and_then(|(o, _)| resolver.resolve_ref(view, o)))
                    .map(|e| e.qualified_name.clone())
                    .unwrap_or_else(|| owner.to_string());
                out.items.insert(format!("constraint:{} [{}]", r.id, r.kind), Item { kind: DetectorKind::Constraint, element, state });
            }
        }
        if d.budgets {
            let ev = crate::budgets::evaluate(view, &resolver, self.margin);
            for r in &ev.rows {
                let st = if r.used > r.limit() + 1e-9 { State::Fail } else { State::Pass };
                out.items.insert(format!("budget:{} {}", r.element, r.resource), Item { kind: DetectorKind::Budget, element: r.element.clone(), state: st });
            }
            for r in &ev.cpu {
                let st = if r.utilisation() > r.limit() + 1e-9 { State::Fail } else { State::Pass };
                out.items.insert(format!("budget:{} cpu", r.element), Item { kind: DetectorKind::Budget, element: r.element.clone(), state: st });
            }
            for rb in &ev.requirements {
                for c in &rb.checks {
                    let st = match c.outcome {
                        crate::budgets::Outcome::Pass => State::Pass,
                        crate::budgets::Outcome::Fail => State::Fail,
                        crate::budgets::Outcome::NoData => State::Undecided,
                    };
                    out.items.insert(format!("budget:{} {} {}", rb.requirement, c.element, c.resource), Item { kind: DetectorKind::Budget, element: rb.qualified_name.clone(), state: st });
                }
            }
        }
        if let Some(c) = &self.cfg {
            if d.params {
                for cs in crate::feature_model::constraint_states(&self.full, c.full_idx) {
                    let st = match cs.state {
                        crate::feature_model::Tri::Satisfied => State::Pass,
                        crate::feature_model::Tri::Violated => State::Fail,
                        _ => State::Undecided,
                    };
                    let element = self.pkg_of_constraint.get(&cs.id).cloned().unwrap_or_else(|| cs.id.clone());
                    out.items.insert(format!("parameterConstraint:{}", cs.id), Item { kind: DetectorKind::ParameterConstraint, element, state: st });
                }
            }
            out.vars = crate::build_config::resolve(&self.full, &c.qname).ok().map(|r| r.vars);
        }
        if let Some((rv, vc)) = &self.revalidator {
            let dirty: Vec<(PathBuf, String)> = overlay.into_iter().collect();
            let fs = match &self.cfg {
                Some(c) => rv.projected_findings(self.orig, vc, &dirty, &c.sel),
                None => rv.findings(self.orig, vc, &dirty),
            };
            out.findings = Some(fs.iter().filter(|f| !EXCLUDED_FINDING_CODES.contains(&f.code)).map(|f| (f.code.to_string(), f.file.clone(), mask_numbers(&f.message))).collect());
        }
        out
    }

    /// Build every executable subject and run its scenarios on the unperturbed lens.
    fn baseline_scenarios(&mut self) {
        let view = self.view().to_vec();
        let resolver = Resolver::new(&view);
        let mut by: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for tc in view.iter().filter(|e| is(e, ElementType::TestCase) && e.frontmatter.status.as_deref() == Some("active")) {
            if crate::sm_scen::extract_scenarios(&tc.doc).is_empty() {
                continue;
            }
            if let Some(s) = crate::exec_evidence::executable_subject(&view, &resolver, tc) {
                by.entry(s.qualified_name.clone()).or_default().push((tc.qualified_name.clone(), tc_label(tc)));
            }
        }
        for (qname, tcs) in by {
            let built = build(&view, &resolver, &qname, self.req.model_root);
            for (tq, tid) in &tcs {
                let Some(tc) = resolver.get(&view, tq) else { continue };
                let runs = match &built {
                    Ok(b) => run_tc(&view, b, tc, self.req.plants),
                    Err(why) => crate::sm_scen::extract_scenarios(&tc.doc).iter().map(|sc| (sc.title.clone(), "error", Some(why.clone()))).collect(),
                };
                for (i, (title, st, msg)) in runs.into_iter().enumerate() {
                    let note = ScenarioNote { test_case: tid.clone(), scenario: title.clone(), status: st.into(), message: msg };
                    match st {
                        "pass" => {
                            self.passing.insert(format!("scenario:{tid}#{}", i + 1), (tq.clone(), format!("{tid} / {title}")));
                        }
                        "not-run" => self.not_run.push(note),
                        _ => self.baseline_failing.push(note),
                    }
                }
            }
            let hash = exec_hash(&view, &resolver, &built, &tcs);
            self.execs.push(Exec { qname, hash, tcs });
        }
    }

    /// D4 on the current state for the executable subjects at `idx`: the scenario keys that flipped.
    fn scenario_flips(&self, idx: &[usize]) -> Vec<(String, String)> {
        let view = self.view();
        let resolver = Resolver::new(view);
        let mut out = Vec::new();
        for &i in idx {
            let ex = &self.execs[i];
            let built = build(view, &resolver, &ex.qname, self.req.model_root);
            for (tq, tid) in &ex.tcs {
                let Some(tc) = resolver.get(view, tq) else { continue };
                let runs: Vec<(String, &str, Option<String>)> = match &built {
                    Ok(b) => run_tc(view, b, tc, self.req.plants),
                    Err(why) => crate::sm_scen::extract_scenarios(&tc.doc).iter().map(|sc| (sc.title.clone(), "error", Some(why.clone()))).collect(),
                };
                for (n, (_, st, _)) in runs.iter().enumerate() {
                    let key = format!("scenario:{tid}#{}", n + 1);
                    if self.passing.contains_key(&key) && matches!(*st, "fail" | "error") {
                        out.push((key, tq.clone()));
                    }
                }
            }
        }
        out
    }

    /// The executable subjects whose build changes under the current state (the first probe of a subject).
    fn find_readers(&self) -> Vec<usize> {
        let view = self.view();
        let resolver = Resolver::new(view);
        self.execs
            .iter()
            .enumerate()
            .filter(|(_, ex)| {
                let now = exec_hash(view, &resolver, &build(view, &resolver, &ex.qname, self.req.model_root), &ex.tcs);
                now != ex.hash
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Put `v` into the subject's slot; returns what to restore.
    fn perturb(&mut self, s: &Subject, v: &Y) -> Option<Undo> {
        match &s.slot {
            Slot::Binding { .. } => {
                let c = self.cfg.clone()?;
                let before = self.full[c.full_idx].clone();
                if !apply(&mut self.full[c.full_idx], &s.slot, v.clone()) {
                    return None;
                }
                let mut nv = self.raw.clone()?;
                if let Some(x) = nv.iter_mut().find(|e| e.qualified_name == c.qname) {
                    *x = self.full[c.full_idx].clone();
                }
                crate::projection::set_current_config(Some(c.qname.clone()));
                crate::placeholders::substitute(&mut nv, &self.full, &c.sel);
                let old_view = std::mem::replace(&mut self.view, nv);
                Some(Undo { full: vec![(c.full_idx, before)], view: Some(old_view), view_items: Vec::new() })
            }
            _ => {
                let fi = self.full.iter().position(|e| e.qualified_name == s.holder && e.file_path == s.file)?;
                let before = self.full[fi].clone();
                // An alternative is probed in the holder reduced to it (see [`Engine::enter_alternative`]).
                let full_slot = s.alt.as_ref().map(|(_, sl)| sl).unwrap_or(&s.slot);
                if !apply(&mut self.full[fi], full_slot, v.clone()) {
                    return None;
                }
                let mut view_items = Vec::new();
                if self.cfg.is_some() {
                    if let Some(vi) = self.view.iter().position(|e| e.qualified_name == s.holder && e.file_path == s.file) {
                        view_items.push((vi, self.view[vi].clone()));
                        apply(&mut self.view[vi], s.view_slot.as_ref().unwrap_or(&s.slot), v.clone());
                    }
                }
                Some(Undo { full: vec![(fi, before)], view: None, view_items })
            }
        }
    }

    /// On the base model, put the holder of alternative `s` in its place reduced to that alternative, and take the
    /// unperturbed outcomes there, so D1–D4 read this alternative (a reference to the group resolves to it). `None`
    /// when `s` is not an alternative. Undone by [`Engine::leave_alternative`].
    fn enter_alternative(&mut self, s: &Subject) -> Option<AltSaved> {
        let (reduced, _) = s.alt.as_ref()?;
        let fi = self.full.iter().position(|e| e.qualified_name == s.holder && e.file_path == s.file)?;
        let elem = std::mem::replace(&mut self.full[fi], reduced.clone());
        let base = self.outcomes(None);
        let saved = AltSaved {
            fi,
            elem,
            base: std::mem::replace(&mut self.base, base),
            execs: std::mem::take(&mut self.execs),
            passing: std::mem::take(&mut self.passing),
            baseline_failing: std::mem::take(&mut self.baseline_failing),
            not_run: std::mem::take(&mut self.not_run),
        };
        if self.req.detectors.scenarios {
            self.baseline_scenarios();
        }
        Some(saved)
    }

    fn leave_alternative(&mut self, a: AltSaved) {
        self.full[a.fi] = a.elem;
        self.base = a.base;
        self.execs = a.execs;
        self.passing = a.passing;
        self.baseline_failing = a.baseline_failing;
        self.not_run = a.not_run;
    }

    fn restore(&mut self, u: Undo) {
        for (i, e) in u.full {
            self.full[i] = e;
        }
        if let Some(v) = u.view {
            self.view = v;
        }
        for (i, e) in u.view_items {
            self.view[i] = e;
        }
    }

    /// Judge one probe: the decisive detectors that flipped and the build variables it changed.
    fn judge(&mut self, s: &Subject, p: &Y) -> (Vec<(String, DetectorKind, String)>, Vec<String>) {
        let Some(undo) = self.perturb(s, p) else { return (Vec::new(), Vec::new()) };
        let overlay = if self.revalidator.is_some() { edited_text(&s.file, &s.slot, p).map(|t| (PathBuf::from(&s.file), t)) } else { None };
        let now = self.outcomes(overlay);
        let mut flipped: Vec<(String, DetectorKind, String)> = Vec::new();
        for (k, b) in &self.base.items {
            let Some(n) = now.items.get(k) else { continue };
            if b.state != State::Undecided && n.state != State::Undecided && b.state != n.state {
                flipped.push((k.clone(), b.kind, b.element.clone()));
            }
        }
        if let (Some(b), Some(n)) = (&self.base.findings, &now.findings) {
            for (code, file, msg) in b.symmetric_difference(n) {
                let short: String = msg.chars().take(80).collect();
                let element = self.orig.iter().find(|e| &e.file_path == file).map(|e| e.qualified_name.clone()).unwrap_or_else(|| file.clone());
                flipped.push((format!("finding:{code} {short}"), DetectorKind::Finding, element));
            }
        }
        let mut vars = Vec::new();
        if let (Some(b), Some(n)) = (&self.base.vars, &now.vars) {
            for k in b.keys().chain(n.keys()).collect::<BTreeSet<_>>() {
                if b.get(k) != n.get(k) {
                    vars.push(k.clone());
                }
            }
        }
        if self.req.detectors.scenarios && !self.execs.is_empty() {
            let readers = match self.readers.get(&s.key) {
                Some(r) => r.clone(),
                None => {
                    let r = self.find_readers();
                    self.readers.insert(s.key.clone(), r.clone());
                    r
                }
            };
            if !readers.is_empty() {
                for (k, tq) in self.scenario_flips(&readers) {
                    flipped.push((k, DetectorKind::Scenario, tq));
                }
            }
        }
        self.restore(undo);
        (flipped, vars)
    }
}

/// What [`Engine::enter_alternative`] replaced.
struct AltSaved {
    fi: usize,
    elem: RawElement,
    base: Outcomes,
    execs: Vec<Exec>,
    passing: BTreeMap<String, (String, String)>,
    baseline_failing: Vec<ScenarioNote>,
    not_run: Vec<ScenarioNote>,
}

struct Undo {
    full: Vec<(usize, RawElement)>,
    view: Option<Vec<RawElement>>,
    view_items: Vec<(usize, RawElement)>,
}

/// A finding message with its numbers replaced by `#`, so a finding that quotes the probed value is one
/// detector across probes (`wcet 4 ms exceeds its deadline # ms`).
fn mask_numbers(msg: &str) -> String {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"-?[0-9]+(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?").expect("number regex")).replace_all(msg, "#").into_owned()
}

// ── citations, mentions, copies ─────────────────────────────────────────────

/// Who renders each value as `{{X.y}}`, keyed by [`Subject::ident`].
fn mention_index(elements: &[RawElement], resolver: &Resolver) -> HashMap<(String, String), Vec<Mention>> {
    let children = vr::ChildIndex::new(elements);
    let mut out: HashMap<(String, String), Vec<Mention>> = HashMap::new();
    for e in elements {
        if !e.doc.contains("{{") {
            continue;
        }
        let m = Mention { element: vr::label(e), element_type: type_label(e), status: e.frontmatter.status.clone(), qname: e.qualified_name.clone() };
        let mut keys: BTreeSet<(String, String)> = BTreeSet::new();
        for r in vr::scan(&e.doc) {
            match vr::resolve(elements, resolver, &children, &r) {
                vr::Resolution::Value { attr, .. } => {
                    keys.insert((attr.file.clone(), attr.own_path.clone()));
                }
                // a reference to an alternative group mentions every alternative (GH #601)
                vr::Resolution::Variant { alternatives, .. } => {
                    keys.extend(alternatives.iter().map(|a| (a.file.clone(), a.own_path.clone())));
                }
                _ => {}
            }
        }
        for ph in crate::placeholders::find(&e.doc) {
            if let Some(fd) = resolver.resolve_ref(elements, &ph.feature).filter(|f| is(f, ElementType::FeatureDef)) {
                keys.insert((format!("param:{}", fd.qualified_name), ph.param.clone()));
            }
        }
        for k in keys {
            out.entry(k).or_default().push(m.clone());
        }
    }
    out
}

/// Byte ranges of the fenced `gherkin`/`feature` blocks of a body.
fn gherkin_lines(doc: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut inside = false;
    for (i, line) in doc.lines().enumerate() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            let info = t.trim_start_matches(['`', '~']).trim().to_ascii_lowercase();
            if inside {
                inside = false;
            } else if matches!(info.split_whitespace().next(), Some("gherkin" | "feature" | "cucumber")) {
                inside = true;
            }
            continue;
        }
        if inside {
            out.push(i);
        }
    }
    out
}

fn machine_text(e: &RawElement) -> String {
    serde_yaml::to_string(&e.frontmatter).unwrap_or_default()
}

/// I3: literals equal to `value` in machines and actions, in scenario steps, and in the constraint
/// expressions of the elements `holder` links to.
fn unwired_copies(lens: &[RawElement], resolver: &Resolver, holder: Option<&RawElement>, value: f64) -> Vec<UnwiredCopy> {
    let mut out = Vec::new();
    if vr::is_noise(value) {
        return out;
    }
    let push = |out: &mut Vec<UnwiredCopy>, e: &RawElement, place: &'static str, text: &str, only: Option<&[usize]>| {
        let lines: Vec<&str> = text.lines().collect();
        for lit in vr::scan_literals(text) {
            if !vr::same(lit.value, value) || only.is_some_and(|o| !o.contains(&lit.line)) {
                continue;
            }
            let context = lines.get(lit.line).map(|l| l.trim().chars().take(120).collect()).unwrap_or_default();
            out.push(UnwiredCopy { element: vr::label(e), element_type: type_label(e), place, literal: lit.text.clone(), context });
        }
    };
    for e in lens {
        if holder.is_some_and(|h| std::ptr::eq(h, e)) {
            continue;
        }
        match e.frontmatter.element_type {
            Some(ElementType::StateDef | ElementType::State | ElementType::ActionDef | ElementType::Action) => push(&mut out, e, "machine", &machine_text(e), None),
            Some(ElementType::TestCase) if e.frontmatter.status.as_deref() != Some("retired") => {
                let g = gherkin_lines(&e.doc);
                if !g.is_empty() {
                    push(&mut out, e, "scenario", &e.doc, Some(&g));
                }
            }
            _ => {}
        }
    }
    if let Some(h) = holder {
        for t in vr::linked_targets(lens, resolver, h) {
            let fm = &t.frontmatter;
            let mut exprs: Vec<String> = fm.expression.iter().cloned().collect();
            for c in fm.requires.iter().flatten().chain(fm.assume.iter().flatten()) {
                if let Some(s) = c.as_str() {
                    exprs.push(s.to_string());
                } else if let Some(s) = c.get("expression").and_then(Y::as_str) {
                    exprs.push(s.to_string());
                }
            }
            if !exprs.is_empty() {
                push(&mut out, t, "constraint", &exprs.join("\n"), None);
            }
        }
    }
    out
}

// ── subjects of a lens ───────────────────────────────────────────────────────

/// A subject argument as resolved against the model.
#[derive(Debug, Clone)]
pub enum Named {
    /// `alt`: the alternative named by a `[when <condition>]` / `[ungated]` suffix (GH #601), its text inside the
    /// brackets.
    Design { holder: String, path: String, alt: Option<String> },
    Param { feature: String, param: String },
}

/// How an alternative of a group is told apart in its subject key: `when <condition>`, or `ungated` (GH #601,
/// owner decision 8: `Elem.attr[when <condition>]`).
fn alt_tag(a: &vr::Attr) -> String {
    match &a.when {
        Some(w) => format!("when {w}"),
        None => "ungated".into(),
    }
}

/// Resolve `<Elem>.<attr>` / `<Feature>.<param>` like `refs` does; the error lists candidates. A design value of an
/// alternative group may name one alternative by the suffix its subject key carries: `Inverter.maxV[when Features::Grid::US]`.
pub fn resolve_arg(elements: &[RawElement], resolver: &Resolver, arg: &str) -> Result<Named, String> {
    let arg = arg.trim().trim_start_matches("{{").trim_end_matches("}}").trim();
    let (arg, alt) = match arg.strip_suffix(']').and_then(|a| a.rsplit_once('[')) {
        Some((a, tag)) if tag.starts_with("when ") || tag == "ungated" => (a.trim(), Some(tag.trim().to_string())),
        _ => (arg, None),
    };
    let Some((elem, path)) = arg.split_once('.') else {
        return Err(format!("'{arg}' is not <Elem>.<attr> or <Feature>.<param>"));
    };
    match vr::resolve_element(elements, resolver, elem) {
        vr::ElemMatch::Found(t) if is(t, ElementType::FeatureDef) => {
            let declared = t.frontmatter.parameters.iter().flatten().any(|p| p.get("name").and_then(Y::as_str) == Some(path));
            if !declared {
                let names: Vec<&str> = t.frontmatter.parameters.iter().flatten().filter_map(|p| p.get("name").and_then(Y::as_str)).collect();
                return Err(format!("feature {} declares no parameter '{path}' (it has: {})", t.qualified_name, if names.is_empty() { "none".into() } else { names.join(", ") }));
            }
            Ok(Named::Param { feature: t.qualified_name.clone(), param: path.to_string() })
        }
        vr::ElemMatch::Found(t) => {
            let children = vr::ChildIndex::new(elements);
            let attrs = vr::attributes_of(elements, resolver, &children, t);
            if let Some(tag) = &alt {
                let alts = vr::alternatives(&attrs, path);
                if !alts.iter().any(|a| alt_tag(a) == *tag) {
                    let have: Vec<String> = alts.iter().map(|a| format!("{}.{path}[{}]", vr::label(t), alt_tag(a))).collect();
                    return Err(if have.is_empty() {
                        format!("{}.{path} is not an alternative group, so it takes no [{tag}] suffix", vr::label(t))
                    } else {
                        format!("{}.{path} has no alternative [{tag}] (it has: {})", vr::label(t), have.join(", "))
                    });
                }
            }
            match vr::lookup(&attrs, path) {
                Some(a) => Ok(Named::Design { holder: t.qualified_name.clone(), path: a.path.clone(), alt }),
                None => Err(format!("{} has no attribute `{path}` — attributes with a value: {}", vr::label(t), vr::available(&attrs).join(", "))),
            }
        }
        vr::ElemMatch::Ambiguous(c) => Err(vr::ambiguous_message(elem, &c)),
        vr::ElemMatch::None => Err(format!("element `{elem}` does not resolve (by stable id, qualified name or basic name)")),
    }
}

fn under(e_qname: &str, pkg: Option<&str>) -> bool {
    match pkg {
        None => true,
        Some(p) => e_qname == p || e_qname.starts_with(&format!("{p}::")),
    }
}

/// Where a lens's entries are in the model as written: a Configuration lens drops the entries gated out.
struct LensCtx<'m> {
    /// The model as written.
    full: &'m [RawElement],
    /// `Some` for a Configuration lens.
    map: Option<crate::projection::EntryMap>,
}

/// Build the design-value subject of `attr` held by `owner` (raw lens elements). `alts` are the members of the
/// alternative group `attr` belongs to, on the base model (empty otherwise, or under a Configuration).
fn design_subject(lens: &[RawElement], resolver: &Resolver, owner: &RawElement, attr: &vr::Attr, ctx: &LensCtx<'_>, alts: &[vr::Attr]) -> Subject {
    let mut key = format!("{}.{}", vr::label(owner), attr.path);
    if !alts.is_empty() {
        key.push_str(&format!("[{}]", alt_tag(attr)));
    }
    // the element whose file holds the value
    let holder = if attr.kind == vr::AttrKind::AttributeElement { lens.iter().find(|e| e.file_path == attr.file).unwrap_or(owner) } else { owner };
    let mut view_slot = None;
    let mut alt = None;
    let (slot, type_ref, range, enum_lits) = match attr.kind {
        vr::AttrKind::Feature => {
            let leaf = attr.own_path.rsplit('.').next().unwrap_or(&attr.own_path).to_string();
            let entry = holder.frontmatter.features.as_deref().and_then(|l| feature_entry(l, &attr.pos, &leaf));
            let ty = entry.and_then(|m| m.get("typedBy").or_else(|| m.get("type"))).and_then(Y::as_str).map(str::to_string);
            let range = entry.and_then(|m| m.get("range")).and_then(Y::as_str).and_then(parse_range);
            let lits = ty.as_deref().and_then(|t| enum_literals(lens, resolver, t));
            let here = Slot::Feature(attr.pos.clone(), leaf.clone());
            // Under a Configuration the lens entry has its projected position; the file (and the model as written,
            // which D5 re-reads) has the entry at its written position (REQ-TRS-VARVAL-007 #slot).
            let slot = match (&ctx.map, ctx.full.iter().find(|e| e.qualified_name == holder.qualified_name && e.file_path == holder.file_path)) {
                (Some(map), Some(written)) => match map.retained_feature_paths(written).into_iter().find(|(_, p)| *p == attr.pos) {
                    Some((at, _)) => {
                        view_slot = Some(here);
                        Slot::Feature(at, leaf)
                    }
                    None => here,
                },
                _ => {
                    // An alternative on the base model: probed in its holder reduced to it (REQ-TRS-VARVAL-007 #alternatives).
                    if !alts.is_empty() {
                        let others: Vec<Vec<usize>> = alts.iter().filter(|a| a.pos != attr.pos).map(|a| a.pos.clone()).collect();
                        let mut reduced = holder.clone();
                        if let Some(l) = reduced.frontmatter.features.as_mut() {
                            remove_feature_entries(l, &others);
                        }
                        let mut at = attr.pos.clone();
                        if let Some((last, parent)) = attr.pos.split_last() {
                            let before = others.iter().filter(|o| o.split_last().is_some_and(|(ol, op)| op == parent && ol < last)).count();
                            if let Some(x) = at.last_mut() {
                                *x -= before;
                            }
                        }
                        alt = Some((reduced, Slot::Feature(at, leaf)));
                    }
                    here
                }
            };
            (slot, ty, range, lits)
        }
        vr::AttrKind::AttributeElement | vr::AttrKind::Field => {
            let ty = holder.frontmatter.typed_by.as_ref().and_then(Y::as_str).map(str::to_string);
            let lits = ty.as_deref().and_then(|t| enum_literals(lens, resolver, t));
            (Slot::Field(attr.own_path.clone()), ty, None, lits)
        }
        vr::AttrKind::Tagged => {
            let (label, k) = attr.own_path.split_once('.').unwrap_or((attr.own_path.as_str(), ""));
            (Slot::Tagged { label: label.to_string(), key: k.to_string() }, None, None, None)
        }
    };
    let yv = slot_yaml(holder, view_slot.as_ref().unwrap_or(&slot));
    let mut vkind = classify(attr.value.as_deref(), matches!(yv, Some(Y::Number(_))), type_ref.as_deref(), enum_lits);
    if vkind.is_ok() && yv.is_none() {
        vkind = Err(match attr.kind {
            vr::AttrKind::Tagged => "a tagged value the element does not write (a default or a derived application)".into(),
            _ => "the value is not written in the holder's file".into(),
        });
    }
    Subject {
        key,
        kind: "designValue",
        holder: holder.qualified_name.clone(),
        shown: vr::label(owner),
        file: attr.file.clone(),
        value: attr.value.clone(),
        unit: attr.unit.clone(),
        slot,
        vkind,
        range,
        ident: (attr.file.clone(), attr.own_path.clone()),
        members: vec![owner.qualified_name.clone(), holder.qualified_name.clone()],
        view_slot,
        alt,
        bound: attr.bound.as_deref().map(|b| b.trim_start_matches('{').trim_end_matches('}').trim().to_string()),
    }
}

/// Build the subject of feature parameter `param` of `fd` in the lens (`None` when derived or bound to another).
fn param_subject(full: &[RawElement], resolver: &Resolver, fd: &RawElement, param: &str, cfg: Option<&Cfg>) -> Option<Subject> {
    let decl = fd.frontmatter.parameters.iter().flatten().filter_map(Y::as_mapping).find(|m| m.get("name").and_then(Y::as_str) == Some(param))?;
    if crate::drives::takes_value_elsewhere(&crate::drives::DriveGraph::new(full), &fd.qualified_name, param, decl) {
        return None;
    }
    let key = format!("{}.{param}", fd.qualified_name);
    let ty = decl.get("type").or_else(|| decl.get("typedBy")).and_then(Y::as_str).map(str::to_string);
    let unit = decl.get("unit").and_then(yscalar);
    let range = decl.get("range").and_then(Y::as_str).and_then(parse_range);
    let enum_lits = decl.get("enumValues").and_then(Y::as_sequence).map(|l| l.iter().filter_map(yscalar).collect::<Vec<_>>()).filter(|l| !l.is_empty());
    let (holder, file, slot, yv, value, mut members) = match cfg {
        Some(c) => {
            let ce = &full[c.full_idx];
            let mut keys = Vec::new();
            let mut bound: Option<Y> = None;
            if let Some(Y::Mapping(m)) = ce.frontmatter.effective_parameter_bindings() {
                for (k, v) in m {
                    let Some(k) = k.as_str() else { continue };
                    let Some((f, p)) = k.rsplit_once('.') else { continue };
                    if p == param && resolver.resolve_ref(full, f).map(|x| x.qualified_name.as_str()) == Some(fd.qualified_name.as_str()) {
                        keys.push(k.to_string());
                        bound = Some(v.clone());
                    }
                }
            }
            let value = crate::placeholders::value_in_config(full, resolver, ce, &fd.qualified_name, param);
            let yv = bound.or_else(|| decl.get("value").cloned()).or_else(|| decl.get("default").cloned());
            (ce.qualified_name.clone(), ce.file_path.clone(), Slot::Binding { feature: fd.qualified_name.clone(), param: param.to_string(), keys }, yv, value, vec![ce.qualified_name.clone()])
        }
        None => {
            let yv = decl.get("value").or_else(|| decl.get("default")).cloned();
            (fd.qualified_name.clone(), fd.file_path.clone(), Slot::ParamDecl { param: param.to_string() }, yv.clone(), yv.as_ref().and_then(yscalar), Vec::new())
        }
    };
    members.push(fd.qualified_name.clone());
    let vkind = classify(value.as_deref(), matches!(yv, Some(Y::Number(_))), ty.as_deref(), enum_lits);
    Some(Subject {
        key,
        kind: "featureParameter",
        holder,
        shown: fd.qualified_name.clone(),
        file,
        value,
        unit,
        slot,
        vkind,
        range,
        ident: (format!("param:{}", fd.qualified_name), param.to_string()),
        members,
        view_slot: None,
        alt: None,
        bound: None,
    })
}

/// Every design value of `e` (deduplicated by slot in `seen`). On the base model each member of an alternative
/// group is its own subject (GH #601); a plain duplicate (`W252`) is screened once, at its first entry, as before.
fn design_subjects_of(lens: &[RawElement], resolver: &Resolver, children: &vr::ChildIndex<'_>, e: &RawElement, seen: &mut BTreeSet<(String, String, Vec<usize>)>, ctx: &LensCtx<'_>) -> Vec<(vr::Attr, Subject)> {
    let mut out = Vec::new();
    let attrs = vr::attributes_of(lens, resolver, children, e);
    for a in &attrs {
        let alts: Vec<vr::Attr> = if ctx.map.is_none() && a.kind == vr::AttrKind::Feature { vr::alternatives(&attrs, &a.path).into_iter().cloned().collect() } else { Vec::new() };
        let at = if alts.is_empty() { Vec::new() } else { a.pos.clone() };
        if !seen.insert((a.file.clone(), a.own_path.clone(), at)) {
            continue;
        }
        let s = design_subject(lens, resolver, e, a, ctx, &alts);
        out.push((a.clone(), s));
    }
    out
}

// ── screening ────────────────────────────────────────────────────────────────

fn not_screened(s: &Subject, reason: String, counted: bool) -> SubjectReport {
    SubjectReport {
        subject: s.key.clone(),
        kind: s.kind,
        holder: s.shown.clone(),
        file: s.file.clone(),
        value: s.value.clone(),
        unit: s.unit.clone(),
        grade: Grade::NotScreened,
        reason: Some(reason),
        counted,
        probes: Vec::new(),
        detectors: Vec::new(),
        indicators: Indicators::default(),
        bracket: Bracket::default(),
        members: s.members.clone(),
    }
}

/// Screen one lens.
pub fn screen(full: &[RawElement], req: &Request<'_>) -> Result<Report, String> {
    let resolver_full = Resolver::new(full);
    // Explicit subjects are resolved before anything heavy, so a usage error is cheap.
    let named: Vec<Named> = req.subjects.iter().map(|a| resolve_arg(full, &resolver_full, a)).collect::<Result<_, _>>()?;
    let mut eng = Engine::new(full, req)?;
    let lens_label = eng.lens_label();
    let lens: Vec<RawElement> = eng.lens_raw().to_vec();
    let resolver = Resolver::new(&lens);
    let children = vr::ChildIndex::new(&lens);
    let mentions = mention_index(&lens, &resolver);
    let cfg = eng.cfg.clone();
    let in_lens = |q: &str| lens.iter().any(|e| e.qualified_name == q);
    let ctx = LensCtx { full, map: cfg.as_ref().map(|c| crate::projection::EntryMap::new(full, &c.sel)) };

    // the subjects, with whether each was named and whether its holder is in the lens
    let mut subjects: Vec<(Subject, bool, Option<String>)> = Vec::new();
    let mut no_value = 0usize;
    if named.is_empty() {
        let mut seen = BTreeSet::new();
        let ordered = lens.iter().filter(|e| !matches!(e.frontmatter.element_type, Some(ElementType::Attribute | ElementType::AttributeDef))).chain(lens.iter().filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::Attribute | ElementType::AttributeDef))));
        for e in ordered {
            if matches!(e.frontmatter.element_type, Some(ElementType::FeatureDef | ElementType::Configuration)) || is_draft(e) || !under(&e.qualified_name, req.under.as_deref()) {
                continue;
            }
            for (a, s) in design_subjects_of(&lens, &resolver, &children, e, &mut seen, &ctx) {
                if a.value.is_none() {
                    no_value += 1;
                    continue;
                }
                subjects.push((s, false, None));
            }
        }
        let selected = |fq: &str| cfg.as_ref().is_none_or(|c| c.sel.get(fq).copied().unwrap_or(false));
        for fd in full.iter().filter(|e| is(e, ElementType::FeatureDef) && !is_draft(e) && under(&e.qualified_name, req.under.as_deref()) && selected(&e.qualified_name)) {
            for p in fd.frontmatter.parameters.iter().flatten().filter_map(|p| p.get("name").and_then(Y::as_str)) {
                if let Some(s) = param_subject(full, &resolver_full, fd, p, cfg.as_ref()) {
                    subjects.push((s, false, None));
                }
            }
        }
    } else {
        for n in &named {
            match n {
                Named::Design { holder, path, alt } => {
                    let Some(owner) = resolver_full.get(full, holder) else { continue };
                    let lens_owner = lens.iter().find(|e| e.qualified_name == owner.qualified_name);
                    let (els, res): (&[RawElement], &Resolver) = if lens_owner.is_some() { (&lens, &resolver) } else { (full, &resolver_full) };
                    let base = lens_owner.unwrap_or(owner);
                    let ch = vr::ChildIndex::new(els);
                    let attrs = vr::attributes_of(els, res, &ch, base);
                    let inactive = (!in_lens(&owner.qualified_name)).then(|| format!("inactive in {lens_label}"));
                    // On the base model, each alternative of a group (or the one named by its suffix) is a subject.
                    let alts: Vec<vr::Attr> = if ctx.map.is_none() { vr::alternatives(&attrs, path).into_iter().cloned().collect() } else { Vec::new() };
                    if !alts.is_empty() {
                        for a in alts.iter().filter(|a| alt.as_deref().is_none_or(|t| alt_tag(a) == t)) {
                            subjects.push((design_subject(els, res, base, a, &ctx, &alts), true, inactive.clone()));
                        }
                        continue;
                    }
                    let Some(a) = vr::lookup(&attrs, path).cloned() else { continue };
                    let s = design_subject(els, res, base, &a, &ctx, &[]);
                    // Under a Configuration an alternative named by its suffix is in the lens only if it is the one kept.
                    let inactive = inactive.or_else(|| {
                        alt.as_ref().filter(|t| a.when.is_some() && alt_tag(&a) != **t).map(|t| format!("inactive in {lens_label} (the alternative [{t}] is not this product's)"))
                    });
                    subjects.push((s, true, inactive));
                }
                Named::Param { feature, param } => {
                    let Some(fd) = resolver_full.get(full, feature) else { continue };
                    match param_subject(full, &resolver_full, fd, param, cfg.as_ref()) {
                        Some(s) => {
                            let inactive = cfg.as_ref().filter(|c| !c.sel.get(feature).copied().unwrap_or(false)).map(|c| format!("inactive in {} (the feature is not selected)", c.label));
                            subjects.push((s, true, inactive));
                        }
                        None => {
                            return Err(format!("{feature}.{param} is derived (derivedFrom:) or driven by another parameter (drives:, or a deprecated bindTo:): it is recomputed from its source, so it is not a knockout subject"));
                        }
                    }
                }
            }
        }
    }

    let mut reports = Vec::new();
    let mut truncated = false;
    for (n, (s, _named, inactive)) in subjects.into_iter().enumerate() {
        let counted = s.kind == "featureParameter" || mentions.contains_key(&s.ident);
        let mut ms: Vec<Mention> = mentions.get(&s.ident).cloned().unwrap_or_default();
        ms.sort_by(|a, b| a.element.cmp(&b.element));
        ms.dedup_by(|a, b| a.qname == b.qname);
        if let Some(why) = inactive {
            reports.push(not_screened(&s, why, counted));
            continue;
        }
        // A value bound to a feature parameter is the parameter's: that subject is probed (REQ-TRS-VARVAL-007 #bound).
        if let Some(b) = &s.bound {
            let mut r = not_screened(&s, format!("bound to {b}: screen that parameter (its subject is `{b}`)"), counted);
            r.indicators.mentions = ms;
            reports.push(r);
            continue;
        }
        let over_cap = req.max_subjects.is_some_and(|m| n >= m);
        let late = req.deadline.is_some_and(|d| Instant::now() >= d);
        if over_cap || late {
            truncated = true;
            let why = if over_cap { "beyond the subject cap" } else { "the time budget ran out" };
            reports.push(not_screened(&s, why.into(), counted));
            continue;
        }
        let kind = match &s.vkind {
            Ok(k) => k.clone(),
            Err(why) => {
                let mut r = not_screened(&s, why.clone(), counted);
                r.indicators.mentions = ms;
                reports.push(r);
                continue;
            }
        };
        let saved = eng.enter_alternative(&s);
        reports.push(screen_subject(&mut eng, &lens, &resolver, &s, &kind, counted, ms));
        if let Some(a) = saved {
            eng.leave_alternative(a);
        }
    }
    reports.sort_by(|a, b| (a.grade.survivor() as u8 ^ 1, a.grade, &a.subject).cmp(&(b.grade.survivor() as u8 ^ 1, b.grade, &b.subject)));
    let (score, counted, verified) = score_of(reports.iter().map(|r| (r.counted, r.grade)), req.near_only);
    let unresolved_checks = eng.base.items.iter().filter(|(_, i)| i.kind == DetectorKind::Constraint && i.state == State::Undecided).map(|(k, _)| k.trim_start_matches("constraint:").to_string()).collect();
    Ok(Report {
        lens: lens_label,
        subjects: reports,
        baseline_failing: std::mem::take(&mut eng.baseline_failing),
        not_run: std::mem::take(&mut eng.not_run),
        unresolved_checks,
        excluded_codes: req.detectors.findings.then(|| EXCLUDED_FINDING_CODES.to_vec()),
        no_value,
        truncated,
        score,
        counted,
        verified,
    })
}

fn screen_subject(eng: &mut Engine<'_, '_>, lens: &[RawElement], resolver: &Resolver, s: &Subject, kind: &VKind, counted: bool, mentions: Vec<Mention>) -> SubjectReport {
    let probes = ladder(s, kind, eng.req.rings);
    let mut prs: Vec<ProbeReport> = Vec::new();
    let mut hits: BTreeMap<String, DetectorHit> = BTreeMap::new();
    let mut members: BTreeSet<String> = s.members.iter().cloned().collect();
    let mut exported_vars: BTreeSet<String> = BTreeSet::new();
    let v = match kind {
        VKind::Num { n, .. } => Some(n.dec),
        _ => None,
    };
    for p in &probes {
        let (flipped, vars) = eng.judge(s, &p.y);
        for (k, kind_, element) in &flipped {
            members.insert(element.clone());
            let h = hits.entry(k.clone()).or_insert_with(|| DetectorHit { kind: *kind_, id: k.split_once(':').map(|x| x.1).unwrap_or(k).to_string(), element: element.clone(), up: None, down: None, other: None });
            match (p.num, v) {
                (Some(pn), Some(vv)) => {
                    let dist = |x: &str| parse_num(x).map(|n| (n.dec.f() - vv.f()).abs()).unwrap_or(f64::INFINITY);
                    let d = (pn.f() - vv.f()).abs();
                    let slot = if pn.cmp(vv) == std::cmp::Ordering::Greater { &mut h.up } else { &mut h.down };
                    if slot.as_deref().is_none_or(|x| d < dist(x)) {
                        *slot = Some(p.text.clone());
                    }
                }
                _ => {
                    h.other.get_or_insert_with(|| p.text.clone());
                }
            }
        }
        exported_vars.extend(vars.iter().cloned());
        prs.push(ProbeReport { ring: p.ring, value: p.text.clone(), noticed_by: flipped.iter().map(|(k, _, _)| k.clone()).collect(), exported: !vars.is_empty(), num: p.num.map(|d| d.f()) });
    }
    for r in eng.readers.get(&s.key).into_iter().flatten() {
        let ex = &eng.execs[*r];
        members.insert(ex.qname.clone());
        members.extend(ex.tcs.iter().map(|(q, _)| q.clone()));
    }
    // the bracket on each side
    let mut bracket = Bracket::default();
    if let (Some(vv), VKind::Num { n, integer, yaml_number }) = (v, kind) {
        for up in [true, false] {
            let mut side: Vec<&ProbeReport> = prs.iter().filter(|p| p.num.is_some_and(|x| if up { x > vv.f() } else { x < vv.f() })).collect();
            side.sort_by(|a, b| (a.num.unwrap_or(0.0) - vv.f()).abs().partial_cmp(&(b.num.unwrap_or(0.0) - vv.f()).abs()).unwrap_or(std::cmp::Ordering::Equal));
            let mut sd = Side::default();
            for p in side {
                if p.noticed_by.is_empty() {
                    sd.survived = Some(p.value.clone());
                } else {
                    sd.killed = Some(p.value.clone());
                    break;
                }
            }
            if eng.req.slack {
                if let Some(k) = sd.killed.as_deref().and_then(parse_num) {
                    let lo0 = sd.survived.as_deref().and_then(parse_num).map(|x| x.dec).unwrap_or(vv);
                    let places = if *integer { 0 } else { n.places };
                    let step = Dec { m: 1, s: places };
                    let (mut lo, mut hi) = (lo0, k.dec);
                    let mut runs = 0;
                    while runs < MAX_BISECT {
                        let gap = (hi.f() - lo.f()).abs();
                        if gap <= step.f() + 1e-12 {
                            break;
                        }
                        let mid = Dec::from_f64((lo.f() + hi.f()) / 2.0, places);
                        if mid.eq(lo) || mid.eq(hi) {
                            break;
                        }
                        let (_, y) = num_yaml(mid, 0, *yaml_number, &n.suffix);
                        let (fl, _) = eng.judge(s, &y);
                        runs += 1;
                        if fl.is_empty() {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    sd.flip = Some(num_yaml(hi, 0, false, &n.suffix).0);
                    sd.bisections = Some(runs);
                }
            }
            if up {
                bracket.up = sd;
            } else {
                bracket.down = sd;
            }
        }
    }
    // indicators
    let holder_elem = lens.iter().find(|e| e.qualified_name == s.shown || vr::label(e) == s.shown);
    let copies = match (v, s.kind) {
        (Some(vv), "designValue") => unwired_copies(lens, resolver, holder_elem, vv.f()),
        (Some(vv), _) => unwired_copies(lens, resolver, None, vv.f()),
        _ => Vec::new(),
    };
    let near = prs.iter().any(|p| p.ring == Ring::Near && !p.noticed_by.is_empty());
    let any = prs.iter().any(|p| !p.noticed_by.is_empty());
    let grade = if near {
        Grade::Killed
    } else if any {
        Grade::Loose
    } else if !exported_vars.is_empty() {
        Grade::Exported
    } else if mentions.iter().any(Mention::is_claim) {
        Grade::MentionedOnly
    } else {
        Grade::Unnoticed
    };
    let mut detectors: Vec<DetectorHit> = hits.into_values().collect();
    detectors.sort_by(|a, b| (a.kind, &a.id).cmp(&(b.kind, &b.id)));
    SubjectReport {
        subject: s.key.clone(),
        kind: s.kind,
        holder: s.shown.clone(),
        file: s.file.clone(),
        value: s.value.clone(),
        unit: s.unit.clone(),
        grade,
        reason: None,
        counted,
        probes: prs,
        detectors,
        indicators: Indicators { mentions, exported: !exported_vars.is_empty(), exported_vars: exported_vars.into_iter().collect(), copies },
        bracket,
        members: members.into_iter().collect(),
    }
}

/// `--all-configs`: one report per Configuration that is a product, and the staged ones skipped.
pub struct AllConfigs {
    pub reports: Vec<Report>,
    /// Staged Configurations with open features (`REQ-TRS-BT-031`).
    pub skipped: Vec<String>,
}

impl AllConfigs {
    /// Each subject's worst grade over the Configurations that contain it (not-screened ones aside, unless
    /// that is all it has), and whether it is counted.
    pub fn overall(&self) -> BTreeMap<String, (Grade, bool)> {
        let mut out: BTreeMap<String, (Grade, bool)> = BTreeMap::new();
        for r in &self.reports {
            for s in &r.subjects {
                if s.grade == Grade::NotScreened && s.reason.as_deref().is_some_and(|x| x.starts_with("inactive")) {
                    continue;
                }
                let e = out.entry(s.subject.clone()).or_insert((s.grade, s.counted));
                e.0 = match (e.0, s.grade) {
                    (Grade::NotScreened, g) | (g, Grade::NotScreened) => g,
                    (a, b) => a.max(b),
                };
                e.1 |= s.counted;
            }
        }
        out
    }

    pub fn score(&self, near_only: bool) -> (f64, usize, usize) {
        score_of(self.overall().into_values().map(|(g, c)| (c, g)), near_only)
    }
}

/// Screen every Configuration of the model.
pub fn screen_all_configs(full: &[RawElement], req: &Request<'_>) -> Result<AllConfigs, String> {
    let mut reports = Vec::new();
    let mut skipped = Vec::new();
    let mut cfgs: Vec<(usize, &RawElement)> = full.iter().enumerate().filter(|(_, e)| is(e, ElementType::Configuration)).collect();
    cfgs.sort_by_key(|(_, e)| vr::label(e));
    for (i, c) in cfgs {
        let label = vr::label(c);
        if !crate::staging::open_features(full, i).is_empty() {
            skipped.push(label);
            continue;
        }
        let r = Request {
            model_root: req.model_root,
            config: Some(label),
            subjects: req.subjects.clone(),
            under: req.under.clone(),
            detectors: req.detectors,
            rings: req.rings,
            slack: req.slack,
            near_only: req.near_only,
            max_subjects: req.max_subjects,
            deadline: req.deadline,
            plants: req.plants,
            validate_config: req.validate_config.clone(),
        };
        reports.push(screen(full, &r)?);
    }
    crate::projection::set_current_config(None);
    Ok(AllConfigs { reports, skipped })
}

// ── the record ───────────────────────────────────────────────────────────────

/// One recorded grade (`knockout --record`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KnockoutRecord {
    pub subject: String,
    pub lens: String,
    pub grade: Grade,
    /// A near-ring probe was noticed.
    #[serde(default)]
    pub near: bool,
    #[serde(default)]
    pub detectors: Vec<DetectorKind>,
    /// Qualified names the hash rests on.
    pub members: Vec<String>,
    pub hash: String,
    pub recorded_at_unix: u64,
}

/// Every record, by subject, newest first.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Records(pub BTreeMap<String, Vec<KnockoutRecord>>);

/// The record's path.
pub fn sidecar(model_root: &Path) -> PathBuf {
    model_root.join(".syscribe").join("knockout.json")
}

/// BLAKE3 over the sorted `(member, projection hash)` pairs; a missing member hashes as `absent`.
pub fn members_hash(elements: &[RawElement], members: &[String]) -> String {
    let resolver = Resolver::new(elements);
    let mut pairs: Vec<(String, String)> = members
        .iter()
        .map(|m| (m.clone(), resolver.get(elements, m).map(crate::suspect::projection_hash).unwrap_or_else(|| "absent".into())))
        .collect();
    pairs.sort();
    pairs.dedup();
    let mut h = blake3::Hasher::new();
    for (m, x) in pairs {
        h.update(m.as_bytes());
        h.update(b"=");
        h.update(x.as_bytes());
        h.update(b"\n");
    }
    format!("blake3:{}", h.finalize().to_hex())
}

/// Load the record: a missing file is no records; one that cannot be read or parsed is an error.
pub fn load(model_root: &Path) -> Result<Records, String> {
    let path = sidecar(model_root);
    match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Records::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{}: {e}", path.display())),
    }
}

impl Records {
    /// The newest record of `subject` in `lens` whose members still hash to it.
    pub fn fresh(&self, elements: &[RawElement], subject: &str, lens: &str) -> Option<&KnockoutRecord> {
        self.0.get(subject)?.iter().filter(|r| r.lens == lens).find(|r| members_hash(elements, &r.members) == r.hash)
    }
}

/// Record the graded subjects of `reports` (not-screened ones are skipped). Refuses (`InvalidData`) to
/// overwrite a file it cannot read.
pub fn record(model_root: &Path, elements: &[RawElement], reports: &[Report]) -> std::io::Result<(PathBuf, usize)> {
    let mut all = load(model_root).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, format!("the recorded knockout grades cannot be read, so nothing was recorded (fix or remove the file): {e}")))?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut n = 0;
    for rep in reports {
        for s in rep.subjects.iter().filter(|s| s.grade != Grade::NotScreened) {
            let rec = KnockoutRecord {
                subject: s.subject.clone(),
                lens: rep.lens.clone(),
                grade: s.grade,
                near: s.near_noticed(),
                detectors: s.kinds(),
                members: s.members.clone(),
                hash: members_hash(elements, &s.members),
                recorded_at_unix: now,
            };
            let list = all.0.entry(s.subject.clone()).or_default();
            list.retain(|x| !(x.lens == rec.lens && x.hash == rec.hash));
            list.insert(0, rec);
            list.truncate(RECORD_KEEP);
            n += 1;
        }
    }
    let path = sidecar(model_root);
    if let Some(dir) = path.parent() {
        crate::fsio::create_dir_all(dir)?;
    }
    crate::fsio::write_atomic(&path, serde_json::to_string_pretty(&all).expect("serialises"))?;
    Ok((path, n))
}

// ── validate: W333 ───────────────────────────────────────────────────────────

/// The subject keys a body cites: `{{X.y}}` design values (as `label.path`) and feature parameters.
pub fn cited_keys(elements: &[RawElement], resolver: &Resolver, e: &RawElement) -> Vec<String> {
    let children = vr::ChildIndex::new(elements);
    let mut out: Vec<String> = Vec::new();
    for r in vr::scan(&e.doc) {
        if let vr::Resolution::Value { elem, attr } = vr::resolve(elements, resolver, &children, &r) {
            let k = format!("{}.{}", vr::label(elem), attr.path);
            if !out.contains(&k) {
                out.push(k);
            }
        }
    }
    for ph in crate::placeholders::find(&e.doc) {
        if let Some(fd) = resolver.resolve_ref(elements, &ph.feature).filter(|f| is(f, ElementType::FeatureDef)) {
            let k = format!("{}.{}", fd.qualified_name, ph.param);
            if !out.contains(&k) {
                out.push(k);
            }
        }
    }
    out
}

/// A grade as the readers show it: the cheap checks merged with a fresh record.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GradeLine {
    pub subject: String,
    pub lens: String,
    pub grade: Grade,
    /// `checks` (D1–D3 computed now) or `record` (a fresh `knockout --record` entry, better than the checks).
    pub source: &'static str,
    #[serde(skip)]
    pub report: Option<SubjectReport>,
}

/// The grades of `keys` in a lens (`config` id, or the base model): the cheap checks, raised by a fresh
/// record when it is better. Keys that do not resolve, or are not subjects, are left out.
pub fn grades(full: &[RawElement], model_root: &Path, config: Option<&str>, keys: &[String], near_only: bool) -> Vec<GradeLine> {
    if keys.is_empty() {
        return Vec::new();
    }
    let resolver = Resolver::new(full);
    let keys: Vec<String> = keys
        .iter()
        .filter(|k| match resolve_arg(full, &resolver, k) {
            Ok(Named::Param { feature, param }) => !crate::placeholders::is_derived(full, &resolver, &feature, &param),
            Ok(_) => true,
            Err(_) => false,
        })
        .cloned()
        .collect();
    if keys.is_empty() {
        return Vec::new();
    }
    let mut req = Request::new(model_root);
    req.config = config.map(str::to_string);
    req.subjects = keys;
    req.detectors = Detectors::cheap();
    req.near_only = near_only;
    let records = load(model_root).unwrap_or_default();
    let prev = crate::projection::current_config();
    let rep = screen(full, &req);
    crate::projection::set_current_config(prev);
    let Ok(rep) = rep else { return Vec::new() };
    rep.subjects
        .into_iter()
        .map(|s| {
            let (grade, source) = match records.fresh(full, &s.subject, &rep.lens) {
                Some(r) if r.grade < s.grade && s.grade != Grade::NotScreened => (r.grade, "record"),
                _ => (s.grade, "checks"),
            };
            GradeLine { subject: s.subject.clone(), lens: rep.lens.clone(), grade, source, report: Some(s) }
        })
        .collect()
}

/// `W333` (opt-in, `[references] knockout = true`): a claimed design value or feature parameter that no
/// in-process check notices (`REQ-TRS-KNOCKOUT-009`).
pub fn w333_findings(elements: &[RawElement], config: &crate::config::ValidateConfig) -> Vec<Finding> {
    let mut out = Vec::new();
    if !config.references.knockout {
        return out;
    }
    let Some(root) = config.model_root.as_deref() else { return out };
    let near_only = config.references.knockout_ring_near;
    let resolver = Resolver::new(elements);
    let prev = crate::projection::current_config();
    // claimed design values: cited by a non-draft Requirement or TestCase
    let mut design: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for e in elements.iter().filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::Requirement | ElementType::TestCase)) && !is_draft(e)) {
        for k in cited_keys(elements, &resolver, e) {
            if let Ok(Named::Design { holder, .. }) = resolve_arg(elements, &resolver, &k) {
                if resolver.get(elements, &holder).is_some_and(|h| !is_draft(h)) {
                    design.entry(k).or_default().push(vr::label(e));
                }
            }
        }
    }
    // claimed feature parameters: bound by a non-draft Configuration (in a projected validation, only its own)
    let mut params: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for c in elements.iter().filter(|e| is(e, ElementType::Configuration) && !is_draft(e)) {
        if config.machine_config.as_deref().is_some_and(|m| m != c.qualified_name) {
            continue;
        }
        if let Some(Y::Mapping(m)) = c.frontmatter.effective_parameter_bindings() {
            for k in m.keys().filter_map(Y::as_str) {
                if let Ok(Named::Param { feature, param }) = resolve_arg(elements, &resolver, k) {
                    params.entry(vr::label(c)).or_default().insert(format!("{feature}.{param}"));
                }
            }
        }
    }
    let base_lens = config.machine_config.as_deref().and_then(|q| elements.iter().find(|e| e.qualified_name == q)).map(vr::label);
    let mut emit = |line: &GradeLine, cfg_file: Option<&str>| {
        if !line.grade.warns(near_only) {
            return;
        }
        let Some(r) = &line.report else { return };
        let mentions: Vec<String> = r.indicators.mentions.iter().map(|m| m.element.clone()).collect();
        let copies: Vec<String> = r.indicators.copies.iter().take(5).map(|c| format!("{} ({} `{}`)", c.element, c.place, c.literal)).collect();
        let lens = if line.lens == BASE_LENS { "the base model".to_string() } else { format!("Configuration {}", line.lens) };
        let mut msg = format!(
            "{} ({}) is {} in {lens}: no constraint, budget check or parameter constraint notices when it changes{}",
            line.subject,
            r.value.as_deref().unwrap_or("?"),
            line.grade.label(),
            if near_only && line.grade == Grade::Loose { " by ±10 % (only a far or knockout probe does; [references] knockout_ring = \"near\")" } else { "" }
        );
        if !mentions.is_empty() {
            msg.push_str(&format!("; mentioned by {}", mentions.join(", ")));
        }
        if !copies.is_empty() {
            msg.push_str(&format!("; unwired copies of the value: {} — read the value there instead of stating it", copies.join(", ")));
        }
        msg.push_str(&format!(
            " — add a check that reads it (a constraint, a budgetChecks entry, a parameterConstraints entry or an executable scenario), or run `syscribe knockout {}{} --record` if a scenario checks it",
            line.subject,
            if line.lens == BASE_LENS { String::new() } else { format!(" --config {}", line.lens) }
        ));
        out.push(Finding { code: "W333", file: cfg_file.map(str::to_string).unwrap_or_else(|| r.file.clone()), message: msg, severity: Severity::Warning });
    };
    let dkeys: Vec<String> = design.keys().cloned().collect();
    for line in grades(elements, root, base_lens.as_deref(), &dkeys, near_only) {
        emit(&line, None);
    }
    for (cfg, keys) in &params {
        let file = elements.iter().find(|e| is(e, ElementType::Configuration) && vr::label(e) == *cfg).map(|e| e.file_path.clone());
        let keys: Vec<String> = keys.iter().cloned().collect();
        for line in grades(elements, root, Some(cfg), &keys, near_only) {
            emit(&line, file.as_deref());
        }
    }
    crate::projection::set_current_config(prev);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subj(value: &str, range: Option<&str>, unit: Option<&str>) -> (Subject, VKind) {
        let k = classify(Some(value), false, None, None).unwrap();
        let s = Subject {
            key: "X.v".into(),
            kind: "designValue",
            holder: "X".into(),
            shown: "X".into(),
            file: String::new(),
            value: Some(value.into()),
            unit: unit.map(str::to_string),
            slot: Slot::Field("value".into()),
            vkind: Ok(k.clone()),
            range: range.and_then(parse_range),
            ident: (String::new(), String::new()),
            members: Vec::new(),
            view_slot: None,
            alt: None,
            bound: None,
        };
        (s, k)
    }

    fn texts(value: &str, range: Option<&str>, unit: Option<&str>) -> Vec<(Ring, String)> {
        let (s, k) = subj(value, range, unit);
        ladder(&s, &k, Ring::Knockout).into_iter().map(|p| (p.ring, p.text)).collect()
    }

    #[test]
    fn decimal_ladder() {
        let t = texts("1.2", None, None);
        assert_eq!(t[0], (Ring::Near, "1.32".into()));
        assert_eq!(t[1], (Ring::Near, "1.08".into()));
        assert_eq!(t[2], (Ring::Far, "2.4".into()));
        assert_eq!(t[3], (Ring::Far, "0.6".into()));
        assert_eq!(t[4], (Ring::Knockout, "0".into()));
        assert_eq!(t[5], (Ring::Knockout, "-1.2".into()));
    }

    #[test]
    fn integer_ladder_and_rounding() {
        assert_eq!(texts("600", None, None).iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["660", "540", "1200", "300", "0", "-600"]);
        // 5 × 0.9 = 4.5 rounds back to 5, so the down probe is v − 1
        assert_eq!(texts("5", None, None).iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["6", "4", "10", "3", "0", "-5"]);
    }

    #[test]
    fn zero_and_range_and_units() {
        assert_eq!(texts("0", None, None).iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["1", "-1"]);
        assert_eq!(texts("0.0", None, None).iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["0.1", "-0.1"]);
        // clamped to the range, bounds added, no sign flip on a non-negative range, duplicates dropped
        assert_eq!(texts("2", Some("1..=5"), None).iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["3", "1", "4", "5"]);
        // a one-sided range (GH #628) clamps and adds its given end only
        assert_eq!(texts("2", Some("[1, *)"), None).iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["3", "1", "4"]);
        assert_eq!(texts("2", Some("0..*"), None).iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["3", "1", "4", "0"]);
        assert_eq!(texts("2", Some("(*, 3]"), None).iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["3", "1", "0", "-2"]);
        assert_eq!(texts("12 KiB", None, None)[0].1, "13 KiB");
        // affine: factors on kelvin, no sign flip
        let c = texts("20", None, Some("°C"));
        assert!(c.iter().all(|x| x.1 != "-20"), "{c:?}");
        assert_eq!(c[0].1, "49", "{c:?}"); // 293.15 K × 1.1 = 322.465 K = 49.3 °C → integer 49
    }

    #[test]
    fn booleans_and_enums() {
        let k = classify(Some("true"), false, None, None).unwrap();
        assert!(matches!(k, VKind::Bool(true)));
        let k = classify(Some("Mode::hover"), false, None, Some(vec!["hover".into(), "cruise".into(), "land".into()])).unwrap();
        match k {
            VKind::Enum { others } => assert_eq!(others, ["Mode::cruise", "Mode::land"]),
            _ => panic!(),
        }
        assert!(classify(Some("a + b"), false, None, None).is_err());
        assert!(classify(None, false, None, None).is_err());
    }

    #[test]
    fn score_counts_loose_unless_near() {
        let g = [(true, Grade::Killed), (true, Grade::Loose), (true, Grade::Unnoticed), (false, Grade::Unnoticed), (true, Grade::NotScreened)];
        assert_eq!(score_of(g, false).0.round(), 67.0);
        assert_eq!(score_of(g, true).0.round(), 33.0);
        assert_eq!(score_of([], false).0, 100.0);
    }
}
