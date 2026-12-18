//! `GET /api/req-graph` and `/api/req-graph/overview` — the data layer of the Requirements
//! Explorer (GH #269, REQ-TRS-REQGRAPH-001): a bounded, typed traceability neighbourhood.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::{header, HeaderName, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::projection::{resolve_config_flag, SelectionOutcome};
use syscribe_model::resolver::Resolver;

use crate::state::{ModelStore, SharedState};

const MAX_DEPTH: usize = 6;
const DEFAULT_LIMIT: usize = 200;
const MAX_LIMIT: usize = 2000;

type Err = (StatusCode, Json<Value>);

fn bad(code: StatusCode, msg: impl Into<String>) -> Err {
    (code, Json(json!({"error": msg.into()})))
}

/// The node id of an element: its stable id, else its qualified name.
fn node_id(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

/// Every relation of the model as `(from element, to element, kind)`, both ends resolved.
fn all_edges<'a>(elems: &'a [RawElement], resolver: &'a Resolver) -> Vec<(&'a RawElement, &'a RawElement, &'static str)> {
    let mut out = Vec::new();
    let pkg = syscribe_model::variability::package_conditions(elems);
    let features: Vec<&RawElement> = elems.iter().filter(|f| f.frontmatter.element_type == Some(ElementType::FeatureDef)).collect();
    for e in elems {
        let fm = &e.frontmatter;
        let mut push = |kind: &'static str, refs: &[String]| {
            for r in refs {
                if let Some(t) = resolver.resolve_ref(elems, r) {
                    if !std::ptr::eq(t, e) {
                        out.push((e, t, kind));
                    }
                }
            }
        };
        let lists: [(&'static str, Option<&Vec<String>>); 16] = [
            ("derivedFrom", fm.derived_from.as_ref()),
            ("satisfies", fm.satisfies.as_ref()),
            ("verifies", fm.verifies.as_ref()),
            ("allocatedTo", fm.allocated_to.as_ref()),
            ("refines", fm.refines.as_ref()),
            ("supersedes", fm.supersedes.as_ref()),
            ("blockedBy", fm.blocked_by.as_ref()),
            ("covers", fm.covers.as_ref()),
            ("analyses", fm.analyses.as_ref()),
            ("runsOn", fm.runs_on.as_ref()),
            ("achieves", fm.achieves.as_ref()),
            ("hazardRef", fm.hazard_ref.as_ref()),
            ("hazardousEvents", fm.hazardous_events.as_ref()),
            ("threatScenarios", fm.threat_scenarios.as_ref()),
            ("mitigatedBy", fm.mitigated_by.as_ref()),
            ("derivedFromCybersecurityGoal", fm.derived_from_cybersecurity_goal.as_ref()),
        ];
        let more: [(&'static str, Option<&Vec<String>>); 7] = [
            ("confirms", fm.confirms.as_ref()),
            ("implementedBy", fm.implemented_by.as_ref()),
            ("damageScenarios", fm.damage_scenarios.as_ref()),
            ("assets", fm.assets.as_ref()),
            ("implementsGoals", fm.implements_goals.as_ref()),
            ("affectedElements", fm.affected_elements.as_ref()),
            ("supports", fm.supports.as_ref()),
        ];
        for (kind, list) in more {
            if let Some(l) = list {
                push(kind, l);
            }
        }
        for (kind, one) in [
            ("threatRef", fm.threat_ref.as_ref()),
            ("relatedSafetyGoal", fm.related_safety_goal.as_ref()),
            ("topEvent", fm.top_event.as_ref()),
            ("ftaRef", fm.fta_ref.as_ref()),
            ("assetOwner", fm.asset_owner.as_ref()),
        ] {
            if let Some(r) = one {
                push(kind, std::slice::from_ref(r));
            }
        }
        for (kind, list) in lists {
            if let Some(l) = list {
                push(kind, l);
            }
        }
        if let Some(g) = fm.derived_from_safety_goal.as_ref() {
            push("derivedFromSafetyGoal", std::slice::from_ref(g));
        }
        if let Some(a) = fm.breakdown_adr.as_ref() {
            push("breakdownAdr", std::slice::from_ref(a));
        }
        let mut ev: Vec<String> = Vec::new();
        for entry in fm.evidence.iter().flatten() {
            match entry {
                serde_yaml::Value::String(s) => ev.push(s.clone()),
                serde_yaml::Value::Mapping(m) => {
                    if let Some(r) = m.get("ref").and_then(|v| v.as_str()) {
                        ev.push(r.to_string());
                    }
                }
                _ => {}
            }
        }
        push("evidence", &ev);
        // `appliesWhen` operands (own, else the nearest ancestor package's) that name features.
        if let Some((aw, _)) = syscribe_model::variability::effective_applies_when(e, &pkg) {
            let text = match &aw {
                serde_yaml::Value::String(s) => s.clone(),
                serde_yaml::Value::Sequence(seq) => seq.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(" "),
                _ => String::new(),
            };
            let toks = text
                .split(|c: char| c.is_whitespace() || "()!&|,[]".contains(c))
                .filter(|t| !t.is_empty() && !matches!(*t, "and" | "or" | "not" | "AND" | "OR" | "NOT"));
            for t in toks {
                if let Some(f) = features.iter().find(|f| f.qualified_name == t || f.frontmatter.id.as_deref() == Some(t)) {
                    out.push((e, f, "appliesWhen"));
                }
            }
        }
    }
    out
}

/// `qualified name -> (has a non-draft verifying TestCase, has only draft ones)`.
fn verification_map(elems: &[RawElement], resolver: &Resolver) -> HashMap<String, (bool, bool)> {
    let mut m: HashMap<String, (bool, bool)> = HashMap::new();
    for tc in elems.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::TestCase)) {
        // As the matrix/coverage classifier: a draft TestCase is planned intent, a retired one is
        // out of use, every other status (review, approved, active) counts as evidence.
        let status = tc.frontmatter.status.as_deref();
        if status == Some("retired") {
            continue;
        }
        let active = status != Some("draft");
        for r in tc.frontmatter.verifies.iter().flatten() {
            if let Some(t) = resolver.resolve_ref(elems, r) {
                let slot = m.entry(t.qualified_name.clone()).or_default();
                if active {
                    slot.0 = true;
                } else {
                    slot.1 = true;
                }
            }
        }
    }
    m
}

fn verification_of(e: &RawElement, vmap: &HashMap<String, (bool, bool)>) -> &'static str {
    if !Resolver::is_native_requirement(e) {
        return "na";
    }
    match vmap.get(&e.qualified_name) {
        Some((true, _)) => "verified",
        Some((false, true)) => "planned",
        _ => "unverified",
    }
}

fn node_json(e: &RawElement, root: bool, vmap: &HashMap<String, (bool, bool)>) -> Value {
    let fm = &e.frontmatter;
    json!({
        "id": node_id(e),
        "qname": e.qualified_name,
        "type": fm.element_type.as_ref().map(|t| t.name()),
        "name": fm.name,
        "status": fm.status,
        "reqClass": fm.req_class,
        "asil": fm.asil_level,
        "verification": verification_of(e, vmap),
        "root": root,
    })
}

/// The element set to answer from: the live model borrowed as is, or — for a `config` — its
/// projection onto that Configuration (owned). No placeholder substitution: bodies are not used.
fn view<'a>(live: &'a [RawElement], config: Option<&str>) -> Result<std::borrow::Cow<'a, [RawElement]>, Err> {
    use std::borrow::Cow;
    match config {
        None => Ok(Cow::Borrowed(live)),
        Some(c) => match resolve_config_flag(live, c) {
            SelectionOutcome::Dormant => Ok(Cow::Borrowed(live)),
            SelectionOutcome::Resolved(sel) => Ok(Cow::Owned(syscribe_model::projection::project_raw(live, &sel))),
            SelectionOutcome::Error(m) => Err(bad(StatusCode::BAD_REQUEST, m)),
        },
    }
}

const EDGE_KINDS: &[&str] = &[
    "derivedFrom", "satisfies", "verifies", "allocatedTo", "refines", "supersedes", "derivedFromSafetyGoal", "breakdownAdr",
    "blockedBy", "covers", "analyses", "runsOn", "achieves", "evidence", "appliesWhen", "hazardRef", "hazardousEvents", "threatScenarios",
    "mitigatedBy", "derivedFromCybersecurityGoal", "confirms", "implementedBy", "threatRef", "relatedSafetyGoal",
    "damageScenarios", "assets", "implementsGoals", "affectedElements", "supports", "topEvent", "ftaRef", "assetOwner",
];

fn parse_usize(params: &HashMap<String, String>, key: &str) -> Result<Option<usize>, Err> {
    match params.get(key) {
        None => Ok(None),
        Some(v) => v.parse::<usize>().map(Some).map_err(|_| bad(StatusCode::BAD_REQUEST, format!("`{key}` must be a non-negative integer"))),
    }
}

/// The model-wide part of every explorer answer, computed once per model version and
/// configuration (GH #362, REQ-TRS-REQGRAPH-002): every element as a node (its JSON without
/// the per-request `root` flag), every resolved relation as an edge between node indices,
/// and the lookup of an element by exact id or qualified name. Building it is the costly
/// step (each reference is resolved); a request then only walks it.
pub struct GraphIndex {
    qnames: Vec<String>,
    ids: Vec<String>,
    nodes: Vec<Value>,
    requirement: Vec<bool>,
    lookup: HashMap<String, usize>,
    edges: Vec<(usize, usize, &'static str)>,
}

impl GraphIndex {
    fn build(elems: &[RawElement]) -> Self {
        let resolver = Resolver::new(elems);
        let vmap = verification_map(elems, &resolver);
        let mut pos: HashMap<*const RawElement, usize> = HashMap::with_capacity(elems.len());
        let mut lookup: HashMap<String, usize> = HashMap::with_capacity(elems.len() * 2);
        let (mut qnames, mut ids, mut nodes, mut requirement) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (i, e) in elems.iter().enumerate() {
            pos.insert(e as *const RawElement, i);
            // In element order, first wins: as the earlier linear `find` on either key.
            lookup.entry(e.qualified_name.clone()).or_insert(i);
            if let Some(id) = &e.frontmatter.id {
                lookup.entry(id.clone()).or_insert(i);
            }
            qnames.push(e.qualified_name.clone());
            ids.push(node_id(e));
            nodes.push(node_json(e, false, &vmap));
            requirement.push(Resolver::is_native_requirement(e));
        }
        let edges = all_edges(elems, &resolver)
            .into_iter()
            .filter_map(|(a, b, k)| Some((*pos.get(&(a as *const RawElement))?, *pos.get(&(b as *const RawElement))?, k)))
            .collect();
        GraphIndex { qnames, ids, nodes, requirement, lookup, edges }
    }

    fn find(&self, key: &str) -> Option<usize> {
        // The lookup is first-wins per key, so a key that is both one element's qualified name and an
        // earlier element's id resolves as the linear search did: the earliest element matching either.
        self.lookup.get(key).copied()
    }
}

/// Answers kept for one model version: the [`GraphIndex`] per configuration (`""` = none) and the
/// serialized `/api/req-graph` body per normalised query. [`crate::state::ModelStore::reload`]
/// replaces it, so nothing survives a change to the model; both maps are bounded.
#[derive(Default)]
pub struct ReqGraphCache {
    indexes: HashMap<String, Arc<GraphIndex>>,
    responses: HashMap<String, Arc<str>>,
}

const MAX_CACHED_INDEXES: usize = 8;
const MAX_CACHED_RESPONSES: usize = 256;

/// How an answer was produced, in the `x-syscribe-cache` response header: `hit` (the whole body
/// was cached), `index` (walked a cached index) or `miss` (the index was built).
pub const CACHE_HEADER: &str = "x-syscribe-cache";

/// The index for `config` from the cache, else built from the live model (projected when a
/// configuration is named) and kept. `true` when it was cached.
fn index_for(store: &ModelStore, config: Option<&str>) -> Result<(Arc<GraphIndex>, bool), Err> {
    let key = config.unwrap_or("").to_string();
    if let Some(ix) = store.req_graph_cache.lock().unwrap_or_else(|p| p.into_inner()).indexes.get(&key) {
        return Ok((ix.clone(), true));
    }
    // Built outside the cache lock (the model's read guard is held by the caller, so the version
    // cannot change meanwhile); two concurrent misses build it twice and keep one.
    let elems = view(&store.elements, config)?;
    let ix = Arc::new(GraphIndex::build(&elems));
    let mut cache = store.req_graph_cache.lock().unwrap_or_else(|p| p.into_inner());
    if cache.indexes.len() >= MAX_CACHED_INDEXES {
        cache.indexes.clear();
    }
    cache.indexes.insert(key, ix.clone());
    Ok((ix, false))
}

fn json_response(body: Arc<str>, cache: &'static str) -> Response {
    ([(header::CONTENT_TYPE, "application/json"), (HeaderName::from_static(CACHE_HEADER), cache)], body.to_string()).into_response()
}

/// GET /api/req-graph?root=&depth=&edges=&limit=&config=
pub async fn get_req_graph(State(state): State<SharedState>, Query(params): Query<HashMap<String, String>>) -> Result<Response, Err> {
    let root_q = params.get("root").filter(|r| !r.trim().is_empty()).ok_or_else(|| bad(StatusCode::BAD_REQUEST, "`root` is required"))?;
    let depth = parse_usize(&params, "depth")?.unwrap_or(1).min(MAX_DEPTH);
    let limit = parse_usize(&params, "limit")?.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let kinds: Option<BTreeSet<&str>> = params.get("edges").map(|e| e.split(',').map(str::trim).filter(|k| !k.is_empty()).collect());

    if let Some(ks) = &kinds {
        if let Some(bad_kind) = ks.iter().find(|k| !EDGE_KINDS.contains(k)) {
            return Err(bad(StatusCode::BAD_REQUEST, format!("unknown edge kind '{bad_kind}' — valid: {}", EDGE_KINDS.join(", "))));
        }
    }
    let config = params.get("config").map(String::as_str);
    // The normalised query: equal answers share one entry whatever the parameter order or spelling.
    let key = format!(
        "{}\u{1}{depth}\u{1}{limit}\u{1}{}\u{1}{}",
        root_q,
        kinds.as_ref().map(|k| k.iter().copied().collect::<Vec<_>>().join(",")).unwrap_or_else(|| "*".into()),
        config.unwrap_or("")
    );
    let store = state.read().await;
    if let Some(body) = store.req_graph_cache.lock().unwrap_or_else(|p| p.into_inner()).responses.get(&key) {
        return Ok(json_response(body.clone(), "hit"));
    }
    let (ix, cached) = index_for(&store, config)?;
    // The root is an exact stable id or qualified name — never a fuzzy display-name match.
    let root = ix.find(root_q).ok_or_else(|| {
        bad(
            StatusCode::NOT_FOUND,
            match config {
                Some(c) => format!("'{root_q}' is not an element id or qualified name, or is not active in configuration '{c}'"),
                None => format!("'{root_q}' is not an element id or qualified name"),
            },
        )
    })?;

    let edges: Vec<&(usize, usize, &'static str)> = ix.edges.iter().filter(|(_, _, k)| kinds.as_ref().is_none_or(|ks| ks.contains(k))).collect();
    // Undirected adjacency, deterministic (neighbours in qualified-name order).
    let mut adj: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (a, b, _) in &edges {
        let (qa, qb) = (ix.qnames[*a].as_str(), ix.qnames[*b].as_str());
        adj.entry(qa).or_default().insert(qb);
        adj.entry(qb).or_default().insert(qa);
    }
    let root_qname = ix.qnames[root].as_str();
    let mut seen: Vec<&str> = vec![root_qname];
    let mut hops: HashMap<&str, usize> = HashMap::from([(root_qname, 0)]);
    let mut queue: VecDeque<(&str, usize)> = VecDeque::from([(root_qname, 0)]);
    let mut truncated = false;
    'bfs: while let Some((q, d)) = queue.pop_front() {
        if d >= depth {
            continue;
        }
        for n in adj.get(q).into_iter().flatten().copied() {
            if hops.contains_key(n) {
                continue;
            }
            if seen.len() >= limit {
                truncated = true;
                break 'bfs;
            }
            hops.insert(n, d + 1);
            seen.push(n);
            queue.push_back((n, d + 1));
        }
    }
    let nodes: Vec<Value> = seen
        .iter()
        .filter_map(|q| ix.find(q))
        .map(|i| {
            let mut n = ix.nodes[i].clone();
            n["root"] = json!(i == root);
            // "N more" (GH #362): when the node cap cut the walk, a node inside the depth whose
            // neighbours were not all returned says how many were left out.
            if truncated && hops.get(ix.qnames[i].as_str()).is_some_and(|d| *d < depth) {
                let more = adj.get(ix.qnames[i].as_str()).map_or(0, |ns| ns.iter().filter(|n| !hops.contains_key(*n)).count());
                if more > 0 {
                    n["more"] = json!(more);
                }
            }
            n
        })
        .collect();
    let mut out_edges: Vec<Value> = edges
        .iter()
        .filter(|(a, b, _)| hops.contains_key(ix.qnames[*a].as_str()) && hops.contains_key(ix.qnames[*b].as_str()))
        .map(|(a, b, k)| json!({"from": ix.ids[*a], "to": ix.ids[*b], "fromQname": ix.qnames[*a], "toQname": ix.qnames[*b], "kind": k}))
        .collect();
    out_edges.sort_by_key(|e| e.to_string());
    out_edges.dedup();
    let body: Arc<str> = json!({"root": ix.ids[root], "nodes": nodes, "edges": out_edges, "truncated": truncated}).to_string().into();
    let mut cache = store.req_graph_cache.lock().unwrap_or_else(|p| p.into_inner());
    if cache.responses.len() >= MAX_CACHED_RESPONSES {
        cache.responses.clear();
    }
    cache.responses.insert(key, body.clone());
    Ok(json_response(body, if cached { "index" } else { "miss" }))
}

/// GET /api/req-graph/overview[?config=]
pub async fn get_overview(State(state): State<SharedState>, Query(params): Query<HashMap<String, String>>) -> Result<Response, Err> {
    let store = state.read().await;
    let (ix, cached) = index_for(&store, params.get("config").map(String::as_str))?;
    let mut linked = vec![false; ix.nodes.len()];
    for (a, b, _) in ix.edges.iter().filter(|(_, _, k)| *k != "appliesWhen") {
        linked[*a] = true;
        linked[*b] = true;
    }
    let (mut by_class, mut by_status, mut verification) = (BTreeMap::<String, u64>::new(), BTreeMap::<String, u64>::new(), BTreeMap::<String, u64>::new());
    let (mut total, mut unlinked) = (0u64, 0u64);
    let (mut unverified_list, mut unlinked_list): (Vec<(String, Value)>, Vec<(String, Value)>) = (Vec::new(), Vec::new());
    let text = |v: &Value| v.as_str().map(str::to_string);
    for i in (0..ix.nodes.len()).filter(|i| ix.requirement[*i]) {
        let n = &ix.nodes[i];
        total += 1;
        *by_class.entry(text(&n["reqClass"]).unwrap_or_else(|| "(none)".into())).or_default() += 1;
        *by_status.entry(text(&n["status"]).unwrap_or_else(|| "(none)".into())).or_default() += 1;
        let v = text(&n["verification"]).unwrap_or_default();
        *verification.entry(v.clone()).or_default() += 1;
        let entry = || json!({"id": n["id"], "qname": n["qname"], "name": n["name"], "status": n["status"]});
        if v == "unverified" {
            unverified_list.push((ix.ids[i].clone(), entry()));
        }
        if !linked[i] {
            unlinked += 1;
            unlinked_list.push((ix.ids[i].clone(), entry()));
        }
    }
    // Sorted by id and capped: the counts above are the totals, so a shorter list means it was capped.
    let capped = |mut l: Vec<(String, Value)>| -> Vec<Value> {
        l.sort_by(|a, b| a.0.cmp(&b.0));
        l.into_iter().take(OVERVIEW_LIST_CAP).map(|(_, v)| v).collect()
    };
    let body = json!({
        "requirements": total, "byClass": by_class, "byStatus": by_status, "unlinked": unlinked, "verification": verification,
        "unverifiedList": capped(unverified_list), "unlinkedList": capped(unlinked_list),
    });
    Ok(json_response(body.to_string().into(), if cached { "index" } else { "miss" }))
}

const OVERVIEW_LIST_CAP: usize = 25;
const SEARCH_DEFAULT: usize = 20;
const SEARCH_MAX: usize = 100;

/// GET /api/req-graph/search?q=&limit=&config= — find a root by id, name or qualified name.
pub async fn get_search(State(state): State<SharedState>, Query(params): Query<HashMap<String, String>>) -> Result<Json<Value>, Err> {
    let q = params.get("q").map(|q| q.trim().to_lowercase()).filter(|q| !q.is_empty()).ok_or_else(|| bad(StatusCode::BAD_REQUEST, "`q` is required"))?;
    let limit = parse_usize(&params, "limit")?.unwrap_or(SEARCH_DEFAULT).clamp(1, SEARCH_MAX);
    let store = state.read().await;
    let elems = view(&store.elements, params.get("config").map(String::as_str))?;
    let mut hits: Vec<(u8, String, &RawElement)> = Vec::new();
    for e in elems.iter() {
        let id = e.frontmatter.id.as_deref().unwrap_or("").to_lowercase();
        let name = e.frontmatter.name.as_deref().unwrap_or("").to_lowercase();
        let rank = if id.is_empty() {
            if name.contains(&q) {
                3
            } else if e.qualified_name.to_lowercase().contains(&q) {
                4
            } else {
                continue;
            }
        } else if id == q {
            0
        } else if id.starts_with(&q) {
            1
        } else if id.contains(&q) {
            2
        } else if name.contains(&q) {
            3
        } else if e.qualified_name.to_lowercase().contains(&q) {
            4
        } else {
            continue;
        };
        hits.push((rank, node_id(e), e));
    }
    hits.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    let truncated = hits.len() > limit;
    let results: Vec<Value> = hits
        .iter()
        .take(limit)
        .map(|(_, id, e)| json!({"id": id, "qname": e.qualified_name, "type": e.frontmatter.element_type.as_ref().map(|t| t.name()), "name": e.frontmatter.name, "status": e.frontmatter.status}))
        .collect();
    Ok(Json(json!({"results": results, "truncated": truncated})))
}
