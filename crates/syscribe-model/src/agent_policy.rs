//! The project's agent policy (GH #442, `ADR-SYS-AGENTPOLICY-001`): rules a tool-driven change must respect,
//! declared once in the opt-in `[agents]` table of `.syscribe.toml`.
//!
//! ```toml
//! [agents]
//! protected_paths = ["model/Safety/**"]                       # tools may not write these
//! human_only_status = { Requirement = ["approved"], ADR = ["accepted"] }
//! human_only_answers = true                                   # PlanningItem questions are answered by a person
//! require_before_done = ["validate", "evidence"]             # before an agent sets a PlanningItem done
//! sidecar_writers = ["ingest-results"]                        # commands that may still write `.syscribe/**` when it is protected
//! sidecar_audit = "exempt"                                    # "exempt" (default) or "command": how the audit treats those commits
//! require_by = true                                           # every model-writing command names its actor
//! actors = ["agent-*", "*[bot]"]                              # git authors that count as agents in the audit
//! audit_limit = 200                                           # how many recent commits `validate` inspects
//! claim_ttl = "24h"                                           # a PlanningItem claim expires this long after claimedAt (GH #485)
//! ```
//!
//! The policy is a guard rail for automated editors, not a security boundary: a person who needs to act
//! edits the file, or runs the command with `--as-human`. [`Policy::check_status`] and
//! [`Policy::check_path`] are the checks the writers call; [`audit`] reads git history for changes that
//! reached the files by another route.

use crate::element::{ElementType, RawElement};
use crate::questions::Question;
use crate::validator::{Finding, Severity};
use std::collections::BTreeMap;
use std::path::Path;

const KNOWN_KEYS: &[&str] = &["protected_paths", "human_only_status", "human_only_answers", "require_before_done", "require_by", "actors", "audit_limit", "sidecar_writers", "sidecar_audit", "claim_ttl"];
const BEFORE_DONE: &[&str] = &["validate", "evidence"];
const DEFAULT_AUDIT_LIMIT: usize = 200;

/// How the audit (`W760`) treats a commit of the evidence sidecar when `sidecar_writers` is set (GH #469).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SidecarAudit {
    /// Never report the sidecar: git cannot tell a listed command's write from a hand edit (the default).
    #[default]
    Exempt,
    /// Report it unless the commit's `Syscribe-Command` names a listed writer, so a hand edit committed with plain
    /// git is caught, and a pipeline must commit the ingest with `--commit`.
    Command,
}

#[derive(Debug, Clone, Default)]
pub struct Policy {
    /// Repository-relative globs a tool-driven change may not touch.
    pub protected_paths: Vec<String>,
    /// Element type -> statuses only a person sets.
    pub human_only_status: BTreeMap<String, Vec<String>>,
    /// Every PlanningItem question is answered by a person unless it says `answerBy: any` (GH #457).
    pub human_only_answers: bool,
    /// `validate` and/or `evidence`: required before an agent sets a PlanningItem `done`.
    pub require_before_done: Vec<String>,
    /// Commands that may write the evidence sidecar (`<model>/.syscribe/**`) although a `protected_paths` glob
    /// covers it, so recorded evidence is not hand-editable by an agent yet an automated ingest still works (GH #469).
    pub sidecar_writers: Vec<String>,
    /// How the audit treats a commit of that sidecar (`sidecar_audit`); default `exempt`.
    pub sidecar_audit: SidecarAudit,
    /// Where the run records live when `[results] runs_dir` moved them out of `.syscribe/runs` (absolute): part of the
    /// evidence sidecar, so `sidecar_writers` and `sidecar_audit` cover it too (GH #471).
    pub runs_dir: Option<std::path::PathBuf>,
    /// Every model-writing command must carry `--by` (or `--as-human`).
    pub require_by: bool,
    /// Globs on a git author that mark a commit as agent-made, for the audit.
    pub actors: Vec<String>,
    pub audit_limit: usize,
    /// `claim_ttl` in seconds, when set and well-formed: how long a `claim` holds an item (GH #485,
    /// [`crate::claim_lease`]). `None` is the default of 24h.
    pub claim_ttl: Option<i64>,
    /// Malformed entries, ignored; reported as `W762`.
    pub problems: Vec<String>,
}

/// A rule that stopped a change, and how a person can proceed.
#[derive(Debug, Clone)]
pub struct Refusal {
    pub rule: &'static str,
    pub message: String,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "refused by [agents] {}: {}", self.rule, self.message)
    }
}

const HOW_A_PERSON_PROCEEDS: &str = "a person can edit the file directly, or run the command with --as-human";

fn string_list(v: &toml::Value, key: &str, problems: &mut Vec<String>) -> Vec<String> {
    match v.as_array() {
        Some(a) => {
            let mut out = Vec::new();
            for item in a {
                match item.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    Some(s) => out.push(s.to_string()),
                    None => problems.push(format!("[agents] {key}: every entry must be a non-empty string")),
                }
            }
            out
        }
        None => {
            problems.push(format!("[agents] {key} must be a list of strings"));
            Vec::new()
        }
    }
}

/// The `[agents]` policy of `<model_root>/.syscribe.toml`, or `None` when the table is absent (the feature is
/// opt-in). Malformed entries are ignored one by one and listed in [`Policy::problems`].
pub fn load(model_root: &Path) -> Option<Policy> {
    let text = std::fs::read_to_string(model_root.join(".syscribe.toml")).ok()?;
    let doc: toml::Value = toml::from_str(&text).ok()?;
    let t = doc.get("agents")?.as_table()?;
    let mut p = Policy { audit_limit: DEFAULT_AUDIT_LIMIT, ..Default::default() };
    let results = crate::run_history::ResultsSettings::load(model_root);
    if results.runs_dir_custom {
        p.runs_dir = Some(results.runs_dir);
    }
    for (k, v) in t {
        match k.as_str() {
            "protected_paths" => p.protected_paths = string_list(v, k, &mut p.problems),
            "actors" => p.actors = string_list(v, k, &mut p.problems),
            "sidecar_writers" => p.sidecar_writers = string_list(v, k, &mut p.problems),
            "sidecar_audit" => match v.as_str() {
                Some("exempt") => p.sidecar_audit = SidecarAudit::Exempt,
                Some("command") => p.sidecar_audit = SidecarAudit::Command,
                _ => p.problems.push("[agents] sidecar_audit must be \"exempt\" or \"command\" (using \"exempt\")".to_string()),
            },
            "require_before_done" => {
                for r in string_list(v, k, &mut p.problems) {
                    if BEFORE_DONE.contains(&r.as_str()) {
                        p.require_before_done.push(r);
                    } else {
                        p.problems.push(format!("[agents] require_before_done: unknown requirement `{r}` (expected {})", BEFORE_DONE.join(", ")));
                    }
                }
            }
            "require_by" => match v.as_bool() {
                Some(b) => p.require_by = b,
                None => p.problems.push("[agents] require_by must be true or false".to_string()),
            },
            "human_only_answers" => match v.as_bool() {
                Some(b) => p.human_only_answers = b,
                None => p.problems.push("[agents] human_only_answers must be true or false".to_string()),
            },
            "claim_ttl" => match crate::claim_lease::parse_value(v) {
                Ok(secs) => p.claim_ttl = Some(secs),
                Err(m) => p.problems.push(m),
            },
            "audit_limit" => match v.as_integer().filter(|n| *n > 0) {
                Some(n) => p.audit_limit = n as usize,
                None => p.problems.push("[agents] audit_limit must be a positive integer".to_string()),
            },
            "human_only_status" => match v.as_table() {
                Some(tbl) => {
                    for (ty, statuses) in tbl {
                        // `ElementType` has a catch-all for names it does not know; a typo'd type would
                        // otherwise be accepted and protect nothing.
                        let et = serde_json::from_value::<ElementType>(serde_json::Value::String(ty.clone())).unwrap_or(ElementType::Unknown);
                        if et == ElementType::Unknown {
                            p.problems.push(format!("[agents] human_only_status: `{ty}` is not an element type"));
                            continue;
                        }
                        let mut ok = Vec::new();
                        for s in string_list(statuses, &format!("human_only_status.{ty}"), &mut p.problems) {
                            // A status the type does not have could never match: almost certainly a typo.
                            match crate::hints::status_vocabulary(&et) {
                                Some(vocab) if !vocab.contains(&s.as_str()) => p.problems.push(format!(
                                    "[agents] human_only_status.{ty}: `{s}` is not a {ty} status (expected {})",
                                    vocab.join(", ")
                                )),
                                _ => ok.push(s),
                            }
                        }
                        if !ok.is_empty() {
                            p.human_only_status.insert(ty.clone(), ok);
                        }
                    }
                }
                None => p.problems.push("[agents] human_only_status must be a table of element type -> statuses".to_string()),
            },
            other => p.problems.push(format!("[agents] unknown key `{other}` (known: {})", KNOWN_KEYS.join(", "))),
        }
    }
    Some(p)
}

impl Policy {
    /// The `protected_paths` glob that matches any spelling in `candidates`, if one does.
    pub fn protecting_pattern(&self, candidates: &[String]) -> Option<&str> {
        self.protected_paths
            .iter()
            .find(|pat| candidates.iter().any(|c| crate::annotations::glob_match(pat, c.trim_start_matches("./"))))
            .map(String::as_str)
    }

    /// A change by an agent may not touch `path`. `candidates` are the same path spelled relative to the
    /// repository and to the model root; any of them matching a protected glob refuses it.
    pub fn check_path(&self, candidates: &[String]) -> Result<(), Refusal> {
        self.check_path_for(candidates, candidates.iter().any(|c| looks_like_sidecar(c)))
    }

    /// [`Self::check_path`] when the caller already knows whether the file is part of the evidence sidecar (the write
    /// guard does, and it alone knows a moved `[results] runs_dir`).
    pub fn check_path_for(&self, candidates: &[String], is_sidecar: bool) -> Result<(), Refusal> {
        match self.protecting_pattern(candidates) {
            Some(pat) => {
                let mut message = format!("`{}` is protected (`{pat}`); {HOW_A_PERSON_PROCEEDS}.", candidates.first().map(String::as_str).unwrap_or(""));
                // An agent that hits this on recorded evidence is told how a person lets an automated ingest through.
                if is_sidecar {
                    if self.sidecar_writers.is_empty() {
                        message.push_str(" This is the evidence sidecar: to let an automated `ingest-results` write it while it stays protected from every other writer, a person adds `sidecar_writers = [\"ingest-results\"]` under `[agents]` in `.syscribe.toml` (`syscribe help policy`).");
                    } else {
                        message.push_str(&format!(" This is the evidence sidecar: only {} may write it ([agents] sidecar_writers).", self.sidecar_writers.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(", ")));
                    }
                }
                Err(Refusal { rule: "protected_paths", message })
            }
            None => Ok(()),
        }
    }

    /// An agent may not set `element_type`'s status to `status`.
    pub fn check_status(&self, element_type: &str, status: &str) -> Result<(), Refusal> {
        match self.human_only_status.get(element_type) {
            Some(list) if list.iter().any(|s| s == status) => Err(Refusal {
                rule: "human_only_status",
                message: format!("a {element_type} is set to `{status}` by a person; {HOW_A_PERSON_PROCEEDS}."),
            }),
            _ => Ok(()),
        }
    }

    /// The refusal for `require_by`: a model-writing command named no actor.
    pub fn actor_required() -> Refusal {
        Refusal {
            rule: "require_by",
            message: "this project requires every model-writing command to name its actor: pass --by <actor>, or --as-human if you are a person.".to_string(),
        }
    }

    /// An agent may not create a PlanningItem that is already `done` without the evidence `require_before_done`
    /// asks for — otherwise `create` would be a way round the rule that `set status=done` is held to.
    pub fn check_created_done(&self, element_type: &str, status: &str, has_evidence: bool) -> Result<(), Refusal> {
        if self.require_before_done.is_empty() || element_type != "PlanningItem" || status != "done" || has_evidence {
            return Ok(());
        }
        Err(Refusal {
            rule: "require_before_done",
            message: "an item is created `done` only with resolving `evidence`, as it is marked done only with it (an item with none raises E719).".to_string(),
        })
    }

    /// `require_before_done`: setting a PlanningItem `done` needs the listed conditions to hold. Judged on a
    /// candidate copy of `elements` with only the status changed: `evidence` needs the item to raise no `E719`;
    /// `validate` needs the change to introduce no error anywhere. A write that changes more than the status
    /// (evidence and status together, GH #597) is judged with [`Self::check_done_after`] on the model it leaves.
    pub fn check_before_done(&self, elements: &[RawElement], config: &crate::config::ValidateConfig, qname: &str, new_status: &str) -> Result<(), Refusal> {
        if new_status != "done" || self.require_before_done.is_empty() {
            return Ok(());
        }
        let mut candidate: Vec<RawElement> = elements.to_vec();
        if let Some(c) = candidate.iter_mut().find(|e| e.qualified_name == qname) {
            c.frontmatter.status = Some(new_status.to_string());
        }
        self.check_done_after(elements, &candidate, config, qname)
    }

    /// `require_before_done` judged on `after`, the model as the write leaves it (GH #597): the PlanningItem
    /// `qname` there, with every field the write set — so an update that supplies the evidence and `status: done`
    /// together is judged with that evidence. Nothing to check unless the item is a PlanningItem that is `done` in
    /// `after`. `before` is the model the write starts from (for `validate`: only errors the write adds count).
    pub fn check_done_after(&self, before: &[RawElement], after: &[RawElement], config: &crate::config::ValidateConfig, qname: &str) -> Result<(), Refusal> {
        if self.require_before_done.is_empty() {
            return Ok(());
        }
        let Some(target) = after.iter().find(|e| e.qualified_name == qname) else { return Ok(()) };
        if target.frontmatter.element_type != Some(ElementType::PlanningItem) || target.frontmatter.status.as_deref() != Some("done") {
            return Ok(());
        }
        let found = crate::validator::validate_with_config(after, config).findings;
        if self.require_before_done.iter().any(|r| r == "evidence") && found.iter().any(|f| f.code == "E719" && f.file == target.file_path) {
            return Err(Refusal {
                rule: "require_before_done",
                message: format!(
                    "`evidence` is required before an item is done, and {} has no proof: {} (E719).",
                    label(target),
                    crate::planning_evidence::missing_proof(target)
                ),
            });
        }
        // GH #624 (REQ-TRS-PLANITEM-017 #policy): an item that declares acceptance criteria is done only with every
        // one met (E737), as it is done only with proof (E719).
        if self.require_before_done.iter().any(|r| r == "evidence") {
            if let Some(f) = found.iter().find(|f| f.code == "E737" && f.file == target.file_path) {
                return Err(Refusal {
                    rule: "require_before_done",
                    message: format!("`evidence` is required before an item is done, and {} does not meet its acceptance criteria: {} (E737).", label(target), f.message),
                });
            }
        }
        if self.require_before_done.iter().any(|r| r == "validate") {
            let earlier = crate::validator::validate_with_config(before, config).findings;
            let known: std::collections::HashSet<(&str, &str, &str)> = earlier.iter().map(|f| (f.code, f.file.as_str(), f.message.as_str())).collect();
            let new: Vec<&Finding> = found.iter().filter(|f| f.severity == Severity::Error && !known.contains(&(f.code, f.file.as_str(), f.message.as_str()))).collect();
            if !new.is_empty() {
                return Err(Refusal {
                    rule: "require_before_done",
                    message: format!(
                        "`validate` must pass before an item is done, and this change introduces {} error(s): {}.",
                        new.len(),
                        new.iter().take(3).map(|f| format!("{} {}", f.code, f.file)).collect::<Vec<_>>().join("; ")
                    ),
                });
            }
        }
        Ok(())
    }

    /// `require_before_done` for a write to an item that is already `done` and stays `done` (GH #603): the write
    /// may not remove or waive the proof the item was accepted with. Refused when the PlanningItem `qname` is `done`
    /// in both `before` and `after` and `after` raises an `E719` on it that `before` did not — under `evidence`, and
    /// under `validate` (the new `E719` is an error the change introduces). An item that already had no proof is not
    /// refused for an unrelated write: that write is not what lost it.
    pub fn check_done_kept(&self, before: &[RawElement], after: &[RawElement], config: &crate::config::ValidateConfig, qname: &str) -> Result<(), Refusal> {
        if self.require_before_done.is_empty() {
            return Ok(());
        }
        let done = |els: &[RawElement]| -> Option<RawElement> {
            els.iter()
                .find(|e| e.qualified_name == qname && e.frontmatter.element_type == Some(ElementType::PlanningItem) && e.frontmatter.status.as_deref() == Some("done"))
                .cloned()
        };
        let (Some(_), Some(target)) = (done(before), done(after)) else { return Ok(()) };
        let after_found = crate::validator::validate_with_config(after, config).findings;
        let before_found = crate::validator::validate_with_config(before, config).findings;
        let has = |found: &[Finding], code: &str| found.iter().any(|f| f.code == code && f.file == target.file_path);
        // GH #624: nor may it remove or waive the evidence an acceptance criterion was met with (E737).
        if has(&after_found, "E737") && !has(&before_found, "E737") {
            let rule = if self.require_before_done.iter().any(|r| r == "evidence") { "`evidence`" } else { "`validate`" };
            let msg = after_found.iter().find(|f| f.code == "E737" && f.file == target.file_path).map(|f| f.message.clone()).unwrap_or_default();
            return Err(Refusal {
                rule: "require_before_done",
                message: format!(
                    "{} is already done, and {rule} is required of a done item: this change would leave an acceptance criterion unmet: {msg} (E737). Keep the evidence that meets it, or set another status first.",
                    label(&target)
                ),
            });
        }
        if !has(&after_found, "E719") || has(&before_found, "E719") {
            return Ok(());
        }
        let rule = if self.require_before_done.iter().any(|r| r == "evidence") { "`evidence`" } else { "`validate`" };
        Err(Refusal {
            rule: "require_before_done",
            message: format!(
                "{} is already done, and {rule} is required of a done item: this change would leave it with no proof: {} (E719). Keep a non-waived, resolving `evidence:` entry, or set another status first.",
                label(&target),
                crate::planning_evidence::missing_proof(&target)
            ),
        })
    }

    /// The rules in plain words, for `agent-guide`, the MCP instructions and `syscribe policy`.
    pub fn describe(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.require_by {
            out.push("Every model-writing command must name its actor with `--by <actor>` (a person says `--as-human`).".to_string());
        }
        if !self.protected_paths.is_empty() {
            out.push(format!("Tools must not write protected paths: {}.", self.protected_paths.iter().map(|p| format!("`{p}`")).collect::<Vec<_>>().join(", ")));
        }
        if !self.protected_paths.is_empty() && !self.sidecar_writers.is_empty() {
            let place = match &self.runs_dir {
                Some(d) => format!("`.syscribe/**` and the run records under `{}`", d.display()),
                None => "`.syscribe/**`".to_string(),
            };
            out.push(format!("Only {} may write the evidence sidecar ({place}) despite those protected paths; record results with that command, never by editing the sidecar.", self.sidecar_writers.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(", ")));
            if self.sidecar_audit == SidecarAudit::Command {
                out.push(format!("When you commit recorded results, commit them with `--commit` on that command (it records the command in the commit): `validate` reports a commit of the sidecar that was not made by {} as `W760`.", self.sidecar_writers.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(" or ")));
            }
        }
        for (ty, statuses) in &self.human_only_status {
            out.push(format!("Only a person sets a {ty} to {}.", statuses.iter().map(|s| format!("`{s}`")).collect::<Vec<_>>().join(" or ")));
        }
        if self.human_only_answers {
            out.push("Only a person answers a PlanningItem question, unless the question says `answerBy: any`: record what you need decided with `question.add`, never `question.answer` it yourself (`questions --json` shows `answerBy` per question).".to_string());
        }
        if !self.require_before_done.is_empty() {
            out.push(format!("Before setting a PlanningItem `done`: {}.", self.require_before_done.iter().map(|r| match r.as_str() {
                "validate" => "the change must introduce no validation error",
                _ => "it must have resolving evidence",
            }).collect::<Vec<_>>().join(" and ")));
            out.push("A PlanningItem already `done` must keep that proof: a change that removes or waives its evidence is refused.".to_string());
        }
        // Unless every change must name its actor, an agent that forgets `--by` is simply not bound.
        if !out.is_empty() && !self.require_by {
            out.push("These rules bind a change that names its actor: always pass `--by <you>` (the project can set `require_by` to make that mandatory).".to_string());
        }
        // A lease applies to everyone, so it does not take part in the note above.
        if let Some(ttl) = self.claim_ttl {
            out.push(format!("A PlanningItem claim expires {} after its `claimedAt`; re-run `claim` to keep a longer task, and expect another agent's `claim` to take over an expired one.", crate::claim_lease::format_ttl(ttl)));
        }
        out
    }
}

fn label(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

// ── Questions reserved to a person (GH #457, `REQ-TRS-AGENTPOL-004`) ─────────────────────────────────────

/// Does the project reserve every question to a person by default (`[agents] human_only_answers = true`)?
/// A question's own `answerBy:` always wins over this default.
pub fn default_human(policy: Option<&Policy>) -> bool {
    policy.is_some_and(|p| p.human_only_answers)
}

/// The fields that record an answer, as one comparable value.
fn answer_state(q: &Question) -> (bool, Option<&str>, Option<&str>, Option<&str>) {
    (q.status == "answered", q.answer.as_deref(), q.answered_by.as_deref(), q.answered_at.as_deref())
}

/// An agent's change from `before` to `after` may not answer a reserved question: set its `answer`,
/// `answeredBy` or `answeredAt`, or move it to `answered`. Nor may it lift a reservation (turn a reserved
/// question into one anybody may answer) — otherwise one write could unreserve and answer. Questions are
/// matched by their item's stable id and their own id, so a move of the item is not mistaken for a new
/// answer. Reopening or deleting a question, or editing its text, is not answering it.
pub fn check_answer_change(before: &[Question], after: &[Question], default_human: bool) -> Result<(), Refusal> {
    for a in after {
        let b = before.iter().find(|b| b.item == a.item && b.id == a.id);
        let was_reserved = b.is_some_and(|b| b.reserved(default_human));
        if !(was_reserved || a.reserved(default_human)) {
            continue;
        }
        let why = match a.answer_by.as_deref().or(b.and_then(|b| b.answer_by.as_deref())) {
            Some(v) => format!("`answerBy: {v}`"),
            None => "[agents] human_only_answers".to_string(),
        };
        if was_reserved && !a.reserved(default_human) {
            return Err(Refusal {
                rule: "human_only_answers",
                message: format!("{} is answered by a person ({why}), and an agent may not lift that reservation; {HOW_A_PERSON_PROCEEDS}.", a.reference()),
            });
        }
        let now = answer_state(a);
        let then = b.map(answer_state).unwrap_or((false, None, None, None));
        let answers = (now.0 && !then.0) || (now != then && (now.1.is_some() || now.2.is_some() || now.3.is_some()));
        if answers {
            return Err(Refusal {
                rule: "human_only_answers",
                message: format!(
                    "{} is answered by a person ({why}); an agent may record what it needs decided but not the answer — {HOW_A_PERSON_PROCEEDS}.",
                    a.reference()
                ),
            });
        }
    }
    Ok(())
}

/// [`check_answer_change`] on the text of one file before (`None`: a new file) and after a write. Anything
/// that is not a PlanningItem passes.
pub fn check_answer_content(policy: Option<&Policy>, old: Option<&str>, new: &str) -> Result<(), Refusal> {
    let after = crate::questions::parse_content(new);
    if after.is_empty() {
        return Ok(());
    }
    let before = old.map(crate::questions::parse_content).unwrap_or_default();
    check_answer_change(&before, &after, default_human(policy))
}

/// Who wrote a question's current answer, from the git history of the item's file (#443: git is the change
/// log). `agent` follows the audit's rule: a `Syscribe-Actor` trailer without `Syscribe-As: human`, or an
/// author matching `[agents] actors`.
#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AnswerProvenance {
    /// The `Syscribe-Actor`, else the commit author.
    pub by: String,
    pub agent: bool,
    /// The commit's author date (ISO 8601).
    pub at: String,
    /// The short commit id.
    pub commit: String,
}

const RS: char = '\u{1e}';
const US: char = '\u{1f}';

/// For every answered question selected by `want`, the commit that last changed its answer — keyed by
/// (item, question id). A question is left out when that cannot be told: the model is not in git, the
/// answer in the working tree differs from the last commit (the latest write is not recorded yet), or no
/// commit within `audit_limit` changed it.
pub fn answer_provenance(
    model_root: &Path,
    elements: &[RawElement],
    policy: Option<&Policy>,
    want: impl Fn(&Question) -> bool,
) -> std::collections::HashMap<(String, String), AnswerProvenance> {
    let mut out = std::collections::HashMap::new();
    let per_item: Vec<(&RawElement, Vec<Question>)> = elements
        .iter()
        .filter(|e| e.frontmatter.element_type == Some(ElementType::PlanningItem))
        .map(|e| (e, crate::questions::parse(e).0.into_iter().filter(|q| q.answer.is_some() && want(q)).collect::<Vec<_>>()))
        .filter(|(_, qs)| !qs.is_empty())
        .collect();
    if per_item.is_empty() {
        return out;
    }
    let Ok(abs) = std::fs::canonicalize(model_root) else { return out };
    let Some(root) = crate::config::detect_git_root(&abs) else { return out };
    let limit = policy.map(|p| p.audit_limit).unwrap_or(DEFAULT_AUDIT_LIMIT).to_string();
    let actors: &[String] = policy.map(|p| p.actors.as_slice()).unwrap_or(&[]);
    for (e, qs) in per_item {
        let file = std::fs::canonicalize(&e.file_path).unwrap_or_else(|_| Path::new(&e.file_path).to_path_buf());
        let Ok(rel) = file.strip_prefix(&root).map(|r| r.to_string_lossy().replace('\\', "/")) else { continue };
        let at = |rev: &str| git(&root, &["show", &format!("{rev}:{rel}")]).map(|c| crate::questions::parse_content(&c)).unwrap_or_default();
        let head = at("HEAD");
        let find = |list: &[Question], id: &str| list.iter().find(|q| q.id == id).map(|q| answer_state(q)).map(|(a, b, c, d)| (a, b.map(String::from), c.map(String::from), d.map(String::from)));
        // Only answers already committed can be attributed.
        let mut pending: Vec<&Question> = qs.iter().filter(|q| find(&head, &q.id) == find(std::slice::from_ref(*q), &q.id)).collect();
        if pending.is_empty() {
            continue;
        }
        let Some(log) = git(&root, &["log", &format!("--format={RS}%H{US}%h{US}%an{US}%aI{US}%B{US}"), "-n", &limit, "--", &rel]) else { continue };
        for rec in log.split(RS).filter(|r| !r.trim().is_empty()) {
            if pending.is_empty() {
                break;
            }
            let f: Vec<&str> = rec.split(US).collect();
            if f.len() < 5 {
                continue;
            }
            let (new, old) = (at(f[0]), at(&format!("{}^", f[0])));
            pending.retain(|q| {
                if find(&new, &q.id) == find(&old, &q.id) {
                    return true;
                }
                let agent = commit_agent(actors, f[2], f[4]);
                // `by` is the actor named in the trailer even on a `Syscribe-As: human` commit.
                let by = agent.clone().or_else(|| trailer(f[4], "Syscribe-Actor")).unwrap_or_else(|| f[2].to_string());
                out.insert((q.item.clone(), q.id.clone()), AnswerProvenance { by, agent: agent.is_some(), at: f[3].to_string(), commit: f[1].to_string() });
                false
            });
        }
    }
    out
}

/// `W323`: a question reserved to a person carries an answer an agent wrote — its `answeredBy` matches
/// `[agents] actors`, or the git history shows the commit that last changed the answer was an agent's. Only
/// reserved questions are looked at (so nothing runs without a policy or an `answerBy: human`); an answer
/// whose writer cannot be told raises nothing.
pub fn answer_audit(model_root: &Path, elements: &[RawElement], policy: Option<&Policy>) -> Vec<Finding> {
    let d = default_human(policy);
    let actors: &[String] = policy.map(|p| p.actors.as_slice()).unwrap_or(&[]);
    let mut out = Vec::new();
    let reserved = |q: &Question| q.reserved(d);
    let mut by_field: std::collections::HashSet<(String, String)> = Default::default();
    for e in elements {
        for q in crate::questions::parse(e).0.into_iter().filter(|q| q.answer.is_some() && reserved(q)) {
            if let Some(who) = q.answered_by.as_deref().filter(|w| actors.iter().any(|g| crate::annotations::glob_match(g, w))) {
                out.push(warning(
                    "W323",
                    &e.file_path,
                    format!(
                        "{} is answered by a person, but `answeredBy: {who}` is an agent ([agents] actors) — have a person confirm or replace the answer (`set {} question.answer {} text=… --as-human`)",
                        q.reference(),
                        q.item,
                        q.id
                    ),
                ));
                by_field.insert((q.item.clone(), q.id.clone()));
            }
        }
    }
    let prov = answer_provenance(model_root, elements, policy, |q| reserved(q));
    for e in elements {
        for q in crate::questions::parse(e).0 {
            let key = (q.item.clone(), q.id.clone());
            if by_field.contains(&key) {
                continue;
            }
            if let Some(p) = prov.get(&key).filter(|p| p.agent) {
                out.push(warning(
                    "W323",
                    &e.file_path,
                    format!(
                        "{} is answered by a person, but its answer was written by an agent ({} in commit {}) — have a person confirm or replace the answer (`set {} question.answer {} text=… --as-human`)",
                        q.reference(),
                        p.by,
                        p.commit,
                        q.item,
                        q.id
                    ),
                ));
            }
        }
    }
    out
}

fn trailer(body: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}: ");
    body.lines().rev().find_map(|l| l.strip_prefix(&prefix)).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let o = std::process::Command::new("git").arg("-C").arg(root).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// For each (commit, file) in the recent history, the values of the `status:` lines its diff adds.
fn added_statuses(root: &Path, scope: &str, limit: &str) -> std::collections::HashMap<(String, String), Vec<String>> {
    let mut map: std::collections::HashMap<(String, String), Vec<String>> = Default::default();
    let Some(patch) = git(root, &["log", "-p", "-U0", "--no-color", "--no-renames", "--format=\u{1e}%H", "-n", limit, "--", scope]) else { return map };
    for rec in patch.split('\u{1e}').filter(|r| !r.trim().is_empty()) {
        let mut lines = rec.lines();
        let Some(hash) = lines.next().map(str::trim) else { continue };
        let mut file: Option<&str> = None;
        for l in lines {
            if let Some(p) = l.strip_prefix("+++ b/") {
                file = Some(p.trim());
            } else if let (Some(v), Some(f)) = (l.strip_prefix("+status:"), file) {
                let v = v.split('#').next().unwrap_or("").trim().trim_matches(['"', '\'']).to_string();
                map.entry((hash.to_string(), f.to_string())).or_default().push(v);
            }
        }
    }
    map
}

fn warning(code: &'static str, file: &str, message: String) -> Finding {
    Finding { code, file: file.to_string(), message, severity: Severity::Warning }
}

/// `W762` for each malformed `[agents]` entry, and — from the recent git history of the model — `W760` where an
/// agent-made commit changed a protected path and `W761` where one set a human-only status. A commit is
/// agent-made when it carries a `Syscribe-Actor` trailer (and no `Syscribe-As: human`), or its author matches
/// `actors`. These are the violations that reached the files by a route the writers' own checks did not see.
pub fn audit(model_root: &Path, policy: &Policy) -> Vec<Finding> {
    audit_inner(model_root, policy)
}

/// Is `rel` (relative to the model root) a file the evidence-sidecar writers produce: under `.syscribe/`, other than
/// the `scripts/` tooling? The same set `sidecar_writers` lets a listed command write.
pub fn is_sidecar_path(rel: &str) -> bool {
    rel.strip_prefix(".syscribe/").is_some_and(|r| !r.is_empty() && r.split('/').next() != Some("scripts"))
}

/// `is_sidecar_path` for a path spelled relative to the repository or to the model root (`model/.syscribe/results.json`).
fn looks_like_sidecar(path: &str) -> bool {
    let p = path.trim_start_matches("./");
    let start = if p.starts_with(".syscribe/") { Some(0) } else { p.find("/.syscribe/").map(|i| i + 1) };
    start.is_some_and(|i| is_sidecar_path(&p[i..]))
}

/// Who made a commit, when it is an agent's: the `Syscribe-Actor` trailer, else the author. A commit is an agent's
/// when its message carries a `Syscribe-Actor` trailer, or its author name matches one of `actors`, unless the
/// message says `Syscribe-As: human`. The one rule the `W760`/`W761` audit, answer provenance (`W323`) and the
/// commit-time backstop (`check-staged --commit-msg`, GH #485) apply, so they cannot disagree.
pub fn commit_agent(actors: &[String], author: &str, message: &str) -> Option<String> {
    if trailer(message, "Syscribe-As").as_deref() == Some("human") {
        return None;
    }
    let actor = trailer(message, "Syscribe-Actor");
    let by_author = actors.iter().any(|g| crate::annotations::glob_match(g, author));
    if actor.is_none() && !by_author {
        return None;
    }
    Some(actor.unwrap_or_else(|| author.to_string()))
}

/// The command a tool commit records (`Syscribe-Command: ingest-results <args>`): its first word.
pub fn commit_command(message: &str) -> Option<String> {
    trailer(message, "Syscribe-Command").and_then(|c| c.split_whitespace().next().map(str::to_string))
}

/// Where the model and a moved `[results] runs_dir` sit inside the repository, as git spells paths: what
/// [`Policy::protected_change`] needs to judge a path of a commit.
#[derive(Debug, Clone)]
pub struct CommitScope {
    /// The repository root.
    pub git_root: std::path::PathBuf,
    /// The model directory relative to the repository, `/`-terminated (empty at the root).
    pub model_prefix: String,
    /// A moved `[results] runs_dir` inside the repository, `/`-terminated.
    pub runs_prefix: Option<String>,
}

impl CommitScope {
    /// The scope of the model at `model_root`; `None` outside a git repository.
    pub fn of(model_root: &Path, policy: &Policy) -> Option<CommitScope> {
        let abs = std::fs::canonicalize(model_root).ok()?;
        let git_root = crate::config::detect_git_root(&abs)?;
        let rel = abs.strip_prefix(&git_root).unwrap_or(Path::new("")).to_string_lossy().replace('\\', "/");
        let model_prefix = if rel.is_empty() { String::new() } else { format!("{rel}/") };
        let runs_prefix = policy.runs_dir.as_ref().and_then(|d| d.strip_prefix(&git_root).ok()).map(|r| format!("{}/", r.to_string_lossy().replace('\\', "/")));
        Some(CommitScope { git_root, model_prefix, runs_prefix })
    }

    /// The model directory relative to the repository, without the trailing `/` (`"."` at the root).
    pub fn model_rel(&self) -> String {
        let r = self.model_prefix.trim_end_matches('/');
        if r.is_empty() { ".".to_string() } else { r.to_string() }
    }
}

/// A protected path an agent's commit changed: the glob that protects it, and whether it is the evidence sidecar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtectedChange {
    pub pattern: String,
    pub sidecar: bool,
}

impl Policy {
    /// Does an agent's commit that changes `path` (repository-relative, as git spells it) touch a protected path?
    /// `command` is the commit's `Syscribe-Command` ([`commit_command`]). The path is matched in both spellings, and
    /// the evidence sidecar is exempt as `sidecar_writers`/`sidecar_audit` say: under `exempt` (the default) it is
    /// never reported, because git cannot tell a listed command's write from a hand edit; under `command` it is
    /// reported unless a listed writer made the commit.
    pub fn protected_change(&self, scope: &CommitScope, path: &str, command: Option<&str>) -> Option<ProtectedChange> {
        let mp = scope.model_prefix.as_str();
        let spellings = [path.to_string(), path.strip_prefix(mp).unwrap_or(path).to_string()];
        let in_runs_dir = scope.runs_prefix.as_ref().is_some_and(|p| path.starts_with(p.as_str()));
        let is_sidecar = !self.sidecar_writers.is_empty() && (path.strip_prefix(mp).is_some_and(is_sidecar_path) || in_runs_dir);
        let by_writer = command.is_some_and(|c| self.sidecar_writers.iter().any(|w| w == c));
        let exempt = is_sidecar && (self.sidecar_audit == SidecarAudit::Exempt || by_writer);
        if exempt {
            return None;
        }
        self.protecting_pattern(&spellings).map(|pat| ProtectedChange { pattern: pat.to_string(), sidecar: is_sidecar })
    }
}

fn audit_inner(model_root: &Path, policy: &Policy) -> Vec<Finding> {
    let mut out: Vec<Finding> = policy.problems.iter().map(|m| warning("W762", ".syscribe.toml", m.clone())).collect();
    if policy.protected_paths.is_empty() && policy.human_only_status.is_empty() {
        return out;
    }
    let Some(cs) = CommitScope::of(model_root, policy) else { return out };
    let root = cs.git_root.clone();
    let limit = policy.audit_limit.to_string();
    let scope = cs.model_rel();
    // The model, and a moved runs directory when it is outside it: a commit touching only that is not in the model's
    // history, so it must be named or the audit would never see it.
    let runs_scope = cs.runs_prefix.as_ref().map(|p| p.trim_end_matches('/').to_string()).filter(|p| scope != "." && !(p.as_str() == scope || p.starts_with(&format!("{scope}/"))));
    let mut log_args: Vec<&str> = vec!["log", "--format=\u{1e}%H\u{1f}%an\u{1f}%B\u{1f}", "--name-status", "--no-renames", "-n", &limit, "--", &scope];
    if let Some(r) = &runs_scope {
        log_args.push(r);
    }
    let Some(log) = git(&root, &log_args) else {
        return out;
    };
    // A file's content is only worth reading when the commit's own diff adds a `status:` line carrying a
    // status somebody has reserved for a person: one `git log -p` finds those, instead of reading every file.
    let reserved: std::collections::BTreeSet<&str> = policy.human_only_status.values().flatten().map(String::as_str).collect();
    let added = if reserved.is_empty() { Default::default() } else { added_statuses(&root, &scope, &limit) };
    for rec in log.split('\u{1e}').filter(|r| !r.trim().is_empty()) {
        let f: Vec<&str> = rec.split('\u{1f}').collect();
        if f.len() < 4 {
            continue;
        }
        let (full, author, body, files) = (f[0], f[1], f[2], f[3]);
        let hash = &full[..full.len().min(7)];
        let Some(who) = commit_agent(&policy.actors, author, body) else { continue };
        let command = commit_command(body);
        for line in files.lines().filter(|l| !l.trim().is_empty()) {
            let mut parts = line.split('\t');
            let (Some(status), Some(path)) = (parts.next(), parts.next()) else { continue };
            if let Some(hit) = policy.protected_change(&cs, path, command.as_deref()) {
                let mut message = format!("{path} was changed in commit {hash} by {who}, although [agents] protected_paths protects it (`{}`).", hit.pattern);
                if hit.sidecar {
                    message.push_str(" It is the evidence sidecar and `sidecar_audit = \"command\"` reports it unless a listed `sidecar_writers` command made the commit: commit an ingest with `--commit`, or set `sidecar_audit = \"exempt\"`.");
                }
                out.push(warning("W760", path, message));
            }
            let sets_reserved = added.get(&(full.to_string(), path.to_string())).is_some_and(|v| v.iter().any(|s| reserved.contains(s.as_str())));
            if status != "D" && path.ends_with(".md") && sets_reserved {
                let new = git(&root, &["show", &format!("{full}:{path}")]);
                let old = if status == "A" { None } else { git(&root, &["show", &format!("{full}^:{path}")]) };
                if let Some(c) = crate::modeldiff::change_between(path, old.as_deref(), new.as_deref()) {
                    if let Some((_, Some(to))) = &c.status {
                        if policy.check_status(&c.element_type, to).is_err() {
                            out.push(warning("W761", path, format!("{path}: a {} was set to `{to}` in commit {hash} by {who}; that status is for a person to set ([agents] human_only_status).", c.element_type)));
                        }
                    }
                }
            }
        }
    }
    out.dedup_by(|a, b| a.code == b.code && a.file == b.file && a.message == b.message);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(toml: &str) -> Policy {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("syscribe-agent-policy-{}-{}-{n}", std::process::id(), toml.len()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".syscribe.toml"), toml).unwrap();
        let p = load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        p.expect("an [agents] table")
    }

    #[test]
    fn no_table_means_no_policy() {
        let dir = std::env::temp_dir().join(format!("syscribe-agent-policy-none-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".syscribe.toml"), "[ids]\nmax_digits = 4\n").unwrap();
        assert!(load(&dir).is_none());
        assert!(load(&dir.join("missing")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_full_policy_loads() {
        let p = policy("[agents]\nprotected_paths = [\"model/Safety/**\"]\nhuman_only_status = { Requirement = [\"approved\"], ADR = [\"accepted\"] }\nrequire_before_done = [\"validate\", \"evidence\"]\nrequire_by = true\nactors = [\"agent-*\"]\naudit_limit = 50\n");
        assert!(p.problems.is_empty(), "{:?}", p.problems);
        assert_eq!((p.require_by, p.audit_limit), (true, 50));
        assert_eq!(p.human_only_status["Requirement"], ["approved"]);
        assert_eq!(p.require_before_done, ["validate", "evidence"]);
    }

    #[test]
    fn malformed_entries_are_ignored_one_by_one_and_reported() {
        let p = policy("[agents]\nprotected_paths = \"not a list\"\nhuman_only_status = { Requirement = [\"aproved\"], NotAType = [\"x\"], ADR = [\"accepted\"] }\nrequire_before_done = [\"tests\"]\nrequire_by = \"yes\"\naudit_limit = 0\nbogus = 1\n");
        assert_eq!(p.problems.len(), 7, "{:#?}", p.problems);
        assert!(p.problems.iter().any(|m| m.contains("`aproved` is not a Requirement status")), "a typo'd status is caught");
        assert!(p.problems.iter().any(|m| m.contains("`NotAType` is not an element type")));
        assert!(p.problems.iter().any(|m| m.contains("unknown key `bogus`")));
        // The good entry survives; the bad ones do nothing.
        assert_eq!(p.human_only_status["ADR"], ["accepted"]);
        assert!(p.protected_paths.is_empty() && p.require_before_done.is_empty() && !p.require_by);
        assert_eq!(p.audit_limit, DEFAULT_AUDIT_LIMIT);
    }

    #[test]
    fn sidecar_audit_defaults_to_exempt_and_a_bad_value_is_a_problem_not_a_grant() {
        assert_eq!(policy("[agents]\nrequire_by = true\n").sidecar_audit, SidecarAudit::Exempt);
        assert_eq!(policy("[agents]\nsidecar_audit = \"command\"\n").sidecar_audit, SidecarAudit::Command);
        let bad = policy("[agents]\nsidecar_audit = \"strict\"\n");
        assert_eq!(bad.sidecar_audit, SidecarAudit::Exempt);
        assert!(bad.problems.iter().any(|m| m.contains("sidecar_audit") && m.contains("exempt") && m.contains("command")), "{:?}", bad.problems);
        let wrong_type = policy("[agents]\nsidecar_audit = true\n");
        assert_eq!((wrong_type.sidecar_audit, wrong_type.problems.len()), (SidecarAudit::Exempt, 1));
    }

    #[test]
    fn sidecar_paths_are_recognised_in_either_spelling_and_scripts_are_not() {
        for p in [".syscribe/results.json", "model/.syscribe/results.json", "./.syscribe/results-history.json", "spec/.syscribe/mutation.json"] {
            assert!(looks_like_sidecar(p), "{p}");
        }
        for p in [".syscribe/scripts/x.rhai", "model/.syscribe/scripts/x.rhai", "model/Safety/REQ.md", ".syscribe/", "x.syscribe/results.json"] {
            assert!(!looks_like_sidecar(p), "{p}");
        }
    }

    #[test]
    fn protected_paths_match_in_either_spelling() {
        let p = policy("[agents]\nprotected_paths = [\"model/Safety/**\", \"**/secret.md\"]\n");
        assert!(p.check_path(&["model/Safety/Hazards/HE-1.md".into()]).is_err());
        assert!(p.check_path(&["model/Requirements/REQ-1.md".into(), "Requirements/REQ-1.md".into()]).is_ok());
        assert!(p.check_path(&["model/Other/secret.md".into()]).is_err(), "globstar");
        let e = p.check_path(&["model/Safety/X.md".into()]).unwrap_err();
        assert_eq!(e.rule, "protected_paths");
        assert!(e.to_string().contains("--as-human"), "it says how a person proceeds: {e}");
    }

    #[test]
    fn human_only_status_is_per_type() {
        let p = policy("[agents]\nhuman_only_status = { Requirement = [\"approved\"] }\n");
        assert!(p.check_status("Requirement", "approved").is_err());
        assert!(p.check_status("Requirement", "draft").is_ok());
        assert!(p.check_status("TestCase", "approved").is_ok(), "another type is unaffected");
    }

    fn pi(questions: &str) -> String {
        format!("---\nid: PI-1\ntype: PlanningItem\nname: P\nstatus: todo\nquestions:\n{questions}---\n\nx\n")
    }
    const OPEN: &str = "  - id: Q1\n    text: q\n    status: open\n";
    const OPEN_HUMAN: &str = "  - id: Q1\n    text: q\n    status: open\n    answerBy: human\n";
    const OPEN_ANY: &str = "  - id: Q1\n    text: q\n    status: open\n    answerBy: any\n";
    const ANSWERED: &str = "  - id: Q1\n    text: q\n    status: answered\n    answer: a\n";

    #[test]
    fn human_only_answers_loads_and_is_described() {
        let p = policy("[agents]\nhuman_only_answers = true\n");
        assert!(p.problems.is_empty() && p.human_only_answers);
        assert!(p.describe().join("\n").contains("answerBy: any"));
        let bad = policy("[agents]\nhuman_only_answers = \"yes\"\n");
        assert!(!bad.human_only_answers && bad.problems.iter().any(|m| m.contains("human_only_answers must be true or false")));
    }

    #[test]
    fn a_reserved_question_cannot_be_answered_by_a_change() {
        let on = policy("[agents]\nhuman_only_answers = true\n");
        // The policy default reserves every question...
        let r = check_answer_content(Some(&on), Some(&pi(OPEN)), &pi(ANSWERED)).unwrap_err();
        assert_eq!(r.rule, "human_only_answers");
        assert!(r.message.contains("PI-1#Q1"), "{r}");
        // ...an explicit `answerBy: any` wins over it...
        assert!(check_answer_content(Some(&on), Some(&pi(OPEN_ANY)), &pi(&format!("{ANSWERED}    answerBy: any\n"))).is_ok());
        // ...and `answerBy: human` reserves a question with no policy at all.
        assert!(check_answer_content(None, Some(&pi(OPEN_HUMAN)), &pi(&format!("{ANSWERED}    answerBy: human\n"))).is_err());
        assert!(check_answer_content(None, Some(&pi(OPEN)), &pi(ANSWERED)).is_ok(), "nothing is reserved by default");
        // A new file that arrives answered is an answer too; editing the text is not.
        assert!(check_answer_content(Some(&on), None, &pi(ANSWERED)).is_err());
        assert!(check_answer_content(Some(&on), Some(&pi(OPEN)), &pi("  - id: Q1\n    text: better q\n    status: open\n")).is_ok());
        // Nor may a change lift the reservation and answer in one go, or just lift it.
        assert!(check_answer_content(None, Some(&pi(OPEN_HUMAN)), &pi(&format!("{ANSWERED}    answerBy: any\n"))).is_err());
        assert!(check_answer_content(None, Some(&pi(OPEN_HUMAN)), &pi(OPEN_ANY)).unwrap_err().message.contains("lift"));
        // Reopening an answered question is not answering it.
        assert!(check_answer_content(Some(&on), Some(&pi(ANSWERED)), &pi(OPEN)).is_ok());
        // Not a PlanningItem: nothing to check.
        assert!(check_answer_content(Some(&on), None, "---\ntype: PartDef\nname: A\n---\n").is_ok());
    }

    #[test]
    fn the_rules_are_described_in_plain_words() {
        let p = policy("[agents]\nprotected_paths = [\"model/Safety/**\"]\nhuman_only_status = { Requirement = [\"approved\"] }\nrequire_by = true\nrequire_before_done = [\"evidence\"]\n");
        let d = p.describe().join("\n");
        assert!(d.contains("--by") && d.contains("`model/Safety/**`") && d.contains("Requirement to `approved`") && d.contains("resolving evidence"), "{d}");
    }
}
