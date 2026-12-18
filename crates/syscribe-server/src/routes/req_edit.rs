//! Editing from the Requirements Explorer (GH #362, `REQ-TRS-REQEXPL-002`): create a child
//! requirement or a verifying TestCase of a requirement, and add a `satisfies:`, `verifies:` or
//! `derivedFrom:` link between two existing elements.
//!
//! Thin routes over the same guarded-write engine as `POST`/`PUT /api/elements`
//! (`syscribe_model::mutate` through [`ModelStore::commit`] and `routes::mutate::guarded_update`):
//! candidate copy, re-validation, the referential-integrity gate, the overlay/peer/fileless
//! refusals, reload and the `/ws` broadcast. The answer is the same [`WriteResponse`] (always
//! `200`, `written:false` + `reason` on a refusal). Links follow §12.1: the source holds the
//! reference — a satisfying architecture element, a verifying TestCase, a derived requirement.

use std::collections::HashMap;
use std::path::Path;

use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::mutate::{plan_create_in, write_confined};
use syscribe_model::reserved_ids as rids;
use syscribe_model::resolver::Resolver;

use crate::routes::mutate::{guarded_update, refused, to_response, WriteResponse};
use crate::state::SharedState;

/// The element types that may hold `satisfies:` from the explorer (its "architecture" category).
pub const ARCHITECTURE_TYPES: &[&str] = &[
    "PartDef", "Part", "ItemDef", "Item", "PortDef", "Port", "InterfaceDef", "Interface", "ConnectionDef", "Connection",
    "Allocation", "AllocationDef", "ActionDef", "Action", "StateDef", "State",
];

/// The relations the explorer writes.
pub const LINK_KINDS: &[&str] = &["satisfies", "verifies", "derivedFrom"];

const TEST_LEVELS: &[&str] = &["L1", "L2", "L3", "L4", "L5"];

/// An element by exact stable id or qualified name (the explorer's root rule: no display-name match).
fn find_exact<'a>(elems: &'a [RawElement], key: &str) -> Option<&'a RawElement> {
    elems.iter().find(|e| e.qualified_name == key || e.frontmatter.id.as_deref() == Some(key))
}

fn type_name(e: &RawElement) -> &'static str {
    e.frontmatter.element_type.as_ref().map(|t| t.name()).unwrap_or("")
}

fn is_requirement(e: &RawElement) -> bool {
    e.frontmatter.element_type == Some(ElementType::Requirement)
}

/// How a reference to `e` is written: its stable id, else its qualified name.
fn ref_of(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

/// The package an element lives in (`""` = the model root).
fn package_of(e: &RawElement) -> String {
    e.qualified_name.rsplit_once("::").map(|(p, _)| p.to_string()).unwrap_or_default()
}

/// The id area of `id`: everything before its numeric suffix (`REQ-TRS-X-001` → `REQ-TRS-X`).
fn area_of(id: &str) -> Option<&str> {
    id.rsplit_once('-').filter(|(_, n)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map(|(a, _)| a)
}

/// The id prefix of a TestCase verifying a requirement with `id`: its area under `TC`.
fn test_prefix(id: &str) -> String {
    match area_of(id).and_then(|a| a.split_once('-')) {
        Some((_, rest)) => format!("TC-{rest}"),
        None => "TC".to_string(),
    }
}

/// The next free id for `prefix`, as `syscribe next-id` gives it: after every id in use and every
/// live reservation. Read only — nothing is reserved.
pub fn next_free(model_root: &Path, elems: &[RawElement], prefix: &str) -> String {
    let loc = rids::locate(model_root);
    let (ttl, _) = rids::ttl_config(model_root);
    let now = rids::now_epoch();
    let taken = rids::taken_ids(elems);
    let reserved: Vec<String> = rids::read(&loc).unwrap_or_default().into_iter().filter(|r| !r.is_expired(ttl, now)).map(|r| r.id).collect();
    let n = rids::next_number(taken.iter().map(String::as_str).chain(reserved.iter().map(String::as_str)), prefix);
    rids::format_id(prefix, n)
}

/// Where a new TestCase of `req` goes: beside a TestCase that already verifies it, else beside one
/// whose id has the same area, else beside the requirement.
fn test_package(elems: &[RawElement], resolver: &Resolver, req: &RawElement, prefix: &str) -> String {
    let tcs = || elems.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::TestCase));
    let verifying = tcs().find(|tc| {
        tc.frontmatter.verifies.iter().flatten().any(|r| resolver.resolve_ref(elems, r).is_some_and(|t| std::ptr::eq(t, req)))
    });
    let dashed = rids::dashed(prefix);
    let same_area = || tcs().find(|tc| tc.frontmatter.id.as_deref().is_some_and(|i| i.starts_with(&dashed)));
    verifying.or_else(same_area).map(package_of).unwrap_or_else(|| package_of(req))
}

/// The `breakdownAdr`s of `req`'s existing derived children, most used first.
fn children_adrs(elems: &[RawElement], resolver: &Resolver, req: &RawElement) -> Vec<String> {
    let mut count: HashMap<String, usize> = HashMap::new();
    for e in elems.iter().filter(|e| is_requirement(e)) {
        let child = e.frontmatter.derived_from.iter().flatten().any(|r| resolver.resolve_ref(elems, r).is_some_and(|t| std::ptr::eq(t, req)));
        if let (true, Some(adr)) = (child, e.frontmatter.breakdown_adr.as_ref()) {
            *count.entry(adr.clone()).or_default() += 1;
        }
    }
    let mut v: Vec<(String, usize)> = count.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.into_iter().map(|(a, _)| a).collect()
}

type Err = (StatusCode, Json<Value>);

/// `Err` naming why `adr` cannot be a `breakdownAdr` (it must be an ADR of the model, §12.2), else
/// the reference as written. Checked before staging: the guarded write's gate does not refuse an
/// unresolved `breakdownAdr` (`E311` is reported, not gating), but the explorer offers only ADRs.
fn check_adr(elems: &[RawElement], adr: Option<&str>) -> Result<Option<String>, String> {
    let Some(adr) = adr.map(str::trim).filter(|s| !s.is_empty()) else { return Ok(None) };
    match find_exact(elems, adr) {
        Some(a) if a.frontmatter.element_type == Some(ElementType::ADR) => Ok(Some(adr.to_string())),
        Some(a) => Err(format!("breakdownAdr names an ADR; {adr} is a {}", type_name(a))),
        None => Err(format!("unresolved reference: breakdownAdr {adr}")),
    }
}

fn bad(code: StatusCode, msg: impl Into<String>) -> Err {
    (code, Json(json!({"error": msg.into()})))
}

/// `GET /api/req-graph/edit-options?for=<id|qname>` — what the explorer offers to write from one
/// element: for a requirement, the next free ids, packages and `breakdownAdr` choices of a child
/// requirement and a verifying TestCase; for any element, the relations it can hold (`outgoing`)
/// and the ones another element can hold towards it (`incoming`).
pub async fn get_edit_options(State(state): State<SharedState>, Query(params): Query<HashMap<String, String>>) -> Result<Json<Value>, Err> {
    let key = params.get("for").map(|s| s.trim()).filter(|s| !s.is_empty()).ok_or_else(|| bad(StatusCode::BAD_REQUEST, "`for` is required"))?;
    let store = state.read().await;
    let elems = &store.elements;
    let e = find_exact(elems, key).ok_or_else(|| bad(StatusCode::NOT_FOUND, format!("'{key}' is not an element id or qualified name")))?;
    let ty = type_name(e);
    let mut outgoing: Vec<&str> = Vec::new();
    let mut incoming: Vec<&str> = Vec::new();
    if ARCHITECTURE_TYPES.contains(&ty) {
        outgoing.push("satisfies");
    }
    if ty == "TestCase" {
        outgoing.push("verifies");
    }
    if is_requirement(e) {
        outgoing.push("derivedFrom");
        incoming.extend(["satisfies", "verifies", "derivedFrom"]);
    }
    let mut out = json!({"id": ref_of(e), "qname": e.qualified_name, "type": ty, "outgoing": outgoing, "incoming": incoming});
    if is_requirement(e) {
        let id = e.frontmatter.id.clone().unwrap_or_default();
        let req_prefix = area_of(&id).unwrap_or("REQ").to_string();
        let tc_prefix = test_prefix(&id);
        let adrs: Vec<Value> = elems
            .iter()
            .filter(|a| a.frontmatter.element_type == Some(ElementType::ADR) && a.frontmatter.status.as_deref() == Some("accepted"))
            .filter_map(|a| Some(json!({"id": a.frontmatter.id.clone()?, "name": a.frontmatter.name})))
            .collect();
        out["child"] = json!({
            "id": next_free(&store.model_root, elems, &req_prefix),
            "package": package_of(e),
            "reqClass": child_class(e),
            "reqDomain": e.frontmatter.req_domain.clone().unwrap_or_else(|| "system".into()),
            "breakdownAdrs": children_adrs(elems, &store.resolver, e),
            "adrs": adrs,
        });
        out["testCase"] = json!({
            "id": next_free(&store.model_root, elems, &tc_prefix),
            "package": test_package(elems, &store.resolver, e, &tc_prefix),
            "testLevel": "L2",
            "testLevels": TEST_LEVELS,
        });
    }
    Ok(Json(out))
}

/// The `reqClass` of a requirement derived from `parent`: a stakeholder requirement breaks down into
/// system requirements, anything else into derived ones.
fn child_class(parent: &RawElement) -> &'static str {
    if parent.frontmatter.req_class.as_deref() == Some("stakeholder") {
        "system"
    } else {
        "derived"
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateRequest {
    /// The requirement the new element derives from or verifies (exact id or qualified name).
    pub parent: String,
    /// `requirement` (a child with `derivedFrom: [parent]`) or `testCase` (a draft TestCase with
    /// `verifies: [parent]`).
    pub kind: String,
    pub name: String,
    /// The new id; the next free one of the parent's area when absent.
    #[serde(default)]
    pub id: Option<String>,
    /// The package to create it in; as `edit-options` proposes when absent.
    #[serde(default)]
    pub package: Option<String>,
    #[serde(default)]
    pub breakdown_adr: Option<String>,
    #[serde(default)]
    pub req_class: Option<String>,
    #[serde(default)]
    pub req_domain: Option<String>,
    #[serde(default)]
    pub test_level: Option<String>,
    #[serde(default)]
    pub doc: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
}

/// A write's answer plus the id and qualified name of the created element.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateResponse {
    #[serde(flatten)]
    pub write: WriteResponse,
    pub id: Option<String>,
    pub qname: Option<String>,
}

fn create_refused(reason: impl Into<String>) -> Json<CreateResponse> {
    Json(CreateResponse { write: refused(reason), id: None, qname: None })
}

/// `POST /api/req-graph/create` — a child requirement or a verifying TestCase of `parent`, always
/// `status: draft`, through the guarded write (`gate` on: its references must resolve).
pub async fn create(State(state): State<SharedState>, Json(req): Json<CreateRequest>) -> Json<CreateResponse> {
    let mut store = state.write().await;
    let name = req.name.trim().replace(['\n', '\r'], " ");
    if name.is_empty() {
        return create_refused("a name is required");
    }
    let Some(parent) = find_exact(&store.elements, req.parent.trim()).cloned() else {
        return create_refused(format!("unresolved reference: {}", req.parent));
    };
    if !is_requirement(&parent) {
        return create_refused(format!("'{}' is a {}, not a Requirement: only a requirement gets a child or a verifying test from the explorer", ref_of(&parent), type_name(&parent)));
    }
    let parent_ref = ref_of(&parent);
    let parent_id = parent.frontmatter.id.clone().unwrap_or_default();
    let (type_name, prefix) = match req.kind.as_str() {
        "requirement" => ("Requirement", area_of(&parent_id).unwrap_or("REQ").to_string()),
        "testCase" => ("TestCase", test_prefix(&parent_id)),
        other => return create_refused(format!("unknown kind '{other}': expected requirement or testCase")),
    };
    let id = match req.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(i) => i.to_string(),
        None => next_free(&store.model_root, &store.elements, &prefix),
    };
    if store.elements.iter().any(|e| e.frontmatter.id.as_deref() == Some(id.as_str())) {
        return create_refused(format!("the id {id} is already in use"));
    }
    let adr = match check_adr(&store.elements, req.breakdown_adr.as_deref()) {
        Ok(a) => a,
        Err(m) => return create_refused(m),
    };
    let package = match req.package.as_deref().map(str::trim) {
        Some(p) => p.to_string(),
        None if type_name == "TestCase" => test_package(&store.elements, &store.resolver, &parent, &prefix),
        None => package_of(&parent),
    };
    let mut fields = serde_json::Map::new();
    fields.insert("id".into(), json!(id));
    fields.insert("name".into(), json!(name));
    fields.insert("status".into(), json!("draft"));
    let doc = if type_name == "Requirement" {
        fields.insert("reqDomain".into(), json!(req.req_domain.clone().or_else(|| parent.frontmatter.req_domain.clone()).unwrap_or_else(|| "system".into())));
        fields.insert("reqClass".into(), json!(req.req_class.clone().unwrap_or_else(|| child_class(&parent).into())));
        fields.insert("derivedFrom".into(), json!([parent_ref]));
        if let Some(adr) = &adr {
            fields.insert("breakdownAdr".into(), json!(adr));
        }
        req.doc.clone().unwrap_or_else(|| format!("{name}\n"))
    } else {
        let level = req.test_level.clone().unwrap_or_else(|| "L2".into());
        if !TEST_LEVELS.contains(&level.as_str()) {
            return create_refused(format!("unknown testLevel '{level}': expected one of {}", TEST_LEVELS.join(", ")));
        }
        fields.insert("testLevel".into(), json!(level));
        fields.insert("verifies".into(), json!([parent_ref]));
        req.doc.clone().unwrap_or_else(|| format!("```gherkin\nFeature: {name}\n\n  Scenario: {name}\n    Then {parent_ref} holds\n```\n"))
    };
    let fields = Value::Object(fields);
    let plan = match plan_create_in(&store.elements, Some(&package), None, type_name, Some(&fields), Some(&doc)) {
        Ok(p) => p,
        Err(e) => return create_refused(e.to_string()),
    };
    // ADR-SYS-OVERLAY-001 point 6: only an importer creates files in an `importedFrom:` package.
    if let Some(m) = syscribe_model::overlay::create_refusal(&store.elements, &store.model_root, &plan.rel) {
        return create_refused(m);
    }
    let (rel, content, qname) = (plan.rel.clone(), plan.content.clone(), plan.qname.clone());
    let apply = move |root: &Path| -> Result<(), String> { write_confined(root, &rel, &content).map_err(|e| e.to_string()) };
    let outcome = store.commit(req.dry_run, true, false, apply);
    Json(CreateResponse { write: to_response(&outcome), id: Some(id), qname: Some(qname) })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkRequest {
    /// The element that holds the reference (§12.1): an architecture element for `satisfies`, a
    /// TestCase for `verifies`, a requirement for `derivedFrom`.
    pub source: String,
    pub kind: String,
    /// The requirement it points at.
    pub target: String,
    /// For `derivedFrom`: the ADR that records the breakdown (set on the source).
    #[serde(default)]
    pub breakdown_adr: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
}

/// `POST /api/req-graph/link` — add `target` to `source`'s `satisfies:`, `verifies:` or
/// `derivedFrom:` list through the same guarded update as `PUT /api/elements`.
pub async fn link(State(state): State<SharedState>, Json(req): Json<LinkRequest>) -> Json<WriteResponse> {
    let mut store = state.write().await;
    if !LINK_KINDS.contains(&req.kind.as_str()) {
        return Json(refused(format!("unknown relation '{}': expected one of {}", req.kind, LINK_KINDS.join(", "))));
    }
    let Some(source) = find_exact(&store.elements, req.source.trim()).cloned() else {
        return Json(refused(format!("unresolved reference: {}", req.source)));
    };
    let Some(target) = find_exact(&store.elements, req.target.trim()).cloned() else {
        return Json(refused(format!("unresolved reference: {}", req.target)));
    };
    if source.qualified_name == target.qualified_name {
        return Json(refused("an element cannot link to itself"));
    }
    let (sty, kind) = (type_name(&source), req.kind.as_str());
    let source_ok = match kind {
        "satisfies" => ARCHITECTURE_TYPES.contains(&sty),
        "verifies" => sty == "TestCase",
        _ => is_requirement(&source),
    };
    if !source_ok {
        let holder = match kind {
            "satisfies" => "an architecture element",
            "verifies" => "a TestCase",
            _ => "a Requirement",
        };
        return Json(refused(format!("{kind} is held by {holder} (the source holds the reference, §12.1); {} is a {sty}", ref_of(&source))));
    }
    if !is_requirement(&target) {
        return Json(refused(format!("{kind} points at a Requirement; {} is a {}", ref_of(&target), type_name(&target))));
    }
    let fm = &source.frontmatter;
    let existing: Vec<String> = match kind {
        "satisfies" => fm.satisfies.clone(),
        "verifies" => fm.verifies.clone(),
        _ => fm.derived_from.clone(),
    }
    .unwrap_or_default();
    let already = existing
        .iter()
        .any(|r| *r == target.qualified_name || target.frontmatter.id.as_deref() == Some(r.as_str()) || store.resolver.resolve_ref(&store.elements, r).is_some_and(|t| t.qualified_name == target.qualified_name));
    if already {
        return Json(refused(format!("{} already {kind} {}", ref_of(&source), ref_of(&target))));
    }
    let adr = match check_adr(&store.elements, req.breakdown_adr.as_deref().filter(|_| kind == "derivedFrom")) {
        Ok(a) => a,
        Err(m) => return Json(refused(m)),
    };
    let mut list = existing;
    list.push(ref_of(&target));
    let mut fields = serde_json::Map::new();
    fields.insert(kind.to_string(), json!(list));
    if let Some(adr) = adr {
        fields.insert("breakdownAdr".into(), json!(adr));
    }
    let qname = source.qualified_name.clone();
    Json(guarded_update(&mut store, &qname, Ok(Some(Value::Object(fields))), None, req.dry_run))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_follow_the_parent_area() {
        assert_eq!(area_of("REQ-TRS-REQGRAPH-001"), Some("REQ-TRS-REQGRAPH"));
        assert_eq!(area_of("REQ-001"), Some("REQ"));
        assert_eq!(area_of("FEAT-ABS"), None);
        assert_eq!(test_prefix("REQ-TRS-REQGRAPH-001"), "TC-TRS-REQGRAPH");
        assert_eq!(test_prefix("STK-SCHED-001"), "TC-SCHED");
        assert_eq!(test_prefix("REQ-001"), "TC");
    }
}
