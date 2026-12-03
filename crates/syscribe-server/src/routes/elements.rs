use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use syscribe_model::element::RawElement;
use crate::state::SharedState;

#[derive(Deserialize)]
pub struct ElementsQuery {
    #[serde(rename = "type")]
    pub type_filter: Option<String>,
}

/// Summary view for list responses.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementSummary {
    pub qualified_name: String,
    pub name: Option<String>,
    pub element_type: Option<String>,
    pub file_path: String,
}

/// Detail view for `GET /api/elements/{*qname}` — replaces the previous
/// hand-built `serde_json::json!{}` literal so this route uses the same
/// typed-struct + blanket-derive convention as every other JSON route
/// (`ElementSummary` above, `ChildSummary`/`ConnectionsResponse` in
/// `api_graph.rs`, the `validation.rs` DTOs).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementDetail {
    pub qualified_name: String,
    pub file_path: String,
    #[serde(rename = "type")]
    pub element_type: Option<String>,
    pub name: Option<String>,
    pub doc: String,
    /// ADR-SYS-REPO-001 / REQ-TRS-REPO-008 — for a peer element of a `[repos]`
    /// composition only: its repo alias, its peer-native qualified name, its stable
    /// id and `readOnly: true`. Absent for a local element, whose JSON is unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peer_qualified_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_only: Option<bool>,
}

fn to_summary(e: &RawElement) -> ElementSummary {
    ElementSummary {
        qualified_name: e.qualified_name.clone(),
        name: e.frontmatter.name.clone(),
        element_type: e.frontmatter.element_type.as_ref().map(|t| format!("{:?}", t)),
        file_path: e.file_path.clone(),
    }
}

/// GET /api/elements[?type=PartDef]
pub async fn list_elements(
    State(state): State<SharedState>,
    Query(query): Query<ElementsQuery>,
) -> Json<Vec<ElementSummary>> {
    let store = state.read().await;
    let summaries: Vec<_> = store
        .elements
        .iter()
        .filter(|e| {
            if let Some(ref tf) = query.type_filter {
                e.frontmatter
                    .element_type
                    .as_ref()
                    .is_some_and(|t| format!("{:?}", t).eq_ignore_ascii_case(tf))
            } else {
                true
            }
        })
        .map(to_summary)
        .collect();
    Json(summaries)
}

/// GET /api/elements/:qname  (`:` in the path → use `*qname` wildcard)
pub async fn get_element(
    State(state): State<SharedState>,
    Path(qname): Path<String>,
) -> Result<Json<ElementDetail>, StatusCode> {
    let store = state.read().await;
    // Path segments use `/` — convert to `::`
    let qname_norm = qname.replace('/', "::");
    let Some(element) = store.elements.iter().find(|e| e.qualified_name == qname_norm) else {
        // A peer element named by its mount path, peer qname or stable id (REQ-TRS-REPO-008).
        let pe = syscribe_model::peer_view::peer_lookup(&store.elements, &store.resolver, &store.config, &qname_norm)
            .ok_or(StatusCode::NOT_FOUND)?;
        let e = pe.elem;
        return Ok(Json(ElementDetail {
            qualified_name: store.config.peer_display_name(&pe),
            file_path: e.file_path.clone(),
            element_type: e.frontmatter.element_type.as_ref().map(|t| format!("{:?}", t)),
            name: e.frontmatter.name.clone(),
            doc: e.doc.clone(),
            repo: Some(pe.repo.alias.clone()),
            peer_qualified_name: Some(e.qualified_name.clone()),
            id: e.frontmatter.id.clone(),
            read_only: Some(true),
        }));
    };

    Ok(Json(ElementDetail {
        qualified_name: element.qualified_name.clone(),
        file_path: element.file_path.clone(),
        element_type: element.frontmatter.element_type.as_ref().map(|t| format!("{:?}", t)),
        name: element.frontmatter.name.clone(),
        doc: element.doc.clone(),
        repo: None,
        peer_qualified_name: None,
        id: None,
        read_only: None,
    }))
}
