//! Evidence transfer across variants (`ADR-SYS-EVXFER-001`, `REQ-TRS-EVXFER-001..008`).
//!
//! A result recorded for one Configuration (`ingest-results --config CONF-A`) can count for another, `CONF-B`, when
//! everything the test and the requirements it verifies depend on is the same in both substituted projections. That
//! "everything" is the **verification slice** `S(T, C)` of a TestCase `T` in a Configuration `C`: a set of
//! `(canonical ref, projection hash)` pairs (rule 1 of the ADR):
//!
//! 1. `T` itself, as projected;
//! 2. every requirement `T` verifies and their `derivedFrom` descendants;
//! 3. every element that satisfies one of those requirements;
//! 4. the structural closure of the elements in 3 (owned members, `typedBy`/`supertype`/`redefines`/`subsets`/
//!    `references`, allocations, connection ends, value-reference targets);
//! 5. the record's `TestEnvironment` and `unit.of` part definition;
//! 6. the resolved build-variable set of `C`, as one synthetic member.
//!
//! The source slice is taken at ingest ([`stamp`]) and stored with the record (`sliceHash`) and, once per
//! (TestCase, slice), in the Configuration's `slices` table, so a refusal can name the member that differs. The
//! target slice is taken at read time ([`Transfer`]); transfer is never written into the sidecar (rule 5).
//!
//! Opt-in: `[results] transfer = "off" | "report" | "credit"` (default `off`). `report` shows transferred verdicts
//! without coverage credit; `credit` counts them. A transferred failure counts as a failure for the target in both.
//!
//! **Global evidence** (`ADR-SYS-EVXFER-002`, `REQ-TRS-EVXFER-008..011`). With transfer on, a global (config-less)
//! `pass` or `waived` verdict of a TestCase counts for a Configuration only when the TestCase's slice is
//! *invariant*: the same in every complete Configuration whose projection contains it. Otherwise it is withheld from
//! the view ([`WithheldNote`], `W620`). It covers every global section — function-level verdicts through
//! `testFunctions:`, session-log scenarios and records — and is computed at read time like a transfer. A staged
//! Configuration is left out of the invariance set and takes a global pass only on an invariant slice equal to its
//! own. Failure-class verdicts always count. [`ingest_notice`] is the stderr line of a config-less ingest into a
//! product line, and [`attach`] moves global evidence into one Configuration's section (`results attach`).

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, OnceLock, RwLock};

use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;
use crate::result_records::{RecordKey, ResultRecord};
use crate::results::{ResultsData, Verdict};
use crate::suspect::projection_hash;

/// The `[results]` keys this module reads.
pub const KEYS: &[&str] = &["transfer", "transfer_max_asil", "transfer_max_sil", "transfer_max_dal"];

/// The member value of a slice member that the projection does not contain.
pub const ABSENT: &str = "absent";

/// The synthetic slice member that stands for the Configuration's resolved build-variable set (rule 1, item 6).
pub const BUILD_MEMBER: &str = "@buildVariables";

/// A slice: canonical reference → hash (or [`ABSENT`]).
pub type Members = BTreeMap<String, String>;

// ── settings ─────────────────────────────────────────────────────────────────

/// `[results] transfer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransferMode {
    /// Nothing transfers; every reader is exactly as before.
    #[default]
    Off,
    /// Transferred verdicts are shown in every reader; a transferred pass earns no coverage credit.
    Report,
    /// Transferred passes count (with provenance), as direct ones do.
    Credit,
}

impl TransferMode {
    pub fn name(self) -> &'static str {
        match self {
            TransferMode::Off => "off",
            TransferMode::Report => "report",
            TransferMode::Credit => "credit",
        }
    }
}

/// The evidence-transfer settings of a model, from the `[results]` table of `.syscribe.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferSettings {
    pub mode: TransferMode,
    /// The highest ASIL a requirement in the slice may carry (`QM`=0 … `D`=4); default `C` (ASIL D refused).
    pub max_asil: u8,
    /// The highest SIL (0 … 4); default 3 (SIL 4 refused).
    pub max_sil: u8,
    /// The highest DAL as a rank (`E`=0 … `A`=4); default `B` (DAL A refused).
    pub max_dal: u8,
    /// Malformed entries, ignored with the default kept (`W619`).
    pub problems: Vec<String>,
}

impl Default for TransferSettings {
    fn default() -> Self {
        TransferSettings { mode: TransferMode::Off, max_asil: 3, max_sil: 3, max_dal: 3, problems: Vec::new() }
    }
}

const ASIL: [&str; 5] = ["QM", "A", "B", "C", "D"];
const DAL: [&str; 5] = ["E", "D", "C", "B", "A"];

/// The rank of an ASIL value (`QM`, `A`…`D`, also written `ASIL D`).
pub fn asil_rank(s: &str) -> Option<u8> {
    let t = s.trim().to_ascii_uppercase();
    let t = t.strip_prefix("ASIL").map(str::trim).unwrap_or(&t);
    ASIL.iter().position(|a| *a == t).map(|p| p as u8)
}

/// The rank of a DAL value (`E` lowest … `A` highest, also written `DAL A`).
pub fn dal_rank(s: &str) -> Option<u8> {
    let t = s.trim().to_ascii_uppercase();
    let t = t.strip_prefix("DAL").map(str::trim).unwrap_or(&t);
    DAL.iter().position(|a| *a == t).map(|p| p as u8)
}

impl TransferSettings {
    /// Read `[results]` from `<model_root>/.syscribe.toml`; the defaults when the file or the table is absent.
    pub fn load(model_root: &Path) -> Self {
        let table = std::fs::read_to_string(model_root.join(".syscribe.toml"))
            .ok()
            .and_then(|t| toml::from_str::<toml::Value>(&t).ok())
            .and_then(|d| d.get("results").and_then(|t| t.as_table().cloned()));
        Self::from_table(table.as_ref())
    }

    /// The settings a `[results]` table gives. Keys other than [`KEYS`] are left to `run_history::ResultsSettings`.
    pub fn from_table(table: Option<&toml::value::Table>) -> Self {
        let mut s = TransferSettings::default();
        let Some(t) = table else { return s };
        if let Some(v) = t.get("transfer") {
            match v.as_str() {
                Some("off") => s.mode = TransferMode::Off,
                Some("report") => s.mode = TransferMode::Report,
                Some("credit") => s.mode = TransferMode::Credit,
                _ => s.problems.push(format!("[results] transfer = {v} is not one of \"off\", \"report\", \"credit\" (using \"off\")")),
            }
        }
        if let Some(v) = t.get("transfer_max_asil") {
            match v.as_str().and_then(asil_rank) {
                Some(r) => s.max_asil = r,
                None => s.problems.push(format!("[results] transfer_max_asil = {v} is not one of \"QM\", \"A\", \"B\", \"C\", \"D\" (using \"C\")")),
            }
        }
        if let Some(v) = t.get("transfer_max_sil") {
            match v.as_integer() {
                Some(n) if (0..=4).contains(&n) => s.max_sil = n as u8,
                _ => s.problems.push(format!("[results] transfer_max_sil = {v} is not a whole number from 0 to 4 (using 3)")),
            }
        }
        if let Some(v) = t.get("transfer_max_dal") {
            match v.as_str().and_then(dal_rank) {
                Some(r) => s.max_dal = r,
                None => s.problems.push(format!("[results] transfer_max_dal = {v} is not one of \"E\", \"D\", \"C\", \"B\", \"A\" (using \"B\")")),
            }
        }
        s
    }

    /// Transfer is on (`report` or `credit`).
    pub fn on(&self) -> bool {
        self.mode != TransferMode::Off
    }

    /// The thresholds as `.syscribe.toml` would write them.
    pub fn thresholds(&self) -> String {
        format!("ASIL {}, SIL {}, DAL {}", ASIL[self.max_asil as usize], self.max_sil, DAL[self.max_dal as usize])
    }

    /// Why a requirement or satisfier at these levels blocks transfer, if it does (rule 10).
    fn integrity_refusal(&self, who: &str, lv: &Levels) -> Option<String> {
        if let Some(a) = lv.asil.filter(|a| *a > self.max_asil) {
            return Some(format!("integrity: {who} is ASIL {}, above transfer_max_asil = \"{}\"", ASIL[a as usize], ASIL[self.max_asil as usize]));
        }
        if let Some(n) = lv.sil.filter(|n| *n > self.max_sil) {
            return Some(format!("integrity: {who} is SIL {n}, above transfer_max_sil = {}", self.max_sil));
        }
        if let Some(d) = lv.dal.filter(|d| *d > self.max_dal) {
            return Some(format!("integrity: {who} is DAL {}, above transfer_max_dal = \"{}\"", DAL[d as usize], DAL[self.max_dal as usize]));
        }
        None
    }
}

/// A reader must build a view per Configuration rather than read the plain global results: some Configuration has
/// evidence of its own, or transfer is on and there is global evidence, which counts for a Configuration only on an
/// invariant slice (ADR-SYS-EVXFER-002 rule 3).
pub fn needs_config_views(results: &ResultsData, settings: &TransferSettings) -> bool {
    !results.by_config.is_empty() || (settings.on() && results.has_global())
}

static ACTIVE: OnceLock<RwLock<Arc<TransferSettings>>> = OnceLock::new();

/// Install the loaded model's settings for readers that carry no `ValidateConfig` (`matrix`, the `--config` lens).
/// Installed by `ValidateConfig::with_model_root`, like the link-type vocabulary.
pub fn install(s: &TransferSettings) {
    let lock = ACTIVE.get_or_init(|| RwLock::new(Arc::new(TransferSettings::default())));
    if let Ok(mut w) = lock.write() {
        *w = Arc::new(s.clone());
    }
}

/// The installed settings (`off` until some are installed).
pub fn active() -> Arc<TransferSettings> {
    ACTIVE.get().and_then(|l| l.read().ok().map(|r| r.clone())).unwrap_or_default()
}

// ── the per-TestCase opt-out ─────────────────────────────────────────────────

/// The frontmatter key of the per-TestCase opt-out (rule 9).
pub const TRANSFERABLE: &str = "transferable";

/// `transferable:` of an element: `Ok(None)` when absent, `Err` when it is not a boolean.
pub fn transferable(e: &RawElement) -> Result<Option<bool>, String> {
    match e.frontmatter.extra.get(TRANSFERABLE) {
        None => Ok(None),
        Some(serde_yaml::Value::Bool(b)) => Ok(Some(*b)),
        Some(v) => Err(format!("`transferable:` must be true or false, not {}", serde_yaml::to_string(v).unwrap_or_default().trim())),
    }
}

// ── the slice ────────────────────────────────────────────────────────────────

/// BLAKE3 over the sorted `(ref, hash)` pairs.
pub fn slice_hash(m: &Members) -> String {
    let mut h = blake3::Hasher::new();
    for (k, v) in m {
        h.update(k.as_bytes());
        h.update(b"\x1f");
        h.update(v.as_bytes());
        h.update(b"\n");
    }
    format!("blake3:{}", h.finalize().to_hex())
}

/// The first member, by canonical reference, in which two slices differ, with how it differs.
pub fn first_difference(source: &Members, target: &Members) -> Option<String> {
    let keys: BTreeSet<&String> = source.keys().chain(target.keys()).collect();
    for k in keys {
        match (source.get(k).map(String::as_str), target.get(k).map(String::as_str)) {
            (a, b) if a == b => continue,
            (None, _) | (Some(ABSENT), _) => return Some(format!("{k} is in the target's slice only")),
            (_, None) | (_, Some(ABSENT)) => return Some(format!("{k} is not in the target's projection")),
            _ if k == BUILD_MEMBER => return Some("the resolved build variables differ".to_string()),
            _ => return Some(format!("{k} differs")),
        }
    }
    None
}

#[derive(Debug, Clone, Copy, Default)]
struct Levels {
    asil: Option<u8>,
    sil: Option<u8>,
    dal: Option<u8>,
}

fn levels(e: &RawElement) -> Levels {
    let fm = &e.frontmatter;
    Levels { asil: fm.asil_level.as_deref().and_then(asil_rank), sil: fm.sil_level, dal: fm.dal_level.as_deref().and_then(dal_rank) }
}

/// The slice of one TestCase in one Configuration, without the per-record members (rule 1, item 5).
#[derive(Debug, Clone)]
pub struct TcSlice {
    members: Members,
    /// Items 2–3 (requirements and satisfiers) with their integrity levels.
    integrity: Vec<(String, Levels)>,
    /// `transferable:` of the projected TestCase.
    transferable: Result<Option<bool>, String>,
    /// A plan in this projection that has `T` as a member runs on named rigs, or `T` has its own `runsOn:`.
    runs_on: bool,
    /// Per-record members, by `(environment, unit.of)`: id/qname → hash or [`ABSENT`].
    env_hash: HashMap<String, String>,
}

impl TcSlice {
    /// The full slice of a record on `env` with a unit of `unit_of`.
    pub fn with_record(&self, env: Option<&str>, unit_of: Option<&str>) -> Members {
        let mut m = self.members.clone();
        for r in [env, unit_of].into_iter().flatten() {
            m.insert(r.to_string(), self.env_hash.get(r).cloned().unwrap_or_else(|| ABSENT.to_string()));
        }
        m
    }
}

fn canonical(e: &RawElement) -> String {
    crate::result_join::canonical(e)
}

fn vstr(v: &serde_yaml::Value) -> Vec<String> {
    match v {
        serde_yaml::Value::String(s) => vec![s.clone()],
        serde_yaml::Value::Sequence(seq) => seq.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

/// One Configuration's substituted projection and the indices a slice needs. Built for a batch of TestCases and
/// dropped afterwards, so at most one projected copy of the model is alive at a time.
struct Slicer {
    view: Vec<RawElement>,
    resolver: Resolver,
    /// Requirement qname → the requirements derived from it (through `derivedFrom` and coverage link types).
    children: HashMap<String, Vec<usize>>,
    /// Requirement qname → the elements satisfying it (through `satisfies` and coverage link types).
    satisfiers: HashMap<String, Vec<usize>>,
    /// Qualified name → the elements it directly owns.
    owned: HashMap<String, Vec<usize>>,
    /// Element qname → the `Allocation` elements naming it as an end.
    allocations: HashMap<String, Vec<usize>>,
    /// TestCase qname → it is a member of a plan here that runs on named rigs.
    on_rigs: BTreeSet<String>,
    build: String,
}

impl Slicer {
    fn new(full: &[RawElement], cfg: &RawElement) -> Self {
        let sel = crate::projection::canonical_selection(full, cfg);
        let view = crate::projection::project(full, &sel);
        let resolver = Resolver::new(&view);
        // A `coverage = true` user-defined link extending derivedFrom/satisfies counts as that link (rule 1, item 3).
        let cov = crate::link_types::coverage_view(&view, &crate::link_types::active());
        let mut children: HashMap<String, Vec<usize>> = HashMap::new();
        let mut satisfiers: HashMap<String, Vec<usize>> = HashMap::new();
        let mut owned: HashMap<String, Vec<usize>> = HashMap::new();
        let mut allocations: HashMap<String, Vec<usize>> = HashMap::new();
        let mut on_rigs = BTreeSet::new();
        for (i, e) in cov.iter().enumerate() {
            let fm = &e.frontmatter;
            if let Some((parent, _)) = e.qualified_name.rsplit_once("::") {
                owned.entry(parent.to_string()).or_default().push(i);
            }
            for t in fm.derived_from.iter().flatten() {
                if let Some(p) = resolver.resolve_ref(&view, t) {
                    children.entry(p.qualified_name.clone()).or_default().push(i);
                }
            }
            for t in fm.satisfies.iter().flatten() {
                if let Some(r) = resolver.resolve_ref(&view, t) {
                    satisfiers.entry(r.qualified_name.clone()).or_default().push(i);
                }
            }
            if fm.element_type == Some(ElementType::Allocation) {
                let mut ends: Vec<String> = fm.allocated_from.iter().flatten().chain(fm.allocated_to.iter().flatten()).cloned().collect();
                for f in fm.features.iter().flatten() {
                    if let Some(m) = f.as_mapping() {
                        for key in ["allocatedFrom", "allocatedTo"] {
                            if let Some(v) = m.get(key) {
                                ends.extend(vstr(v));
                            }
                        }
                    }
                }
                for end in ends {
                    if let Some(t) = resolver.resolve_ref(&view, &end) {
                        allocations.entry(t.qualified_name.clone()).or_default().push(i);
                    }
                }
            }
            if fm.element_type == Some(ElementType::TestPlan) && fm.runs_on.as_ref().is_some_and(|r| !r.is_empty()) {
                for tc in crate::testplan::effective_testcases(&view[i], &view, &resolver) {
                    on_rigs.insert(tc.qualified_name.clone());
                }
            }
        }
        let id = canonical(cfg);
        let build = match crate::build_config::resolve(full, &id) {
            Ok(b) => {
                let json = serde_json::to_string(&b.vars).unwrap_or_default();
                format!("blake3:{}", blake3::hash(json.as_bytes()).to_hex())
            }
            Err(e) => format!("unresolved: {e}"),
        };
        Slicer { view, resolver, children, satisfiers, owned, allocations, on_rigs, build }
    }

    fn member(&self, m: &mut Members, i: usize) -> bool {
        let e = &self.view[i];
        m.insert(canonical(e), projection_hash(e)).is_none()
    }

    fn absent(&self, m: &mut Members, r: &str) {
        m.entry(r.to_string()).or_insert_with(|| ABSENT.to_string());
    }

    fn index_of(&self, e: &RawElement) -> Option<usize> {
        self.resolver.by_qname.get(&e.qualified_name).copied()
    }

    /// The value-reference targets in the body of `view[i]`.
    fn value_targets(&self, i: usize) -> Vec<usize> {
        let e = &self.view[i];
        let mut out = Vec::new();
        for r in crate::value_refs::scan(&e.doc) {
            if let crate::value_refs::ElemMatch::Found(t) = crate::value_refs::resolve_element(&self.view, &self.resolver, &r.elem) {
                if t.frontmatter.element_type != Some(ElementType::FeatureDef) {
                    if let Some(j) = self.index_of(t) {
                        out.push(j);
                    }
                }
            }
        }
        out
    }

    /// The structural references of `view[i]` that the closure follows: `outbound_refs` of kind Structural, the
    /// types of its inline usages and the ends of its connections.
    fn structural(&self, i: usize, m: &mut Members) -> Vec<usize> {
        let e = &self.view[i];
        let mut out = Vec::new();
        let mut follow = |r: &str, m: &mut Members| match self.resolver.resolve_ref(&self.view, r).and_then(|t| self.index_of(t)) {
            Some(j) => out.push(j),
            None => self.absent(m, r),
        };
        for (kind, r) in crate::projection::outbound_refs(e) {
            if kind == crate::projection::RefKind::Structural {
                follow(&r, m);
            }
        }
        for f in e.frontmatter.features.iter().flatten() {
            if let Some(map) = f.as_mapping() {
                for key in ["type", "typedBy"] {
                    for r in map.get(key).map(vstr).unwrap_or_default() {
                        // A scalar type of the standard library (`ScalarValues::Real`) is not a model element.
                        if self.resolver.resolve_ref(&self.view, &r).is_some() {
                            follow(&r, m);
                        }
                    }
                }
            }
        }
        for c in e.frontmatter.connections.iter().flatten() {
            if let Some(map) = c.as_mapping() {
                for key in ["from", "to"] {
                    for end in map.get(key).map(vstr).unwrap_or_default() {
                        // An end is a path relative to the owner (`subpartA::outPort`); the longest prefix that is an
                        // element of its own is what the connection depends on.
                        let mut path = format!("{}::{end}", e.qualified_name);
                        loop {
                            if let Some(j) = self.resolver.get(&self.view, &path).and_then(|t| self.index_of(t)) {
                                if j != i {
                                    out.push(j);
                                }
                                break;
                            }
                            match path.rsplit_once("::") {
                                Some((p, _)) if p.len() > e.qualified_name.len() => path = p.to_string(),
                                _ => break,
                            }
                        }
                    }
                }
            }
        }
        if let Some(allocs) = self.allocations.get(&e.qualified_name) {
            out.extend(allocs.iter().copied());
        }
        out
    }

    fn slice(&self, tc_id: &str, records: &[(Option<String>, Option<String>)]) -> Option<TcSlice> {
        let tc = self.resolver.resolve_ref(&self.view, tc_id).filter(|t| t.frontmatter.element_type == Some(ElementType::TestCase))?;
        let ti = self.index_of(tc)?;
        let mut m = Members::new();
        let mut integrity = Vec::new();
        self.member(&mut m, ti);
        // value references anywhere in the slice, collected as members are added
        let mut valued: Vec<usize> = vec![ti];
        // 2. verified requirements and their derived descendants
        let mut reqs: Vec<usize> = Vec::new();
        let mut stack: Vec<usize> = Vec::new();
        for r in tc.frontmatter.verifies.iter().flatten() {
            match self.resolver.resolve_ref(&self.view, r).and_then(|t| self.index_of(t)) {
                Some(j) => stack.push(j),
                None => self.absent(&mut m, r),
            }
        }
        let mut seen_req = BTreeSet::new();
        while let Some(j) = stack.pop() {
            if !seen_req.insert(j) {
                continue;
            }
            reqs.push(j);
            self.member(&mut m, j);
            valued.push(j);
            integrity.push((canonical(&self.view[j]), levels(&self.view[j])));
            if let Some(kids) = self.children.get(&self.view[j].qualified_name) {
                stack.extend(kids.iter().copied());
            }
        }
        // 3. satisfiers, and 4. their structural closure
        let mut queue: Vec<usize> = Vec::new();
        for &j in &reqs {
            for &s in self.satisfiers.get(&self.view[j].qualified_name).into_iter().flatten() {
                integrity.push((canonical(&self.view[s]), levels(&self.view[s])));
                queue.push(s);
            }
        }
        let mut closed = BTreeSet::new();
        while let Some(j) = queue.pop() {
            if !closed.insert(j) {
                continue;
            }
            self.member(&mut m, j);
            valued.push(j);
            if let Some(kids) = self.owned.get(&self.view[j].qualified_name) {
                queue.extend(kids.iter().copied());
            }
            let next = self.structural(j, &mut m);
            queue.extend(next);
        }
        // value-reference targets of every member so far
        for j in valued {
            for t in self.value_targets(j) {
                self.member(&mut m, t);
            }
        }
        // 6. the resolved build-variable set
        m.insert(BUILD_MEMBER.to_string(), self.build.clone());
        // 5. the rigs and unit part definitions the records name
        let mut env_hash = HashMap::new();
        for (env, unit) in records {
            for r in [env, unit].into_iter().flatten() {
                let h = self.resolver.resolve_ref(&self.view, r).map(projection_hash).unwrap_or_else(|| ABSENT.to_string());
                env_hash.insert(r.clone(), h);
            }
        }
        let runs_on = self.on_rigs.contains(&tc.qualified_name) || tc.frontmatter.runs_on.as_ref().is_some_and(|r| !r.is_empty());
        Some(TcSlice { members: m, integrity, transferable: transferable(tc), runs_on, env_hash })
    }
}

/// The verification slice (rule 1, without per-record members) of every TestCase in the projection of Configuration
/// `cfg`, by canonical id: the hash [`slice_hash`] gives it. `cfg` must be an element of `full`. Used by `sample` to
/// count the tests whose slice a proposed product changes (`ADR-SYS-SAMPLE-001` decision 9); nothing is stored.
pub fn slice_hashes(full: &[RawElement], cfg: &RawElement) -> BTreeMap<String, String> {
    let slicer = Slicer::new(full, cfg);
    let tcs: Vec<String> = slicer.view.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::TestCase)).map(canonical).collect();
    tcs.into_iter().filter_map(|tc| slicer.slice(&tc, &[]).map(|s| (tc, slice_hash(&s.members)))).collect()
}

fn record_env(r: &ResultRecord) -> Option<String> {
    r.provenance.as_ref().and_then(|p| p.environment.clone())
}

fn record_unit_of(r: &ResultRecord) -> Option<String> {
    r.provenance.as_ref().and_then(|p| p.unit.as_ref()).and_then(|u| u.of.clone())
}

fn find_config<'a>(full: &'a [RawElement], id: &str) -> Option<(usize, &'a RawElement)> {
    full.iter().enumerate().find(|(_, e)| e.frontmatter.element_type == Some(ElementType::Configuration) && (canonical(e) == id || e.qualified_name == id))
}

/// Stamp the slice of Configuration `config` on every record of a records ingest (rule 3): `sliceHash` on the record
/// and the members in `data.slices`. A record whose TestCase is not in the Configuration's projection gets no slice
/// and never transfers. Returns the number of records stamped.
pub fn stamp(data: &mut ResultsData, full: &[RawElement], config: &str) -> usize {
    data.slices.clear();
    for r in &mut data.records {
        r.slice_hash = None;
    }
    let Some((_, cfg)) = find_config(full, config) else { return 0 };
    if data.records.is_empty() {
        return 0;
    }
    let slicer = Slicer::new(full, cfg);
    let mut per_tc: BTreeMap<String, Vec<(Option<String>, Option<String>)>> = BTreeMap::new();
    for r in &data.records {
        per_tc.entry(r.test_case.clone()).or_default().push((record_env(r), record_unit_of(r)));
    }
    let slices: HashMap<String, Option<TcSlice>> = per_tc.iter().map(|(tc, recs)| (tc.clone(), slicer.slice(tc, recs))).collect();
    let mut n = 0;
    for r in &mut data.records {
        let Some(Some(s)) = slices.get(&r.test_case) else { continue };
        let members = s.with_record(record_env(r).as_deref(), record_unit_of(r).as_deref());
        let h = slice_hash(&members);
        data.slices.entry(r.test_case.clone()).or_default().insert(h.clone(), members);
        r.slice_hash = Some(h);
        n += 1;
    }
    n
}

// ── the transfer rule ────────────────────────────────────────────────────────

/// What became of one candidate record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It transfers. `credited` is false for a pass that earns no coverage credit (`report` mode, or missing
    /// provenance under `credit`), with the reason in `note`. A non-pass always counts.
    Transferred { credited: bool, note: Option<String> },
    /// It does not transfer, and why.
    Refused(String),
}

/// One record of another Configuration, judged for the target.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub source: String,
    pub record: ResultRecord,
    pub outcome: Outcome,
}

impl Candidate {
    /// The record counts in the target's view.
    pub fn counts(&self) -> bool {
        matches!(self.outcome, Outcome::Transferred { credited: true, .. })
    }
}

/// The candidates of one target Configuration.
#[derive(Debug, Clone)]
pub struct Analysis {
    pub target: String,
    pub mode: TransferMode,
    pub candidates: Vec<Candidate>,
    /// The global (config-less) evidence of the target's TestCases, counted or withheld (ADR-SYS-EVXFER-002). Empty
    /// with transfer off.
    pub global: Vec<GlobalCandidate>,
}

/// What a reader shows about the transferred evidence of one TestCase in a target's view.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TransferNote {
    /// Configurations whose records count in this view (non-pass always, pass only when credited).
    pub counted: BTreeSet<String>,
    /// Transferred passes that earn no credit: source → reason.
    pub uncredited: BTreeMap<String, String>,
}

impl TransferNote {
    /// The verdict of the TestCase rests on transferred records.
    pub fn rests_on_transfer(&self) -> bool {
        !self.counted.is_empty()
    }

    /// The text a reader appends inside a verdict bracket: `transferred from CONF-A` or, for a pass shown without
    /// credit, `transferred pass from CONF-A not credited: <reason>`.
    pub fn suffix(&self) -> String {
        if !self.counted.is_empty() {
            return format!("transferred from {}", self.counted.iter().cloned().collect::<Vec<_>>().join(", "));
        }
        let reasons: BTreeSet<&str> = self.uncredited.values().map(String::as_str).collect();
        format!(
            "transferred pass from {} not credited: {}",
            self.uncredited.keys().cloned().collect::<Vec<_>>().join(", "),
            reasons.into_iter().collect::<Vec<_>>().join("; ")
        )
    }
}

/// What a reader shows about a TestCase whose global (config-less) pass or waiver is withheld from a Configuration's
/// view because its verification slice varies between products (ADR-SYS-EVXFER-002).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WithheldNote {
    /// Why: `slice varies (<first differing member>)`.
    pub reason: String,
    /// The `testFunctions:` references whose global pass is withheld from this TestCase (a function-level verdict is
    /// shared by every TestCase naming the function, so it is withheld per TestCase, not removed from the view).
    pub functions: BTreeSet<String>,
}

impl WithheldNote {
    /// The text a reader appends inside a verdict bracket: `global pass withheld: slice varies (Arch::Brake)`.
    pub fn suffix(&self) -> String {
        format!("global pass withheld: {}", self.reason)
    }
}

/// The source name of global (config-less) evidence in `results transfer` and `W618`.
pub const GLOBAL: &str = "global";

/// One piece of global evidence of a TestCase.
#[derive(Debug, Clone)]
pub enum GlobalItem {
    /// A function-level verdict, by the `testFunctions[].function` reference that reads it.
    Function(String),
    /// A session-log verdict: its `by_scenario` key and the scenario title.
    Scenario { key: String, title: String },
    /// A record.
    Record(ResultRecord),
}

/// One piece of global evidence, judged for a target Configuration (ADR-SYS-EVXFER-002 rule 1).
#[derive(Debug, Clone)]
pub struct GlobalCandidate {
    pub test_case: String,
    pub item: GlobalItem,
    pub verdict: Verdict,
    /// `Some(reason)` when withheld from the target; `None` when it counts.
    pub withheld: Option<String>,
}

impl GlobalCandidate {
    /// The evidence as a reader names it: `TC-X (function f)`, `TC-X / S`, `TC-X / S @ TE-1`.
    pub fn label(&self) -> String {
        match &self.item {
            GlobalItem::Function(f) => format!("{} ({f})", self.test_case),
            GlobalItem::Scenario { title, .. } => format!("{} / {title}", self.test_case),
            GlobalItem::Record(r) => record_label(r),
        }
    }
}

fn record_label(r: &ResultRecord) -> String {
    let mut key = r.test_case.clone();
    if let Some(sc) = &r.scenario {
        key.push_str(&format!(" / {sc}"));
    }
    if let Some(e) = record_env(r) {
        key.push_str(&format!(" @ {e}"));
    }
    for (ax, p) in &r.condition {
        key.push_str(&format!(" [{ax}={p}]"));
    }
    key
}

/// The invariance of one (TestCase, rig, unit) over the complete Configurations that contain it.
#[derive(Debug, Clone)]
struct Inv {
    /// The first member whose hash differs between two of them, by name; `None` when the slice is invariant.
    varies: Option<String>,
    /// The slice of one of them (when invariant, every one's), to compare a staged Configuration's with.
    reference: Option<Members>,
}

/// A member as a reader names it.
fn member_label(k: &str) -> String {
    if k == BUILD_MEMBER {
        "the resolved build variables".to_string()
    } else {
        k.to_string()
    }
}

/// The first member, by canonical reference, whose hash is not the same in all of `slices` (a member missing from one
/// counts as [`ABSENT`]).
fn varying_member(slices: &[&Members]) -> Option<String> {
    let first = slices.first()?;
    let keys: BTreeSet<&String> = slices.iter().flat_map(|m| m.keys()).collect();
    for k in keys {
        let v0 = first.get(k).map(String::as_str).unwrap_or(ABSENT);
        if slices.iter().any(|m| m.get(k).map(String::as_str).unwrap_or(ABSENT) != v0) {
            return Some(member_label(k));
        }
    }
    None
}

/// The TestCases of the base model, for joining global evidence to them.
#[derive(Debug, Default)]
struct TcIndex {
    /// Canonical id → its `testFunctions[].function` references.
    fns: Vec<(String, Vec<String>)>,
    /// Stable id → canonical id (the `by_scenario` key names the id).
    by_id: HashMap<String, String>,
}

impl TcIndex {
    fn new(full: &[RawElement]) -> Self {
        let mut ix = TcIndex::default();
        for e in full.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::TestCase)) {
            let c = canonical(e);
            let fns = crate::results::tc_function_refs(e);
            if !fns.is_empty() {
                ix.fns.push((c.clone(), fns));
            }
            if let Some(id) = &e.frontmatter.id {
                ix.by_id.insert(id.clone(), c);
            }
        }
        ix
    }
}

type InvKey = (String, Option<String>, Option<String>);
type Wanted = BTreeMap<String, Vec<(Option<String>, Option<String>)>>;

/// A slice-identical pair of records whose verdicts disagree (rule 11, `W618`).
#[derive(Debug, Clone)]
pub struct Divergence {
    pub test_case: String,
    pub scenario: Option<String>,
    pub environment: Option<String>,
    pub source: String,
    pub source_verdict: Verdict,
    pub target: String,
    pub target_verdict: Verdict,
}

/// A verdict's class for the divergence check: pass or fail, else none.
fn class(v: Verdict) -> Option<bool> {
    match v {
        Verdict::Pass => Some(true),
        Verdict::Fail => Some(false),
        _ => None,
    }
}

/// Computes transfers over one model. Slices of a target are cached per (Configuration, TestCase), so the readers that
/// ask for many views of the same model (the validator, `matrix`) project each Configuration at most once per batch.
pub struct Transfer<'a> {
    full: &'a [RawElement],
    settings: TransferSettings,
    cache: RefCell<HashMap<(String, String), Option<Rc<TcSlice>>>>,
    staged: RefCell<HashMap<String, bool>>,
    /// Invariance over the complete Configurations, per (TestCase, rig, unit) (ADR-SYS-EVXFER-002).
    inv: RefCell<HashMap<InvKey, Rc<Inv>>>,
    complete: OnceCell<Vec<String>>,
    tcs: OnceCell<TcIndex>,
}

impl<'a> Transfer<'a> {
    pub fn new(full: &'a [RawElement], settings: &TransferSettings) -> Self {
        Transfer {
            full,
            settings: settings.clone(),
            cache: RefCell::new(HashMap::new()),
            staged: RefCell::new(HashMap::new()),
            inv: RefCell::new(HashMap::new()),
            complete: OnceCell::new(),
            tcs: OnceCell::new(),
        }
    }

    /// The Configurations of the model, by canonical id.
    fn configs(&self) -> Vec<String> {
        self.full.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::Configuration)).map(canonical).collect()
    }

    /// The complete Configurations: those that are not staged with open features (the invariance set).
    pub fn complete_configs(&self) -> &[String] {
        self.complete.get_or_init(|| self.configs().into_iter().filter(|c| !self.staged(c)).collect())
    }

    fn tc_index(&self) -> &TcIndex {
        self.tcs.get_or_init(|| TcIndex::new(self.full))
    }

    /// The invariance of each wanted (TestCase, rig, unit) over the complete Configurations whose projection contains
    /// the TestCase, projecting each Configuration at most once for whatever is not cached.
    fn invariances(&self, wanted: &Wanted) -> HashMap<InvKey, Rc<Inv>> {
        let mut out = HashMap::new();
        let mut missing: Wanted = BTreeMap::new();
        {
            let cache = self.inv.borrow();
            for (tc, recs) in wanted {
                for (e, u) in recs {
                    let k = (tc.clone(), e.clone(), u.clone());
                    match cache.get(&k) {
                        Some(v) => {
                            out.insert(k, v.clone());
                        }
                        None => missing.entry(tc.clone()).or_default().push((e.clone(), u.clone())),
                    }
                }
            }
        }
        if missing.is_empty() {
            return out;
        }
        let mut per: HashMap<InvKey, Vec<Members>> = HashMap::new();
        for c in self.complete_configs().to_vec() {
            let slices = self.slices(&c, &missing);
            for (tc, recs) in &missing {
                let Some(Some(sl)) = slices.get(tc) else { continue };
                for (e, u) in recs {
                    let k = (tc.clone(), e.clone(), u.clone());
                    per.entry(k).or_default().push(sl.with_record(e.as_deref(), u.as_deref()));
                }
            }
        }
        let mut cache = self.inv.borrow_mut();
        for (tc, recs) in &missing {
            for (e, u) in recs {
                let k = (tc.clone(), e.clone(), u.clone());
                if out.contains_key(&k) {
                    continue;
                }
                let ms = per.remove(&k).unwrap_or_default();
                let refs: Vec<&Members> = ms.iter().collect();
                let varies = if refs.len() > 1 { varying_member(&refs) } else { None };
                let inv = Rc::new(Inv { varies, reference: ms.into_iter().next() });
                cache.insert(k.clone(), inv.clone());
                out.insert(k, inv);
            }
        }
        out
    }

    /// The global evidence of every TestCase in `target`'s projection that `target`'s own section does not replace,
    /// each judged for `target` (ADR-SYS-EVXFER-002 rule 1). Empty with transfer off or no global evidence.
    pub fn global_candidates(&self, results: &ResultsData, target: &str) -> Vec<GlobalCandidate> {
        if !self.settings.on() || !results.has_global() {
            return Vec::new();
        }
        let own = results.by_config.get(target);
        let ix = self.tc_index();
        let mut items: Vec<(String, GlobalItem, Verdict)> = Vec::new();
        for (tc, fns) in &ix.fns {
            for f in fns {
                let Some(v) = results.leaf_verdict_here(f) else { continue };
                // the Configuration's own verdict of the function replaces the global one
                if own.is_some_and(|o| o.leaf_verdict_here(f).is_some()) {
                    continue;
                }
                items.push((tc.clone(), GlobalItem::Function(f.clone()), v));
            }
        }
        let mut scen: Vec<(&String, &Verdict)> = results.by_scenario.iter().collect();
        scen.sort_by(|a, b| a.0.cmp(b.0));
        for (k, v) in scen {
            let Some((id, title)) = k.split_once("::") else { continue };
            let Some(tc) = ix.by_id.get(id) else { continue };
            if own.is_some_and(|o| o.by_scenario.contains_key(k)) {
                continue;
            }
            items.push((tc.clone(), GlobalItem::Scenario { key: k.clone(), title: title.to_string() }, *v));
        }
        let direct: BTreeSet<RecordKey> = own.map(|o| o.records.iter().map(|r| r.key()).collect()).unwrap_or_default();
        for r in &results.records {
            if !direct.contains(&r.key()) {
                items.push((r.test_case.clone(), GlobalItem::Record(r.clone()), r.verdict));
            }
        }
        if items.is_empty() {
            return Vec::new();
        }
        let rec_of = |item: &GlobalItem| match item {
            GlobalItem::Record(r) => (record_env(r), record_unit_of(r)),
            _ => (None, None),
        };
        let withholdable = |v: Verdict| matches!(v, Verdict::Pass | Verdict::Waived);
        let mut in_target: Wanted = BTreeMap::new();
        let mut checked: Wanted = BTreeMap::new();
        for (tc, item, v) in &items {
            in_target.entry(tc.clone()).or_default().push(rec_of(item));
            if withholdable(*v) {
                checked.entry(tc.clone()).or_default().push(rec_of(item));
            }
        }
        let target_slices = self.slices(target, &in_target);
        let invs = if checked.is_empty() { HashMap::new() } else { self.invariances(&checked) };
        let staged = self.staged(target);
        let mut out = Vec::new();
        for (tc, item, v) in items {
            // A TestCase that is not in the target's projection is not evidence about it.
            let Some(Some(ts)) = target_slices.get(&tc) else { continue };
            let (env, unit) = rec_of(&item);
            let withheld = if withholdable(v) {
                invs.get(&(tc.clone(), env.clone(), unit.clone())).and_then(|inv| match &inv.varies {
                    Some(m) => Some(format!("slice varies ({m})")),
                    // A staged Configuration takes it only when its own slice is the invariant one (rule 10 of the
                    // owner decisions).
                    None if staged => inv.reference.as_ref().and_then(|r| varying_member(&[r, &ts.with_record(env.as_deref(), unit.as_deref())])).map(|m| format!("slice varies ({m})")),
                    None => None,
                })
            } else {
                None
            };
            out.push(GlobalCandidate { test_case: tc, item, verdict: v, withheld });
        }
        out
    }

    /// Per TestCase, the Configurations its global pass or waiver is withheld from and the reason (`W620`). Empty with
    /// transfer off.
    pub fn withheld_everywhere(&self, results: &ResultsData) -> BTreeMap<String, (BTreeSet<String>, String)> {
        let mut out: BTreeMap<String, (BTreeSet<String>, String)> = BTreeMap::new();
        if !self.settings.on() || !results.has_global() {
            return out;
        }
        for c in self.configs() {
            for g in self.global_candidates(results, &c) {
                if let Some(why) = g.withheld {
                    let e = out.entry(g.test_case).or_insert_with(|| (BTreeSet::new(), why));
                    e.0.insert(c.clone());
                }
            }
        }
        out
    }

    pub fn settings(&self) -> &TransferSettings {
        &self.settings
    }

    /// A staged Configuration with open features (REQ-TRS-BT-031) is not a product.
    fn staged(&self, cfg: &str) -> bool {
        if let Some(b) = self.staged.borrow().get(cfg) {
            return *b;
        }
        let b = find_config(self.full, cfg).is_some_and(|(i, _)| !crate::staging::open_features(self.full, i).is_empty());
        self.staged.borrow_mut().insert(cfg.to_string(), b);
        b
    }

    /// The slices of `tcs` in `target`, projecting it once for whatever is not cached.
    fn slices(&self, target: &str, tcs: &BTreeMap<String, Vec<(Option<String>, Option<String>)>>) -> HashMap<String, Option<Rc<TcSlice>>> {
        let mut out = HashMap::new();
        let mut missing: Vec<&String> = Vec::new();
        {
            let cache = self.cache.borrow();
            for (tc, recs) in tcs {
                match cache.get(&(target.to_string(), tc.clone())) {
                    // a cached slice covers the rigs and units it was asked about; ask again for any other
                    Some(Some(s)) if recs.iter().all(|(e, u)| [e, u].into_iter().flatten().all(|r| s.env_hash.contains_key(r))) => {
                        out.insert(tc.clone(), Some(s.clone()));
                    }
                    Some(None) => {
                        out.insert(tc.clone(), None);
                    }
                    _ => missing.push(tc),
                }
            }
        }
        if !missing.is_empty() {
            if let Some((_, cfg)) = find_config(self.full, target) {
                let slicer = Slicer::new(self.full, cfg);
                let mut cache = self.cache.borrow_mut();
                for tc in missing {
                    let s = slicer.slice(tc, &tcs[tc]).map(Rc::new);
                    cache.insert((target.to_string(), tc.clone()), s.clone());
                    out.insert(tc.clone(), s);
                }
            }
        }
        out
    }

    /// Judge every record of every other Configuration for `target` (rule 4).
    pub fn analyse(&self, results: &ResultsData, target: &str) -> Analysis {
        let mode = self.settings.mode;
        let mut candidates = Vec::new();
        let direct: BTreeSet<RecordKey> = results.by_config.get(target).map(|c| c.records.iter().map(|r| r.key()).collect()).unwrap_or_default();
        let sources: Vec<(&String, &ResultsData)> = results.by_config.iter().filter(|(c, _)| c.as_str() != target).collect();
        let mut wanted: BTreeMap<String, Vec<(Option<String>, Option<String>)>> = BTreeMap::new();
        for (_, sec) in &sources {
            for r in sec.records.iter().filter(|r| r.slice_hash.is_some()) {
                wanted.entry(r.test_case.clone()).or_default().push((record_env(r), record_unit_of(r)));
            }
        }
        let target_staged = self.staged(target);
        let slices = if target_staged || wanted.is_empty() { HashMap::new() } else { self.slices(target, &wanted) };
        for (src, sec) in sources {
            for r in &sec.records {
                let outcome = self.judge(r, src, sec, target, target_staged, &direct, slices.get(&r.test_case).and_then(|s| s.as_deref()), mode);
                candidates.push(Candidate { source: src.clone(), record: r.clone(), outcome });
            }
        }
        let global = self.global_candidates(results, target);
        Analysis { target: target.to_string(), mode, candidates, global }
    }

    #[allow(clippy::too_many_arguments)]
    fn judge(&self, r: &ResultRecord, src: &str, sec: &ResultsData, target: &str, target_staged: bool, direct: &BTreeSet<RecordKey>, slice: Option<&TcSlice>, mode: TransferMode) -> Outcome {
        let refuse = |s: String| Outcome::Refused(s);
        let Some(hash) = r.slice_hash.as_deref() else {
            return refuse(format!("no slice recorded with it (ingested before evidence transfer, or {} was not in {src}'s projection)", r.test_case));
        };
        if self.staged(src) {
            return refuse(format!("{src} is a staged Configuration with open features"));
        }
        if target_staged {
            return refuse(format!("{target} is a staged Configuration with open features"));
        }
        match r.verdict {
            Verdict::Waived => return refuse("a waived verdict never transfers".to_string()),
            Verdict::Blocked | Verdict::NotRun | Verdict::Ignored => {
                return refuse(format!("a {} verdict describes one session and does not transfer", crate::results::verdict_name(r.verdict)));
            }
            _ => {}
        }
        if direct.contains(&r.key()) {
            return refuse(format!("{target} has a direct record of its own for this test, scenario, environment, condition and unit"));
        }
        let Some(slice) = slice else {
            return refuse(format!("{} is not in {target}'s projection", r.test_case));
        };
        match &slice.transferable {
            Ok(Some(false)) => return refuse(format!("{} sets transferable: false", r.test_case)),
            Err(e) => return refuse(format!("{} has a malformed transferable: ({e}), read as false", r.test_case)),
            _ => {}
        }
        for (who, lv) in &slice.integrity {
            if let Some(why) = self.settings.integrity_refusal(who, lv) {
                return refuse(why);
            }
        }
        let now = slice.with_record(record_env(r).as_deref(), record_unit_of(r).as_deref());
        if slice_hash(&now) != hash {
            let why = match sec.slices.get(&r.test_case).and_then(|m| m.get(hash)) {
                Some(source) => first_difference(source, &now).unwrap_or_else(|| "the slices differ".to_string()),
                None => "the slices differ (the source's members are not stored)".to_string(),
            };
            return refuse(format!("slice differs: {why}"));
        }
        if r.verdict != Verdict::Pass {
            return Outcome::Transferred { credited: true, note: None };
        }
        let prov = r.provenance.as_ref();
        let note = match mode {
            TransferMode::Off => Some("transfer is off".to_string()),
            TransferMode::Report => Some("[results] transfer = \"report\"".to_string()),
            TransferMode::Credit if prov.and_then(|p| p.build.as_ref()).and_then(|b| b.commit.as_deref()).is_none() => {
                Some("no provenance.build.commit".to_string())
            }
            TransferMode::Credit if slice.runs_on && prov.and_then(|p| p.environment.as_deref()).is_none() => {
                Some(format!("no provenance.environment, and {} runs on named rigs", r.test_case))
            }
            TransferMode::Credit => None,
        };
        Outcome::Transferred { credited: note.is_none(), note }
    }

    /// The results as `target` sees them with transfer applied (rule 5): `for_config(target)` plus, for each key with no
    /// direct record, the worst counting transferred record, marked with its sources. With transfer off, exactly
    /// `for_config(target)`.
    pub fn effective_for_config(&self, results: &ResultsData, target: &str) -> ResultsData {
        let mut out = results.for_config(target);
        if !self.settings.on() || (results.by_config.keys().all(|c| c == target) && !results.has_global()) {
            return out;
        }
        let a = self.analyse(results, target);
        apply(&mut out, &a);
        out
    }

    /// Slice-identical records of two Configurations whose verdicts disagree (rule 11). Empty when transfer is off.
    pub fn divergences(&self, results: &ResultsData) -> Vec<Divergence> {
        let mut out = Vec::new();
        if !self.settings.on() {
            return out;
        }
        for (target, own) in &results.by_config {
            if own.records.is_empty() || self.staged(target) {
                continue;
            }
            let mine: HashMap<RecordKey, &ResultRecord> = own.records.iter().map(|r| (r.key(), r)).collect();
            let mut wanted: BTreeMap<String, Vec<(Option<String>, Option<String>)>> = BTreeMap::new();
            let mut pairs: Vec<(&String, &ResultRecord, &ResultRecord)> = Vec::new();
            for (src, sec) in results.by_config.iter().filter(|(c, _)| *c != target) {
                if self.staged(src) {
                    continue;
                }
                for r in sec.records.iter().filter(|r| r.slice_hash.is_some()) {
                    let Some(d) = mine.get(&r.key()) else { continue };
                    match (class(r.verdict), class(d.verdict)) {
                        (Some(a), Some(b)) if a != b => {}
                        _ => continue,
                    }
                    wanted.entry(r.test_case.clone()).or_default().push((record_env(r), record_unit_of(r)));
                    pairs.push((src, r, d));
                }
            }
            if pairs.is_empty() {
                continue;
            }
            let slices = self.slices(target, &wanted);
            for (src, r, d) in pairs {
                let Some(Some(s)) = slices.get(&r.test_case) else { continue };
                if matches!(s.transferable, Ok(Some(false))) {
                    continue;
                }
                let now = s.with_record(record_env(r).as_deref(), record_unit_of(r).as_deref());
                if r.slice_hash.as_deref() == Some(slice_hash(&now).as_str()) {
                    out.push(Divergence {
                        test_case: r.test_case.clone(),
                        scenario: r.scenario.clone(),
                        environment: record_env(r),
                        source: src.clone(),
                        source_verdict: r.verdict,
                        target: target.clone(),
                        target_verdict: d.verdict,
                    });
                }
            }
        }
        // ADR-SYS-EVXFER-002 rule 9: a global record that would count for the target (its slice is invariant) against
        // the target's direct record of the same key.
        if !results.records.is_empty() {
            for (target, own) in &results.by_config {
                if own.records.is_empty() || self.staged(target) {
                    continue;
                }
                let mine: HashMap<RecordKey, &ResultRecord> = own.records.iter().map(|r| (r.key(), r)).collect();
                let mut wanted: Wanted = BTreeMap::new();
                let mut pairs: Vec<(&ResultRecord, &ResultRecord)> = Vec::new();
                for r in &results.records {
                    let Some(d) = mine.get(&r.key()) else { continue };
                    match (class(r.verdict), class(d.verdict)) {
                        (Some(a), Some(b)) if a != b => {}
                        _ => continue,
                    }
                    wanted.entry(r.test_case.clone()).or_default().push((record_env(r), record_unit_of(r)));
                    pairs.push((r, d));
                }
                if pairs.is_empty() {
                    continue;
                }
                let slices = self.slices(target, &wanted);
                let invs = self.invariances(&wanted);
                for (r, d) in pairs {
                    if !matches!(slices.get(&r.test_case), Some(Some(_))) {
                        continue;
                    }
                    if invs.get(&(r.test_case.clone(), record_env(r), record_unit_of(r))).is_some_and(|i| i.varies.is_none()) {
                        out.push(Divergence {
                            test_case: r.test_case.clone(),
                            scenario: r.scenario.clone(),
                            environment: record_env(r),
                            source: GLOBAL.to_string(),
                            source_verdict: r.verdict,
                            target: target.clone(),
                            target_verdict: d.verdict,
                        });
                    }
                }
            }
        }
        // one finding per unordered pair and key
        let key = |d: &Divergence| {
            let (a, b) = if d.source <= d.target { (d.source.clone(), d.target.clone()) } else { (d.target.clone(), d.source.clone()) };
            (d.test_case.clone(), d.scenario.clone(), d.environment.clone(), a, b)
        };
        out.sort_by_key(key);
        out.dedup_by(|a, b| key(a) == key(b));
        out
    }
}

/// Add the transferred records of `a` to `out`, the target's `for_config` view.
pub fn apply(out: &mut ResultsData, a: &Analysis) {
    // ADR-SYS-EVXFER-002: withheld global evidence leaves the view first, so it neither counts nor merges with a
    // transferred verdict of the same key.
    let mut touched: BTreeSet<String> = BTreeSet::new();
    for g in &a.global {
        let Some(why) = &g.withheld else { continue };
        let note = out.withheld.entry(g.test_case.clone()).or_insert_with(|| WithheldNote { reason: why.clone(), functions: BTreeSet::new() });
        match &g.item {
            GlobalItem::Function(f) => {
                note.functions.insert(f.clone());
            }
            GlobalItem::Scenario { key, .. } => {
                out.by_scenario.remove(key);
            }
            GlobalItem::Record(r) => {
                let k = r.key();
                out.records.retain(|x| x.key() != k || !x.transferred_from.is_empty());
                touched.insert(format!("{}::{}", r.test_case, r.scenario.as_deref().unwrap_or("*")));
            }
        }
    }
    if !touched.is_empty() {
        let now = crate::results::derive_by_record(&out.records);
        for k in touched {
            match now.get(&k) {
                Some(v) => {
                    out.by_record.insert(k, *v);
                }
                None => {
                    out.by_record.remove(&k);
                }
            }
        }
    }
    let mut groups: BTreeMap<RecordKey, Vec<&Candidate>> = BTreeMap::new();
    for c in &a.candidates {
        if let Outcome::Transferred { credited, note } = &c.outcome {
            let n = out.transfers.entry(c.record.test_case.clone()).or_default();
            if *credited {
                n.counted.insert(c.source.clone());
                groups.entry(c.record.key()).or_default().push(c);
            } else if let Some(why) = note {
                n.uncredited.insert(c.source.clone(), why.clone());
            }
        }
    }
    let mut added = Vec::new();
    for (_, cs) in groups {
        let worst = cs.iter().map(|c| c.record.verdict).reduce(crate::result_records::worst).unwrap_or(Verdict::Pass);
        let Some(pick) = cs.iter().find(|c| c.record.verdict == worst) else { continue };
        let mut r = pick.record.clone();
        r.transferred_from = cs.iter().map(|c| c.source.clone()).collect::<BTreeSet<_>>().into_iter().collect();
        added.push(r);
    }
    for (k, v) in crate::results::derive_by_record(&added) {
        out.by_record.entry(k).and_modify(|x| *x = crate::result_records::worst(*x, v)).or_insert(v);
    }
    out.records.extend(added);
}

// ── config-less ingest into a product line (ADR-SYS-EVXFER-002 rules 7 and 8) ──

/// The TestCases a fresh ingest `data` gives evidence about, each with the (rig, unit) of its records (`(None, None)`
/// for function-level and session-log evidence).
fn matched(full: &[RawElement], data: &ResultsData) -> Wanted {
    let ix = TcIndex::new(full);
    let mut out: Wanted = BTreeMap::new();
    for (tc, fns) in &ix.fns {
        if fns.iter().any(|f| data.leaf_verdict_here(f).is_some()) {
            out.entry(tc.clone()).or_default().push((None, None));
        }
    }
    for k in data.by_scenario.keys() {
        if let Some(tc) = k.split_once("::").and_then(|(id, _)| ix.by_id.get(id)) {
            out.entry(tc.clone()).or_default().push((None, None));
        }
    }
    for r in &data.records {
        out.entry(r.test_case.clone()).or_default().push((record_env(r), record_unit_of(r)));
    }
    for v in out.values_mut() {
        v.sort();
        v.dedup();
    }
    out
}

/// The one stderr line a config-less ingest into a product line prints (`REQ-TRS-EVXFER-010`): in a model with two or
/// more complete Configurations, the number of matched TestCases whose verification slice varies between them, with
/// the suggestion to ingest per product. `None` in any other model. Not a finding; whatever the transfer mode.
pub fn ingest_notice(full: &[RawElement], data: &ResultsData) -> Option<String> {
    let t = Transfer::new(full, &TransferSettings::default());
    let n = t.complete_configs().len();
    if n < 2 {
        return None;
    }
    let wanted = matched(full, data);
    let invs = t.invariances(&wanted);
    let varies = wanted.iter().filter(|(tc, recs)| recs.iter().any(|(e, u)| invs.get(&((*tc).clone(), e.clone(), u.clone())).is_some_and(|i| i.varies.is_some()))).count();
    Some(format!(
        "notice: this model has {n} complete Configurations and the ingest named none; {varies} of {} matched TestCase(s) have a verification slice that varies between them, and with [results] transfer on their global pass counts for no product (ADR-SYS-EVXFER-002). Ingest per product with --config <CONF>, or move this evidence later with `results attach --config <CONF>`.",
        wanted.len()
    ))
}

/// One piece of global evidence `results attach` moves or refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachItem {
    pub test_case: String,
    /// `record`, `function` or `scenario`.
    pub kind: &'static str,
    /// The record's label, the `by_leaf` key or the `by_scenario` key.
    pub key: String,
}

/// What `results attach` does: what moves, what is refused and why, and the sidecar after the move (unchanged when
/// anything is refused and refusals are not skipped).
#[derive(Debug, Clone)]
pub struct AttachPlan {
    pub config: String,
    pub moved: Vec<AttachItem>,
    pub refused: Vec<(AttachItem, String)>,
    pub data: ResultsData,
}

/// Move the global evidence of `tests` (every TestCase with global evidence when `None`) into `by_config[config]`, as
/// if it had been ingested with `--config` (`REQ-TRS-EVXFER-011`): records are stamped with their slice in `config`;
/// function-level verdicts move with their `by_leaf` keys and details, session-log verdicts with their keys. Refused:
/// a record `W091` reports stale, a TestCase not in `config`'s projection, a function another TestCase not being moved
/// also names, and a key `config` already holds evidence of its own for. With refusals and `skip_refused` false the
/// returned `data` is `data` unchanged.
pub fn attach(data: &ResultsData, full: &[RawElement], config: &str, tests: Option<&BTreeSet<String>>, skip_refused: bool) -> AttachPlan {
    let resolver = Resolver::new(full);
    let ix = TcIndex::new(full);
    let all = matched(full, data);
    let selected: BTreeSet<String> = match tests {
        Some(t) => t.iter().filter(|x| all.contains_key(*x)).cloned().collect(),
        None => all.keys().cloned().collect(),
    };
    let own = data.by_config.get(config);
    let t = Transfer::new(full, &TransferSettings::default());
    let wanted: Wanted = selected.iter().map(|tc| (tc.clone(), Vec::new())).collect();
    let in_proj = t.slices(config, &wanted);
    let elem_of = |tc: &str| full.iter().find(|e| e.frontmatter.element_type == Some(ElementType::TestCase) && canonical(e) == tc);
    // the by_leaf keys each TestCase that is not moved reads, to refuse a shared function
    let mut others: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (tc, fns) in ix.fns.iter().filter(|(tc, _)| !selected.contains(tc)) {
        for f in fns {
            for k in data.leaf_keys_here(f) {
                others.entry(k).or_default().insert(tc.clone());
            }
        }
    }
    let mut moved: Vec<AttachItem> = Vec::new();
    let mut refused: Vec<(AttachItem, String)> = Vec::new();
    let mut leaf_keys: BTreeSet<String> = BTreeSet::new();
    let mut scen_keys: BTreeSet<String> = BTreeSet::new();
    let mut rec_keys: BTreeSet<RecordKey> = BTreeSet::new();
    for tc in &selected {
        let not_in = !matches!(in_proj.get(tc), Some(Some(_)));
        let why_not_in = format!("{tc} is not in {config}'s projection");
        // records
        for r in data.records.iter().filter(|r| &r.test_case == tc) {
            let item = AttachItem { test_case: tc.clone(), kind: "record", key: record_label(r) };
            let stale = elem_of(tc).map(|e| crate::result_join::stale_reasons(e, [r], full, &resolver)).unwrap_or_default();
            if not_in {
                refused.push((item, why_not_in.clone()));
            } else if !stale.is_empty() {
                refused.push((item, format!("stale (W091): {}; re-run the test", stale.join("; "))));
            } else if own.is_some_and(|o| o.records.iter().any(|x| x.key() == r.key())) {
                refused.push((item, format!("{config} already holds its own record for this test, scenario, environment, condition and unit")));
            } else {
                rec_keys.insert(r.key());
                moved.push(item);
            }
        }
        // function-level verdicts
        let fns = ix.fns.iter().find(|(x, _)| x == tc).map(|(_, f)| f.clone()).unwrap_or_default();
        let mut keys: BTreeSet<String> = BTreeSet::new();
        for f in &fns {
            keys.extend(data.leaf_keys_here(f));
        }
        for k in keys {
            let item = AttachItem { test_case: tc.clone(), kind: "function", key: k.clone() };
            if not_in {
                refused.push((item, why_not_in.clone()));
            } else if let Some(o) = others.get(&k) {
                refused.push((item, format!("function {k} is also named by {}, which is not being moved", o.iter().cloned().collect::<Vec<_>>().join(", "))));
            } else if own.is_some_and(|o| o.by_leaf.contains_key(&k)) {
                refused.push((item, format!("{config} already holds its own verdict for function {k}")));
            } else {
                leaf_keys.insert(k);
                moved.push(item);
            }
        }
        // session-log verdicts
        let ids: Vec<&String> = ix.by_id.iter().filter(|(_, c)| *c == tc).map(|(id, _)| id).collect();
        let mut sk: Vec<&String> = data.by_scenario.keys().filter(|k| k.split_once("::").is_some_and(|(id, _)| ids.iter().any(|x| x.as_str() == id))).collect();
        sk.sort();
        for k in sk {
            let item = AttachItem { test_case: tc.clone(), kind: "scenario", key: k.clone() };
            if not_in {
                refused.push((item, why_not_in.clone()));
            } else if own.is_some_and(|o| o.by_scenario.contains_key(k)) {
                refused.push((item, format!("{config} already holds its own verdict for scenario {k}")));
            } else {
                scen_keys.insert(k.clone());
                moved.push(item);
            }
        }
    }
    if !refused.is_empty() && !skip_refused {
        return AttachPlan { config: config.to_string(), moved, refused, data: data.clone() };
    }
    let mut out = data.clone();
    let mut sec = out.by_config.remove(config).unwrap_or_else(|| ResultsData { schema_version: data.schema_version.clone(), format: "attach".to_string(), ..Default::default() });
    // records, stamped with their slice in the Configuration (rule 8)
    let (take, keep): (Vec<ResultRecord>, Vec<ResultRecord>) = out.records.drain(..).partition(|r| rec_keys.contains(&r.key()));
    out.records = keep;
    out.by_record = crate::results::derive_by_record(&out.records);
    if !take.is_empty() {
        // the tool-written dates (ADR-SYS-RECUR-001 D4a) move with their records
        for r in &take {
            let k = crate::results::record_key_string(r);
            if let Some(d) = out.record_dates.remove(&k) {
                sec.record_dates.insert(k, d);
            }
        }
        let mut tmp = ResultsData { records: take, ..Default::default() };
        stamp(&mut tmp, full, config);
        sec.records.extend(tmp.records);
        sec.by_record = crate::results::derive_by_record(&sec.records);
        for (tc, m) in tmp.slices {
            sec.slices.entry(tc).or_default().extend(m);
        }
        if sec.records_meta.is_none() {
            sec.records_meta = data.records_meta.clone();
        }
    }
    for k in &leaf_keys {
        if let Some(v) = out.by_leaf.remove(k) {
            sec.by_leaf.insert(k.clone(), v);
        }
        if let Some(d) = out.details.remove(k) {
            sec.details.insert(k.clone(), d);
        }
    }
    if !leaf_keys.is_empty() && sec.leaf_meta.is_none() {
        sec.leaf_meta = data.leaf_meta.clone();
    }
    for k in &scen_keys {
        if let Some(v) = out.by_scenario.remove(k) {
            sec.by_scenario.insert(k.clone(), v);
        }
    }
    if !scen_keys.is_empty() && sec.scenario_meta.is_none() {
        sec.scenario_meta = data.scenario_meta.clone();
    }
    out.by_config.insert(config.to_string(), sec);
    AttachPlan { config: config.to_string(), moved, refused, data: out }
}

impl AttachPlan {
    /// `results attach --json`.
    pub fn to_json(&self, dry_run: bool) -> serde_json::Value {
        use serde_json::json;
        let item = |i: &AttachItem| json!({ "testCase": i.test_case, "kind": i.kind, "key": i.key });
        json!({
            "configuration": self.config,
            "dryRun": dry_run,
            "moved": self.moved.iter().map(item).collect::<Vec<_>>(),
            "refused": self.refused.iter().map(|(i, why)| { let mut v = item(i); v["reason"] = json!(why); v }).collect::<Vec<_>>(),
        })
    }
}

/// The JSON of an analysis (`results transfer --json`, MCP `results_transfer`).
pub fn to_json(a: &Analysis, settings: &TransferSettings, test: Option<&str>) -> serde_json::Value {
    use serde_json::json;
    let rows: Vec<_> = a
        .candidates
        .iter()
        .filter(|c| test.is_none_or(|t| c.record.test_case == t))
        .map(|c| {
            let (state, credited, reason) = match &c.outcome {
                Outcome::Transferred { credited, note } => ("transferred", *credited, note.clone()),
                Outcome::Refused(why) => ("refused", false, Some(why.clone())),
            };
            json!({
                "testCase": c.record.test_case,
                "scenario": c.record.scenario,
                "environment": record_env(&c.record),
                "condition": c.record.condition,
                "unit": c.record.provenance.as_ref().and_then(|p| p.unit.as_ref()).map(|u| u.id.clone()),
                "verdict": crate::results::verdict_name(c.record.verdict),
                "transferredFrom": c.source,
                "direct": false,
                "state": state,
                "credited": credited,
                "reason": reason,
                "build": c.record.provenance.as_ref().and_then(|p| p.build.as_ref()).and_then(|b| b.commit.clone()),
            })
        })
        .collect();
    let global: Vec<_> = a
        .global
        .iter()
        .filter(|g| test.is_none_or(|t| g.test_case == t))
        .map(|g| {
            let (function, scenario, record) = match &g.item {
                GlobalItem::Function(f) => (Some(f.clone()), None, None),
                GlobalItem::Scenario { title, .. } => (None, Some(title.clone()), None),
                GlobalItem::Record(r) => (None, r.scenario.clone(), Some(r)),
            };
            json!({
                "testCase": g.test_case,
                "function": function,
                "scenario": scenario,
                "environment": record.and_then(record_env),
                "condition": record.map(|r| r.condition.clone()),
                "unit": record.and_then(|r| r.provenance.as_ref()).and_then(|p| p.unit.as_ref()).map(|u| u.id.clone()),
                "verdict": crate::results::verdict_name(g.verdict),
                "source": GLOBAL,
                "state": if g.withheld.is_some() { "withheld" } else { "counted" },
                "reason": g.withheld,
            })
        })
        .collect();
    json!({
        "configuration": a.target,
        "mode": a.mode.name(),
        "thresholds": settings.thresholds(),
        "candidates": rows,
        "global": global,
    })
}

/// The text of an analysis (`results transfer`).
pub fn to_text(a: &Analysis, settings: &TransferSettings, test: Option<&str>) -> String {
    let mut s = format!("Evidence transfer to {} ([results] transfer = \"{}\"; integrity limit {})\n", a.target, a.mode.name(), settings.thresholds());
    if a.mode == TransferMode::Off {
        s.push_str("Transfer is off: nothing below counts. Turn it on with [results] transfer = \"report\" or \"credit\" in .syscribe.toml.\n");
    }
    let shown: Vec<&Candidate> = a.candidates.iter().filter(|c| test.is_none_or(|t| c.record.test_case == t)).collect();
    if shown.is_empty() {
        s.push_str("No record of another Configuration is a candidate.\n");
    }
    for c in shown {
        let r = &c.record;
        let key = record_label(r);
        let v = crate::results::verdict_name(r.verdict);
        let what = match &c.outcome {
            Outcome::Transferred { credited: true, .. } => "transferred".to_string(),
            Outcome::Transferred { credited: false, note } => format!("transferred, not credited: {}", note.as_deref().unwrap_or("")),
            Outcome::Refused(why) => format!("refused: {why}"),
        };
        s.push_str(&format!("  {key}  [{v}] from {}  {what}\n", c.source));
    }
    // ADR-SYS-EVXFER-002: global evidence counts only on a slice that is the same in every product.
    let global: Vec<&GlobalCandidate> = a.global.iter().filter(|g| test.is_none_or(|t| g.test_case == t)).collect();
    if !global.is_empty() {
        s.push_str("Global (config-less) evidence, counted only when the TestCase's slice is the same in every complete Configuration:\n");
        for g in global {
            let what = match &g.withheld {
                Some(why) => format!("withheld: {why}"),
                None => "counted".to_string(),
            };
            s.push_str(&format!("  {}  [{}] from {GLOBAL}  {what}\n", g.label(), crate::results::verdict_name(g.verdict)));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_to_off_and_refuse_the_top_integrity_levels() {
        let s = TransferSettings::default();
        assert_eq!(s.mode, TransferMode::Off);
        assert_eq!(s.thresholds(), "ASIL C, SIL 3, DAL B");
        assert!(s.integrity_refusal("R", &Levels { asil: asil_rank("D"), ..Default::default() }).is_some());
        assert!(s.integrity_refusal("R", &Levels { sil: Some(4), ..Default::default() }).is_some());
        assert!(s.integrity_refusal("R", &Levels { dal: dal_rank("A"), ..Default::default() }).is_some());
        assert!(s.integrity_refusal("R", &Levels { asil: asil_rank("ASIL C"), sil: Some(3), dal: dal_rank("B") }).is_none());
    }

    #[test]
    fn settings_read_the_results_table_and_report_malformed_entries() {
        let t: toml::Value = toml::from_str("transfer = \"credit\"\ntransfer_max_asil = \"QM\"\ntransfer_max_sil = 0\ntransfer_max_dal = \"E\"\n").unwrap();
        let s = TransferSettings::from_table(t.as_table());
        assert_eq!((s.mode, s.max_asil, s.max_sil, s.max_dal), (TransferMode::Credit, 0, 0, 0));
        assert!(s.problems.is_empty());
        let t: toml::Value = toml::from_str("transfer = \"on\"\ntransfer_max_asil = \"E\"\ntransfer_max_sil = 7\ntransfer_max_dal = 3\n").unwrap();
        let s = TransferSettings::from_table(t.as_table());
        assert_eq!(s.mode, TransferMode::Off);
        assert_eq!(s.problems.len(), 4, "{:?}", s.problems);
        assert_eq!(s.thresholds(), "ASIL C, SIL 3, DAL B", "the defaults are kept");
    }

    #[test]
    fn the_slice_hash_is_order_free_and_the_first_difference_is_named() {
        let mut a = Members::new();
        a.insert("B".into(), "h2".into());
        a.insert("A".into(), "h1".into());
        let mut b = Members::new();
        b.insert("A".into(), "h1".into());
        b.insert("B".into(), "h2".into());
        assert_eq!(slice_hash(&a), slice_hash(&b));
        b.insert("B".into(), "other".into());
        assert_ne!(slice_hash(&a), slice_hash(&b));
        assert_eq!(first_difference(&a, &b).as_deref(), Some("B differs"));
        b.insert("B".into(), ABSENT.into());
        assert_eq!(first_difference(&a, &b).as_deref(), Some("B is not in the target's projection"));
        b.insert(BUILD_MEMBER.into(), "x".into());
        a.insert(BUILD_MEMBER.into(), "y".into());
        assert_eq!(first_difference(&a, &b).as_deref(), Some("the resolved build variables differ"));
    }

    #[test]
    fn the_note_reads_as_a_verdict_suffix() {
        let mut n = TransferNote::default();
        n.uncredited.insert("CONF-A".into(), "[results] transfer = \"report\"".into());
        assert!(!n.rests_on_transfer());
        assert_eq!(n.suffix(), "transferred pass from CONF-A not credited: [results] transfer = \"report\"");
        n.counted.insert("CONF-C".into());
        assert_eq!(n.suffix(), "transferred from CONF-C");
    }
}
