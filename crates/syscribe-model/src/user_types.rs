//! User-defined element types (ADR-SYS-USERTYPE-001; REQ-TRS-USERTYPE-000..009).
//!
//! A project declares element types the format does not name in `[types.<Name>]` tables of
//! `<model_root>/.syscribe.toml`. A declared type is **standalone**: it inherits no built-in
//! type's rules (D2). Its fields are typed values authored under `custom_fields:` (D3); its
//! relationships are `[linkTypes]` instances under `links:` plus the built-in trace fields its
//! `traceLinks` admits.
//!
//! This module owns:
//!
//! * the **declaration** side — [`UserTypeRegistry`] parses and checks the `[types]` table. A
//!   structural defect is a `W770` message and the declaration is ignored as a whole; an unknown
//!   key is `W770` and otherwise ignored (the `W630` posture of `link_types`);
//! * **classification** — [`classify`] turns a `type:` value the built-in inventory does not know
//!   into [`crate::element::ElementType::User`] when the active registry declares it (directly or
//!   through `renamedFrom`). The registry is installed per walk on the walking thread
//!   ([`with_registry`]) and process-wide by `ValidateConfig::with_model_root` ([`install`]), so a
//!   model without a `[types]` table parses exactly as before;
//! * **checking** — [`element_findings`] reports `E004`/`E006`/`E007`/`E770`/`E771`/`W771`/`W772`
//!   on an element of a declared type;
//! * the **surfaces** — typed field values for `show`, value references and `--where`
//!   ([`field_rows`], [`field_scalar`], [`typed_value`]), `types --json` ([`types_json`]), the
//!   agent-instructions section, `template` and `help` text, and the `types migrate` rewrite
//!   ([`migrate_text`]).

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, OnceLock, RwLock};

use serde_yaml::Value as Y;

use crate::element::{ElementType, RawElement, RawFrontmatter};
use crate::validator::{Finding, Severity};

// ── Vocabulary constants ──────────────────────────────────────────────────────

/// The lifecycle of a type that declares no `statuses` (owner decision 5).
pub const DEFAULT_STATUSES: [&str; 3] = ["draft", "active", "retired"];

/// The built-in relationship fields a type may admit through `traceLinks` (D2). Each keeps every
/// built-in rule and reverse index it has on a built-in type.
pub const TRACE_LINKS: [&str; 4] = ["satisfies", "refines", "allocatedTo", "dependsOn"];

/// Built-in relationship fields: on an element of a declared type, one its `traceLinks` does not
/// admit is `E771` (any other built-in field outside [`COMMON_FIELDS`] is `W771`).
pub const RELATIONSHIP_FIELDS: &[&str] =
    &["satisfies", "refines", "allocatedTo", "dependsOn", "verifies", "verifiesElement", "derivedFrom", "allocatedFrom"];

/// The fields every element of a declared type accepts (D2).
pub const COMMON_FIELDS: &[&str] = &[
    "type",
    "id",
    "name",
    "status",
    "tags",
    "extRef",
    "displayOrder",
    "custom_fields",
    "links",
    "metadata",
    "appliesWhen",
    "traceBaselines",
    "linkProvenance",
];

/// The SysML v2 base kinds a declared type may map onto (D7), with the base usage `export sysml`
/// binds `baseType` to.
pub const SYSML_KINDS: &[(&str, &str)] = &[
    ("item", "items"),
    ("part", "parts"),
    ("occurrence", "occurrences"),
    ("action", "actions"),
    ("attribute", "attributeValues"),
    ("requirement", "requirementChecks"),
    ("constraint", "constraintChecks"),
    ("concern", "concernChecks"),
];

/// Type names a declaration may not take beyond the built-in inventory: the `Unknown` fallback and
/// the walker's own `type: Overlay` files.
const RESERVED_TYPE_NAMES: &[&str] = &["Unknown", "Overlay"];

/// Keys accepted on a `[types.<Name>]` table, canonical camelCase.
const KNOWN_KEYS: &[&str] = &[
    "description",
    "idPrefix",
    "statuses",
    "fields",
    "openFields",
    "links",
    "traceLinks",
    "sysmlKind",
    "home",
    "renamedFrom",
    "renamed",
    "recurs",
    "doneField",
];

/// Keys accepted on a `[types.<Name>.fields.<field>]` table.
const FIELD_KEYS: &[&str] = &["type", "values", "unit", "range", "pattern", "list", "required", "default", "description", "expires", "lead"];

// ── Names ─────────────────────────────────────────────────────────────────────

/// True for a well-formed type name: UpperCamel basic name, `^[A-Z][A-Za-z0-9]*$`.
pub fn is_valid_type_name(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|f| f.is_ascii_uppercase()) && c.all(|x| x.is_ascii_alphanumeric())
}

/// The built-in element type whose name equals `s` ignoring case.
fn builtin_type_named(s: &str) -> Option<&'static str> {
    ElementType::ALL.iter().map(|t| t.name()).chain(RESERVED_TYPE_NAMES.iter().copied()).find(|n| n.eq_ignore_ascii_case(s))
}

/// Canonicalise a key: snake_case → camelCase.
fn canonical_key(k: &str) -> String {
    let mut out = String::with_capacity(k.len());
    let mut upper = false;
    for c in k.chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            out.extend(c.to_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

// ── The element-type handle ──────────────────────────────────────────────────

/// The payload of [`ElementType::User`]: the declared type's interned name, the name as the
/// element wrote it (a `renamedFrom` entry, else the same), and whether the type is id-identified.
/// Equality and hashing look at the declared name only, so `type: Contact` (renamed) and
/// `type: Person` are the same type.
#[derive(Clone, Copy)]
pub struct UserTypeRef {
    name: u16,
    written: u16,
    id_identified: bool,
}

impl UserTypeRef {
    pub fn new(name: &str, written: &str, id_identified: bool) -> Self {
        UserTypeRef { name: crate::link_types::intern(name), written: crate::link_types::intern(written), id_identified }
    }

    /// The declared type name.
    pub fn name(&self) -> &'static str {
        crate::link_types::interned(self.name)
    }

    /// The `type:` value as the element wrote it.
    pub fn written(&self) -> &'static str {
        crate::link_types::interned(self.written)
    }

    /// The element wrote a former name of the type (`renamedFrom`, `W772`).
    pub fn renamed(&self) -> bool {
        self.name != self.written
    }

    pub fn is_id_identified(&self) -> bool {
        self.id_identified
    }
}

impl PartialEq for UserTypeRef {
    fn eq(&self, o: &Self) -> bool {
        self.name == o.name
    }
}
impl Eq for UserTypeRef {}
impl std::hash::Hash for UserTypeRef {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.name.hash(h)
    }
}
impl std::fmt::Debug for UserTypeRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

// ── Field declarations ────────────────────────────────────────────────────────

/// A declared field's value type (D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    String,
    Integer,
    Number,
    Boolean,
    Date,
    Datetime,
    Enum,
    User,
}

impl FieldType {
    pub const ALL: [FieldType; 8] = [
        FieldType::String,
        FieldType::Integer,
        FieldType::Number,
        FieldType::Boolean,
        FieldType::Date,
        FieldType::Datetime,
        FieldType::Enum,
        FieldType::User,
    ];

    pub fn name(self) -> &'static str {
        match self {
            FieldType::String => "string",
            FieldType::Integer => "integer",
            FieldType::Number => "number",
            FieldType::Boolean => "boolean",
            FieldType::Date => "date",
            FieldType::Datetime => "datetime",
            FieldType::Enum => "enum",
            FieldType::User => "user",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        FieldType::ALL.into_iter().find(|t| t.name() == s)
    }

    fn numeric(self) -> bool {
        matches!(self, FieldType::Integer | FieldType::Number)
    }
}

/// One end of a declared `range`.
#[derive(Debug, Clone, PartialEq)]
pub enum Bound {
    Num(f64),
    Date(String),
}

/// A declared inclusive `range = "lo..hi"` (either end may be empty).
#[derive(Debug, Clone, PartialEq)]
pub struct Range {
    pub lo: Option<Bound>,
    pub hi: Option<Bound>,
    pub text: String,
}

/// One declared field.
#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub name: String,
    pub ty: FieldType,
    pub values: Vec<String>,
    pub unit: Option<String>,
    pub range: Option<Range>,
    pub pattern: Option<(String, regex::Regex)>,
    pub list: bool,
    pub required: bool,
    pub default: Option<Y>,
    pub description: Option<String>,
    /// A `date` field whose value is an expiry date (`ADR-SYS-RECUR-001` D5): on the agenda as `expiring`/`expired`.
    pub expires: bool,
    /// The "expiring" window of an `expires` field, a period such as `P6M` (default `[due] within`).
    pub lead: Option<String>,
}

impl FieldDecl {
    /// The value type as a reader sees it: `enum (daily | weekly)`, `number in min`, `list of date`.
    pub fn type_label(&self) -> String {
        let mut s = match self.ty {
            FieldType::Enum => format!("enum ({})", self.values.join(" | ")),
            t => t.name().to_string(),
        };
        if let Some(u) = &self.unit {
            s.push_str(&format!(" in {u}"));
        }
        if self.list {
            s = format!("list of {s}");
        }
        s
    }
}

/// One valid `[types.<Name>]` declaration (D1).
#[derive(Debug, Clone)]
pub struct UserTypeDecl {
    pub name: String,
    pub description: Option<String>,
    pub id_prefix: Option<String>,
    pub statuses: Vec<String>,
    pub fields: Vec<FieldDecl>,
    pub open_fields: bool,
    /// `None` = any declared link type.
    pub links: Option<Vec<String>>,
    pub trace_links: Vec<String>,
    pub sysml_kind: String,
    pub home: Option<String>,
    pub renamed_from: Vec<String>,
    pub renamed_fields: BTreeMap<String, String>,
    pub renamed_statuses: BTreeMap<String, String>,
    /// `[ids.prefixes]` entries for this type (D5).
    pub extra_prefixes: Vec<String>,
    /// `recurs = true` (`ADR-SYS-RECUR-001` D8): elements of the type admit `recurs:` and `completions:`.
    pub recurs: bool,
    /// `doneField = "<date field>"`: the done date of a recurrence is this field instead of `completions:`.
    pub done_field: Option<String>,
}

impl UserTypeDecl {
    pub fn is_id_identified(&self) -> bool {
        self.id_prefix.is_some()
    }

    pub fn field(&self, name: &str) -> Option<&FieldDecl> {
        self.fields.iter().find(|f| f.name == name)
    }

    /// The field a `custom_fields:` key reads into: the field itself, or the field a former name
    /// was renamed to (`renamed.fields`). The bool is true for a former name (`W772`).
    pub fn field_for_key(&self, key: &str) -> Option<(&FieldDecl, bool)> {
        if let Some(f) = self.field(key) {
            return Some((f, false));
        }
        self.renamed_fields.get(key).and_then(|n| self.field(n)).map(|f| (f, true))
    }

    /// The status an element's `status:` stands for (a former name maps to its new one).
    pub fn canonical_status<'a>(&'a self, s: &'a str) -> Option<(&'a str, bool)> {
        if self.statuses.iter().any(|x| x == s) {
            return Some((s, false));
        }
        self.renamed_statuses.get(s).filter(|n| self.statuses.contains(n)).map(|n| (n.as_str(), true))
    }

    /// The initial status, assumed when an element omits `status:`.
    pub fn initial_status(&self) -> Option<&str> {
        self.statuses.first().map(String::as_str)
    }

    /// The SysML v2 base usage `baseType` binds to.
    pub fn sysml_base(&self) -> &'static str {
        SYSML_KINDS.iter().find(|(k, _)| *k == self.sysml_kind).map(|(_, b)| *b).unwrap_or("items")
    }

    /// Every prefix an id of this type may take: `idPrefix` then the `[ids.prefixes]` extras.
    pub fn prefixes(&self) -> Vec<&str> {
        self.id_prefix.iter().chain(self.extra_prefixes.iter()).map(String::as_str).collect()
    }

    /// Whether `id` matches this type's id grammar `^P(-[A-Z0-9]{2,12})*-[0-9]{3,}$` for any of its
    /// prefixes (the digit cap of `[ids] max_digits` is `E023`'s, as for built-in ids).
    pub fn id_matches(&self, id: &str) -> bool {
        self.prefixes().iter().any(|p| id_matches_prefix(p, id))
    }
}

/// `^P(-[A-Z0-9]{2,12})*-[0-9]{3,}$`.
pub fn id_matches_prefix(prefix: &str, id: &str) -> bool {
    let Some(rest) = id.strip_prefix(prefix) else { return false };
    let Some(rest) = rest.strip_prefix('-') else { return false };
    let segs: Vec<&str> = rest.split('-').collect();
    let Some((last, middle)) = segs.split_last() else { return false };
    last.len() >= 3
        && last.bytes().all(|b| b.is_ascii_digit())
        && middle.iter().all(|s| (2..=12).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()))
}

// ── The registry ──────────────────────────────────────────────────────────────

/// The declared type vocabulary of a model: the valid declarations (sorted by name) plus the
/// `W770` messages for the rest.
#[derive(Debug, Clone, Default)]
pub struct UserTypeRegistry {
    types: Vec<UserTypeDecl>,
    defects: Vec<String>,
    /// Names of the declarations ignored for a defect.
    ignored: Vec<String>,
    /// A `[types]` table was present (even if every entry in it was invalid).
    declared: bool,
}

impl UserTypeRegistry {
    /// Load `[types]` from `<model_root>/.syscribe.toml`. Empty when the file is absent,
    /// unparseable or has no such table.
    pub fn load(model_root: &Path) -> Self {
        std::fs::read_to_string(model_root.join(".syscribe.toml")).map(|t| Self::from_toml_str(&t)).unwrap_or_default()
    }

    /// Parse the `[types]` table out of a whole `.syscribe.toml` text (the `[linkTypes]` and
    /// `[ids.prefixes]` tables of the same text feed the collision checks).
    pub fn from_toml_str(text: &str) -> Self {
        let Ok(root) = toml::from_str::<toml::Table>(text) else {
            return Self::default();
        };
        let table = match root.get("types") {
            Some(toml::Value::Table(t)) => t,
            Some(_) => {
                return Self {
                    defects: vec!["[types] must be a table of `[types.<Name>]` entries — ignored".to_string()],
                    declared: true,
                    ..Default::default()
                }
            }
            None => return Self::default(),
        };
        let link_names: Vec<String> = match root.get("linkTypes").or_else(|| root.get("link_types")) {
            Some(toml::Value::Table(t)) => t.keys().cloned().collect(),
            _ => Vec::new(),
        };
        let id_prefixes: BTreeMap<String, Vec<String>> = root
            .get("ids")
            .and_then(|i| i.get("prefixes"))
            .and_then(|p| p.as_table())
            .map(|t| {
                t.iter()
                    .map(|(k, v)| (k.clone(), v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()))
                    .collect()
            })
            .unwrap_or_default();
        let declared_links = crate::link_types::LinkTypeRegistry::from_toml_str(text);
        Self::from_table(table, &link_names, &declared_links, &id_prefixes)
    }

    fn from_table(
        table: &toml::Table,
        link_names: &[String],
        link_reg: &crate::link_types::LinkTypeRegistry,
        id_prefixes: &BTreeMap<String, Vec<String>>,
    ) -> Self {
        let mut warnings: Vec<String> = Vec::new();
        let mut entries: Vec<(UserTypeDecl, Vec<String>)> = Vec::new();
        let mut names: Vec<&String> = table.keys().collect();
        names.sort();
        for name in names {
            let mut decl = UserTypeDecl {
                name: name.clone(),
                description: None,
                id_prefix: None,
                statuses: DEFAULT_STATUSES.iter().map(|s| s.to_string()).collect(),
                fields: Vec::new(),
                open_fields: false,
                links: None,
                trace_links: Vec::new(),
                sysml_kind: "item".to_string(),
                home: None,
                renamed_from: Vec::new(),
                renamed_fields: BTreeMap::new(),
                renamed_statuses: BTreeMap::new(),
                extra_prefixes: id_prefixes.get(name).cloned().unwrap_or_default(),
                recurs: false,
                done_field: None,
            };
            let mut defects = Vec::new();
            match &table[name.as_str()] {
                toml::Value::Table(t) => parse_decl(name, t, &mut decl, &mut defects, &mut warnings, link_reg),
                _ => defects.push("must be a table of keys".to_string()),
            }
            entries.push((decl, defects));
        }

        // Cross-entry checks: names (and `renamedFrom` entries) distinct ignoring case; a prefix
        // not shared with another declared type nor with `[ids.prefixes]`.
        let mut by_lower: HashMap<String, Vec<String>> = HashMap::new();
        for (d, _) in &entries {
            by_lower.entry(d.name.to_ascii_lowercase()).or_default().push(d.name.clone());
            for r in &d.renamed_from {
                by_lower.entry(r.to_ascii_lowercase()).or_default().push(format!("{} (renamedFrom of {})", r, d.name));
            }
        }
        let mut prefix_owner: HashMap<String, Vec<String>> = HashMap::new();
        for (d, _) in &entries {
            if let Some(p) = &d.id_prefix {
                prefix_owner.entry(p.clone()).or_default().push(d.name.clone());
            }
        }
        for (d, defects) in &mut entries {
            if let Some(b) = builtin_type_named(&d.name) {
                defects.push(format!("name '{}' is the built-in element type '{b}' — a declared type must have its own name", d.name));
            }
            if let Some(l) = link_names.iter().find(|l| l.eq_ignore_ascii_case(&d.name)) {
                defects.push(format!("name '{}' is the declared link type '{l}'", d.name));
            }
            if let Some(same) = by_lower.get(&d.name.to_ascii_lowercase()) {
                let others: Vec<&str> = same.iter().filter(|o| **o != d.name).map(String::as_str).collect();
                if !others.is_empty() {
                    if others.iter().any(|o| o.contains("renamedFrom")) {
                        defects.push(format!("name '{}' is also a former name of another type ({}) — a rename cycle or collision", d.name, others.join(", ")));
                    } else {
                        defects.push(format!("name '{}' differs only in case from declared type(s) {}", d.name, others.join(", ")));
                    }
                }
            }
            for r in &d.renamed_from {
                if let Some(b) = builtin_type_named(r) {
                    defects.push(format!("renamedFrom '{r}' is the built-in element type '{b}'"));
                }
                if let Some(same) = by_lower.get(&r.to_ascii_lowercase()) {
                    let others: Vec<&str> =
                        same.iter().filter(|o| !o.starts_with(&format!("{r} (renamedFrom of {})", d.name))).map(String::as_str).collect();
                    if !others.is_empty() {
                        defects.push(format!("renamedFrom '{r}' is also {} — a rename cycle or collision", others.join(", ")));
                    }
                }
            }
            if let Some(p) = &d.id_prefix {
                if let Some(owners) = prefix_owner.get(p) {
                    let others: Vec<&str> = owners.iter().filter(|o| **o != d.name).map(String::as_str).collect();
                    if !others.is_empty() {
                        defects.push(format!("idPrefix '{p}' is also the prefix of declared type(s) {}", others.join(", ")));
                    }
                }
                for (ty, list) in id_prefixes {
                    if list.iter().any(|x| x == p) {
                        defects.push(format!("idPrefix '{p}' is an [ids.prefixes] prefix of '{ty}'"));
                    }
                }
            }
        }

        let mut types = Vec::new();
        let mut ignored = Vec::new();
        let mut defects_out = Vec::new();
        for (d, defects) in entries {
            if defects.is_empty() {
                types.push(d);
            } else {
                for m in defects {
                    defects_out.push(format!("[types.{}] {} — declaration ignored", d.name, m));
                }
                ignored.push(d.name);
            }
        }
        defects_out.extend(warnings);
        types.sort_by(|a, b| a.name.cmp(&b.name));
        Self { types, defects: defects_out, ignored, declared: true }
    }

    /// Every valid declaration, sorted by name.
    pub fn types(&self) -> &[UserTypeDecl] {
        &self.types
    }

    /// The `W770` messages.
    pub fn defects(&self) -> &[String] {
        &self.defects
    }

    /// Names of the ignored declarations.
    pub fn ignored(&self) -> &[String] {
        &self.ignored
    }

    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
    }

    /// A `[types]` table is present.
    pub fn is_declared(&self) -> bool {
        self.declared
    }

    pub fn get(&self, name: &str) -> Option<&UserTypeDecl> {
        self.types.iter().find(|t| t.name == name)
    }

    /// The declaration a `type:` value names, directly or as a `renamedFrom` entry; the bool is
    /// true for a former name.
    pub fn lookup(&self, written: &str) -> Option<(&UserTypeDecl, bool)> {
        if let Some(t) = self.get(written) {
            return Some((t, false));
        }
        self.types.iter().find(|t| t.renamed_from.iter().any(|r| r == written)).map(|t| (t, true))
    }

    /// The declaration of an element's type, when it is a declared type.
    pub fn of(&self, et: Option<&ElementType>) -> Option<&UserTypeDecl> {
        match et {
            Some(ElementType::User(r)) => self.get(r.name()),
            _ => None,
        }
    }

    /// The declaration matching `name` ignoring case (for `list <Type>`, `help <Type>`, `template`).
    pub fn get_ignore_case(&self, name: &str) -> Option<&UserTypeDecl> {
        self.types.iter().find(|t| t.name.eq_ignore_ascii_case(name))
    }

    /// The id-identified declaration owning `prefix` (its `idPrefix` or an `[ids.prefixes]` extra).
    pub fn by_prefix(&self, prefix: &str) -> Option<&UserTypeDecl> {
        self.types.iter().find(|t| t.prefixes().contains(&prefix))
    }

    /// The `E005` hint: the declared types, or how to declare one.
    pub fn declared_names_hint(&self) -> String {
        if self.types.is_empty() {
            if self.declared {
                "no valid element types are declared (see W770 on .syscribe.toml) — declare one with a `[types.<Name>]` table in .syscribe.toml".to_string()
            } else {
                "no project element types are declared — to add one, declare a `[types.<Name>]` table in .syscribe.toml (`syscribe help types`)".to_string()
            }
        } else {
            let names: Vec<&str> = self.types.iter().map(|t| t.name.as_str()).collect();
            format!("declared project types: {} (`syscribe types` lists them; `syscribe template` lists the built-in ones)", names.join(", "))
        }
    }
}

/// Parse one `[types.<Name>]` table. Defects ignore the declaration; unknown keys go to `warnings`.
fn parse_decl(
    name: &str,
    t: &toml::Table,
    d: &mut UserTypeDecl,
    defects: &mut Vec<String>,
    warnings: &mut Vec<String>,
    link_reg: &crate::link_types::LinkTypeRegistry,
) {
    if !is_valid_type_name(name) {
        defects.push(format!("name '{name}' is not a valid type name (expected UpperCamel `^[A-Z][A-Za-z0-9]*$`)"));
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut keys: Vec<&String> = t.keys().collect();
    keys.sort();
    for raw in keys {
        let v = &t[raw.as_str()];
        let key = canonical_key(raw);
        if !KNOWN_KEYS.contains(&key.as_str()) {
            warnings.push(format!("[types.{name}] unknown key '{raw}' — key ignored (known: {})", KNOWN_KEYS.join(", ")));
            continue;
        }
        if !seen.insert(key.clone()) {
            defects.push(format!("key '{key}' is given more than once (camelCase and snake_case)"));
            continue;
        }
        match key.as_str() {
            "description" => match v.as_str() {
                Some(s) => d.description = Some(s.to_string()),
                None => defects.push("`description` must be a string".to_string()),
            },
            "idPrefix" => match v.as_str() {
                Some(p) if !crate::resolver::is_valid_id_prefix(p) => {
                    defects.push(format!("idPrefix '{p}' is malformed (expected `^[A-Z][A-Z0-9]{{1,11}}$`)"))
                }
                Some(p) if crate::resolver::STABLE_ID_KINDS.iter().any(|(_, b, _)| *b == p) => {
                    let owner = crate::resolver::STABLE_ID_KINDS.iter().find(|(_, b, _)| *b == p).map(|(t, _, _)| *t).unwrap_or("?");
                    defects.push(format!("idPrefix '{p}' is the built-in prefix of '{owner}'"))
                }
                Some(p) => d.id_prefix = Some(p.to_string()),
                None => defects.push("`idPrefix` must be a string".to_string()),
            },
            "statuses" => match string_list(v) {
                Some(list) => {
                    let mut dup = HashSet::new();
                    for s in &list {
                        if s.trim().is_empty() || s.contains(char::is_whitespace) {
                            defects.push(format!("status '{s}' must be a single word"));
                        } else if !dup.insert(s.clone()) {
                            defects.push(format!("status '{s}' is listed twice"));
                        }
                    }
                    d.statuses = list;
                }
                None => defects.push("`statuses` must be a list of strings".to_string()),
            },
            "fields" => match v.as_table() {
                Some(ft) => {
                    let mut fnames: Vec<&String> = ft.keys().collect();
                    fnames.sort();
                    for f in fnames {
                        match ft[f.as_str()].as_table() {
                            Some(spec) => {
                                if let Some(fd) = parse_field(name, f, spec, defects, warnings) {
                                    d.fields.push(fd);
                                }
                            }
                            None => defects.push(format!("field '{f}' must be a `[types.{name}.fields.{f}]` table")),
                        }
                    }
                }
                None => defects.push("`fields` must be a table of `[types.<Name>.fields.<field>]` entries".to_string()),
            },
            "openFields" => match v.as_bool() {
                Some(b) => d.open_fields = b,
                None => defects.push("`openFields` must be a boolean".to_string()),
            },
            "links" => match string_list(v) {
                Some(list) => {
                    for l in &list {
                        if link_reg.get(l).is_none() {
                            defects.push(format!("links names undeclared link type '{l}' ({})", link_reg.declared_names_hint()));
                        }
                    }
                    d.links = Some(list);
                }
                None => defects.push("`links` must be a list of link-type names".to_string()),
            },
            "traceLinks" => match string_list(v) {
                Some(list) => {
                    for l in &list {
                        if !TRACE_LINKS.contains(&l.as_str()) {
                            defects.push(format!(
                                "traceLinks names '{l}', which a declared type may not hold (admissible: {}; a verifying or deriving kind is a built-in type with a stereotype)",
                                TRACE_LINKS.join(", ")
                            ));
                        }
                    }
                    d.trace_links = list;
                }
                None => defects.push("`traceLinks` must be a list of field names".to_string()),
            },
            "sysmlKind" => match v.as_str() {
                Some(k) if SYSML_KINDS.iter().any(|(x, _)| *x == k) => d.sysml_kind = k.to_string(),
                Some(k) => defects.push(format!(
                    "sysmlKind '{k}' is not one of {}",
                    SYSML_KINDS.iter().map(|(k, _)| *k).collect::<Vec<_>>().join(", ")
                )),
                None => defects.push("`sysmlKind` must be a string".to_string()),
            },
            "home" => match v.as_str() {
                Some(h) if h.split("::").all(crate::resolver::is_basic_name) => d.home = Some(h.to_string()),
                Some(h) => defects.push(format!("home '{h}' is not a package qualified name")),
                None => defects.push("`home` must be a string".to_string()),
            },
            "recurs" => match v.as_bool() {
                Some(b) => d.recurs = b,
                None => defects.push("`recurs` must be a boolean".to_string()),
            },
            "doneField" => match v.as_str() {
                Some(f) => d.done_field = Some(f.to_string()),
                None => defects.push("`doneField` must name a declared date field".to_string()),
            },
            "renamedFrom" => match string_list(v) {
                Some(list) => {
                    for r in &list {
                        if !is_valid_type_name(r) {
                            defects.push(format!("renamedFrom '{r}' is not a valid type name"));
                        }
                        if r == name {
                            defects.push(format!("renamedFrom '{r}' is the type's own name — a rename cycle"));
                        }
                    }
                    d.renamed_from = list;
                }
                None => defects.push("`renamedFrom` must be a list of type names".to_string()),
            },
            "renamed" => match v.as_table() {
                Some(rt) => {
                    for (k, sub) in rt {
                        let target = match k.as_str() {
                            "fields" => &mut d.renamed_fields,
                            "statuses" => &mut d.renamed_statuses,
                            other => {
                                warnings.push(format!("[types.{name}.renamed] unknown key '{other}' — key ignored (known: fields, statuses)"));
                                continue;
                            }
                        };
                        match sub.as_table() {
                            Some(m) => {
                                for (old, new) in m {
                                    match new.as_str() {
                                        Some(n) => {
                                            target.insert(old.clone(), n.to_string());
                                        }
                                        None => defects.push(format!("renamed.{k}.{old} must name the new {k} as a string")),
                                    }
                                }
                            }
                            None => defects.push(format!("renamed.{k} must be a table of `old = \"new\"` entries")),
                        }
                    }
                }
                None => defects.push("`renamed` must be a table `{ fields = {…}, statuses = {…} }`".to_string()),
            },
            _ => {}
        }
    }
    // Recurrence (ADR-SYS-RECUR-001 D8): `doneField` names a declared date field of a recurring type.
    if let Some(f) = &d.done_field {
        match d.field(f) {
            None => defects.push(format!("doneField '{f}' is not a declared field of the type")),
            Some(fd) if fd.ty != FieldType::Date || fd.list => defects.push(format!("doneField '{f}' must be a single `date` field (it is {})", fd.type_label())),
            Some(_) if !d.recurs => defects.push(format!("doneField '{f}' is set but the type does not recur — add `recurs = true`")),
            _ => {}
        }
    }
    // Renames must point at something declared and never shadow a current name; chains are a cycle.
    for (old, new) in &d.renamed_fields {
        if d.field(new).is_none() {
            defects.push(format!("renamed.fields '{old}' → '{new}': no declared field '{new}'"));
        }
        if d.field(old).is_some() {
            defects.push(format!("renamed.fields '{old}' is still a declared field"));
        }
        if d.renamed_fields.contains_key(new) {
            defects.push(format!("renamed.fields '{old}' → '{new}' → … is a rename chain or cycle"));
        }
    }
    for (old, new) in &d.renamed_statuses {
        if !d.statuses.contains(new) {
            defects.push(format!("renamed.statuses '{old}' → '{new}': no declared status '{new}'"));
        }
        if d.statuses.contains(old) {
            defects.push(format!("renamed.statuses '{old}' is still a declared status"));
        }
    }
}

/// Parse one field table; `None` (with a defect) when it is unusable.
fn parse_field(ty: &str, name: &str, t: &toml::Table, defects: &mut Vec<String>, warnings: &mut Vec<String>) -> Option<FieldDecl> {
    let before = defects.len();
    if !crate::resolver::is_basic_name(name) {
        defects.push(format!("field name '{name}' is not a basic name (`^[A-Za-z_][A-Za-z0-9_]*$`)"));
    }
    let mut f = FieldDecl {
        name: name.to_string(),
        ty: FieldType::String,
        values: Vec::new(),
        unit: None,
        range: None,
        pattern: None,
        list: false,
        required: false,
        default: None,
        description: None,
        expires: false,
        lead: None,
    };
    let mut default_raw: Option<&toml::Value> = None;
    let mut range_raw: Option<String> = None;
    let mut keys: Vec<&String> = t.keys().collect();
    keys.sort();
    for raw in keys {
        let v = &t[raw.as_str()];
        let key = canonical_key(raw);
        match key.as_str() {
            "type" => match v.as_str().map(|s| (s, FieldType::parse(s))) {
                Some((_, Some(ft))) => f.ty = ft,
                Some((s, None)) => defects.push(format!(
                    "field '{name}' has unknown value type '{s}' (known: {})",
                    FieldType::ALL.iter().map(|t| t.name()).collect::<Vec<_>>().join(", ")
                )),
                None => defects.push(format!("field '{name}': `type` must be a string")),
            },
            "values" => match string_list(v) {
                Some(l) => f.values = l,
                None => defects.push(format!("field '{name}': `values` must be a list of strings")),
            },
            "unit" => match v.as_str() {
                Some(u) if !u.trim().is_empty() => f.unit = Some(u.trim().to_string()),
                _ => defects.push(format!("field '{name}': `unit` must be a non-empty string")),
            },
            "range" => match v.as_str() {
                Some(r) => range_raw = Some(r.to_string()),
                None => defects.push(format!("field '{name}': `range` must be a string \"lo..hi\"")),
            },
            "pattern" => match v.as_str() {
                Some(p) => match regex::Regex::new(p) {
                    Ok(re) => f.pattern = Some((p.to_string(), re)),
                    Err(e) => defects.push(format!("field '{name}': pattern '{p}' does not compile ({e})")),
                },
                None => defects.push(format!("field '{name}': `pattern` must be a string")),
            },
            "list" | "required" => match v.as_bool() {
                Some(b) => {
                    if key == "list" {
                        f.list = b
                    } else {
                        f.required = b
                    }
                }
                None => defects.push(format!("field '{name}': `{key}` must be a boolean")),
            },
            "default" => default_raw = Some(v),
            "description" => match v.as_str() {
                Some(s) => f.description = Some(s.to_string()),
                None => defects.push(format!("field '{name}': `description` must be a string")),
            },
            "expires" => match v.as_bool() {
                Some(b) => f.expires = b,
                None => defects.push(format!("field '{name}': `expires` must be a boolean")),
            },
            "lead" => match v.as_str().map(crate::recurrence::Period::parse) {
                Some(Ok(p)) => f.lead = Some(p.iso()),
                Some(Err(e)) => defects.push(format!("field '{name}': lead {e}")),
                None => defects.push(format!("field '{name}': `lead` must be a period string such as \"P6M\"")),
            },
            _ => warnings.push(format!(
                "[types.{ty}.fields.{name}] unknown key '{raw}' — key ignored (known: {})",
                FIELD_KEYS.join(", ")
            )),
        }
    }
    if f.ty == FieldType::Enum && f.values.is_empty() {
        defects.push(format!("field '{name}' is an enum with no `values`"));
    }
    if f.ty != FieldType::Enum && !f.values.is_empty() {
        defects.push(format!("field '{name}': `values` is only for an enum"));
    }
    if f.unit.is_some() && !f.ty.numeric() {
        defects.push(format!("field '{name}': `unit` is only for an integer or number"));
    }
    if f.expires && f.ty != FieldType::Date {
        defects.push(format!("field '{name}': `expires` is only for a `date` field (ADR-SYS-RECUR-001 D5)"));
    }
    if f.lead.is_some() && !f.expires {
        defects.push(format!("field '{name}': `lead` needs `expires = true`"));
    }
    if f.pattern.is_some() && f.ty != FieldType::String {
        defects.push(format!("field '{name}': `pattern` is only for a string"));
    }
    if let Some(r) = range_raw {
        if !(f.ty.numeric() || f.ty == FieldType::Date) {
            defects.push(format!("field '{name}': `range` is only for an integer, number or date"));
        } else {
            match parse_range(&r, f.ty) {
                Some(rg) => f.range = Some(rg),
                None => defects.push(format!("field '{name}': range '{r}' is not `lo..hi` of its value type (either end may be empty)")),
            }
        }
    }
    if let Some(dv) = default_raw {
        let y = toml_to_yaml(dv);
        if let Some(p) = check_value(&f, &y, &HashMap::new()) {
            defects.push(format!("field '{name}': default {} {p}", render_scalar(&y)));
        } else {
            f.default = Some(y);
        }
    }
    (defects.len() == before).then_some(f)
}

fn parse_range(r: &str, ty: FieldType) -> Option<Range> {
    let (a, b) = r.split_once("..")?;
    let bound = |s: &str| -> Option<Option<Bound>> {
        let s = s.trim();
        if s.is_empty() || s == "*" {
            return Some(None);
        }
        if ty == FieldType::Date {
            crate::amendments::is_iso_date(s).then(|| Some(Bound::Date(s.to_string())))
        } else {
            s.parse::<f64>().ok().map(|n| Some(Bound::Num(n)))
        }
    };
    let lo = bound(a)?;
    let hi = bound(b)?;
    if lo.is_none() && hi.is_none() {
        return None;
    }
    Some(Range { lo, hi, text: r.to_string() })
}

/// A TOML value as YAML (a TOML date becomes its ISO string).
fn toml_to_yaml(v: &toml::Value) -> Y {
    match v {
        toml::Value::String(s) => Y::String(s.clone()),
        toml::Value::Integer(i) => Y::Number((*i).into()),
        toml::Value::Float(f) => Y::Number((*f).into()),
        toml::Value::Boolean(b) => Y::Bool(*b),
        toml::Value::Datetime(d) => Y::String(d.to_string()),
        toml::Value::Array(a) => Y::Sequence(a.iter().map(toml_to_yaml).collect()),
        toml::Value::Table(t) => {
            Y::Mapping(t.iter().map(|(k, v)| (Y::String(k.clone()), toml_to_yaml(v))).collect())
        }
    }
}

fn string_list(v: &toml::Value) -> Option<Vec<String>> {
    match v {
        toml::Value::String(s) => Some(vec![s.clone()]),
        toml::Value::Array(a) => a.iter().map(|x| x.as_str().map(str::to_string)).collect(),
        _ => None,
    }
}

// ── Process-wide and per-walk registries ──────────────────────────────────────

thread_local! {
    static SCOPED: RefCell<Option<Arc<UserTypeRegistry>>> = const { RefCell::new(None) };
}

static ACTIVE: OnceLock<RwLock<Arc<UserTypeRegistry>>> = OnceLock::new();

/// Install the process-wide registry (the loaded model's vocabulary), used when parsing outside a
/// walk. Installed by `ValidateConfig::with_model_root`, mirroring `link_types::install`.
pub fn install(reg: &UserTypeRegistry) {
    let lock = ACTIVE.get_or_init(|| RwLock::new(Arc::new(UserTypeRegistry::default())));
    if let Ok(mut w) = lock.write() {
        *w = Arc::new(reg.clone());
    }
}

/// The registry in effect: the one of the walk running on this thread, else the installed one.
pub fn active() -> Arc<UserTypeRegistry> {
    if let Some(r) = SCOPED.with(|s| s.borrow().clone()) {
        return r;
    }
    ACTIVE.get().and_then(|l| l.read().ok().map(|r| r.clone())).unwrap_or_default()
}

/// Run `f` with `reg` as this thread's registry (a walk of one model), restoring the previous one.
pub fn with_registry<R>(reg: Arc<UserTypeRegistry>, f: impl FnOnce() -> R) -> R {
    let prev = SCOPED.with(|s| s.borrow_mut().replace(reg));
    struct Restore(Option<Arc<UserTypeRegistry>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let p = self.0.take();
            SCOPED.with(|s| *s.borrow_mut() = p);
        }
    }
    let _g = Restore(prev);
    f()
}

// ── Classification ────────────────────────────────────────────────────────────

/// After `RawFrontmatter` deserialization: a `type:` value the built-in inventory does not know
/// becomes [`ElementType::User`] when the active registry declares it, and the top-level keys as
/// written are recorded for `W771`/`E771`. Untouched when no type is declared, so a model without
/// a `[types]` table parses exactly as before.
pub fn classify(fm: &mut RawFrontmatter, yaml: &str) {
    if fm.element_type != Some(ElementType::Unknown) {
        return;
    }
    let reg = active();
    if reg.is_empty() {
        return;
    }
    let Ok(Y::Mapping(map)) = serde_yaml::from_str::<Y>(yaml) else { return };
    let Some(written) = map.get(Y::from("type")).and_then(Y::as_str) else { return };
    let Some((decl, _)) = reg.lookup(written) else { return };
    fm.element_type = Some(ElementType::User(UserTypeRef::new(&decl.name, written, decl.is_id_identified())));
    fm.user_type_keys = map.keys().filter_map(|k| k.as_str().map(str::to_string)).collect();
}

// ── Values ────────────────────────────────────────────────────────────────────

/// A scalar as a reader sees it.
pub fn render_scalar(v: &Y) -> String {
    match v {
        Y::String(s) => s.clone(),
        Y::Number(n) => n.to_string(),
        Y::Bool(b) => b.to_string(),
        Y::Null => "null".to_string(),
        Y::Sequence(s) => format!("[{}]", s.iter().map(render_scalar).collect::<Vec<_>>().join(", ")),
        Y::Mapping(_) => "{…}".to_string(),
        Y::Tagged(t) => render_scalar(&t.value),
    }
}

/// A numeric value in the field's declared unit: a bare number, or `"<number> <unit>"` of the
/// same dimension (converted). `Err` names the problem.
pub fn number_in_unit(f: &FieldDecl, v: &Y) -> Result<f64, String> {
    let (num, unit): (f64, Option<String>) = match v {
        Y::Number(n) => (n.as_f64().ok_or("is not a number")?, None),
        Y::String(s) => {
            let s = s.trim();
            let (a, b) = match s.split_once(char::is_whitespace) {
                Some((a, b)) => (a, Some(b.trim().to_string())),
                None => (s, None),
            };
            let n = a.parse::<f64>().map_err(|_| "is not a number".to_string())?;
            (n, b)
        }
        _ => return Err("is not a number".to_string()),
    };
    let Some(u) = unit else { return Ok(num) };
    let Some(declared) = &f.unit else {
        return Err(format!("carries a unit '{u}' but the field declares none"));
    };
    if &u == declared {
        return Ok(num);
    }
    match (crate::expr::unit_affine(&u), crate::expr::unit_affine(declared)) {
        (Some((s1, o1, d1)), Some((s2, o2, d2))) => {
            if d1 != d2 {
                Err(format!("has unit '{u}' of another dimension than '{declared}'"))
            } else {
                Ok((num * s1 + o1 - o2) / s2)
            }
        }
        _ => Err(format!("has unit '{u}', not the declared '{declared}'")),
    }
}

/// Check one value against its field. `None` when it conforms, else what is wrong (`E770`).
pub fn check_value(f: &FieldDecl, v: &Y, users: &HashMap<String, String>) -> Option<String> {
    match (f.list, v) {
        (true, Y::Sequence(items)) => {
            for it in items {
                if let Some(p) = check_scalar(f, it, users) {
                    return Some(format!("entry {}: {p}", render_scalar(it)));
                }
            }
            None
        }
        (true, _) => Some("is a single value where a list is declared".to_string()),
        (false, Y::Sequence(_)) => Some("is a list where a single value is declared".to_string()),
        (false, v) => check_scalar(f, v, users),
    }
}

fn check_scalar(f: &FieldDecl, v: &Y, users: &HashMap<String, String>) -> Option<String> {
    if matches!(v, Y::Mapping(_) | Y::Sequence(_) | Y::Null) {
        return Some("is not a scalar".to_string());
    }
    match f.ty {
        FieldType::String => {
            let s = match v {
                Y::String(s) => s.clone(),
                Y::Number(n) => n.to_string(),
                _ => return Some("is not a string".to_string()),
            };
            if let Some((p, re)) = &f.pattern {
                if !re.is_match(&s) {
                    return Some(format!("does not match the pattern `{p}`"));
                }
            }
            None
        }
        FieldType::Integer | FieldType::Number => {
            let n = match number_in_unit(f, v) {
                Ok(n) => n,
                Err(e) => return Some(e),
            };
            if f.ty == FieldType::Integer && (n.fract().abs() > 1e-9) {
                return Some("is not an integer".to_string());
            }
            if let Some(r) = &f.range {
                let below = matches!(&r.lo, Some(Bound::Num(lo)) if n < *lo);
                let above = matches!(&r.hi, Some(Bound::Num(hi)) if n > *hi);
                if below || above {
                    return Some(format!("is outside the range {}", r.text));
                }
            }
            None
        }
        FieldType::Boolean => (!matches!(v, Y::Bool(_))).then(|| "is not a boolean (true or false)".to_string()),
        FieldType::Date => {
            let Some(s) = v.as_str() else { return Some("is not a date (YYYY-MM-DD)".to_string()) };
            if !crate::amendments::is_iso_date(s) {
                return Some("is not a date (YYYY-MM-DD, a real calendar day)".to_string());
            }
            if let Some(r) = &f.range {
                let below = matches!(&r.lo, Some(Bound::Date(lo)) if s < lo.as_str());
                let above = matches!(&r.hi, Some(Bound::Date(hi)) if s > hi.as_str());
                if below || above {
                    return Some(format!("is outside the range {}", r.text));
                }
            }
            None
        }
        FieldType::Datetime => match v.as_str() {
            Some(s) if crate::result_records::is_rfc3339(s) => None,
            _ => Some("is not an RFC 3339 date-time (YYYY-MM-DDTHH:MM:SSZ)".to_string()),
        },
        FieldType::Enum => match v.as_str() {
            Some(s) if f.values.iter().any(|x| x == s) => None,
            _ => Some(format!("is not one of {}", f.values.join(", "))),
        },
        FieldType::User => match v.as_str() {
            Some(s) if !crate::resolver::is_valid_username(s) => {
                Some("is not a valid username (lowercase, starting with a letter or underscore, max 32 chars)".to_string())
            }
            Some(s) if !users.is_empty() && !users.contains_key(s) => Some("is not a user declared in [users]".to_string()),
            Some(_) => None,
            None => Some("is not a username".to_string()),
        },
    }
}

/// The value of `field` on `elem` as authored (under its current or a former key), else its
/// default. The bool is true for a default.
pub fn effective_value<'a>(fm: &'a RawFrontmatter, decl: &'a UserTypeDecl, field: &'a FieldDecl) -> Option<(&'a Y, bool)> {
    if let Some(v) = fm.custom_fields.get(&field.name) {
        return Some((v, false));
    }
    for (old, new) in &decl.renamed_fields {
        if new == &field.name {
            if let Some(v) = fm.custom_fields.get(old) {
                return Some((v, false));
            }
        }
    }
    field.default.as_ref().map(|d| (d, true))
}

/// One row of a declared-field table (`show`, the web detail panel, `export-html`).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldRow {
    pub name: String,
    /// Display value, with the unit (converted to the declared one).
    pub value: String,
    pub value_type: String,
    pub is_default: bool,
    pub description: Option<String>,
}

/// The declared-field rows of an element of a declared type: present or defaulted fields, in
/// declaration order.
pub fn field_rows(elem: &RawElement, decl: &UserTypeDecl) -> Vec<FieldRow> {
    decl.fields
        .iter()
        .filter_map(|f| {
            let (v, is_default) = effective_value(&elem.frontmatter, decl, f)?;
            Some(FieldRow {
                name: f.name.clone(),
                value: display_value(f, v),
                value_type: f.type_label(),
                is_default,
                description: f.description.clone(),
            })
        })
        .collect()
}

/// A value for display: a number in the declared unit (`1800 min` for `"30 h"`).
pub fn display_value(f: &FieldDecl, v: &Y) -> String {
    match v {
        Y::Sequence(items) => items.iter().map(|i| display_value(f, i)).collect::<Vec<_>>().join(", "),
        _ if f.ty.numeric() => match number_in_unit(f, v) {
            Ok(n) => match &f.unit {
                Some(u) => format!("{} {u}", crate::expr::format_number(n)),
                None => crate::expr::format_number(n),
            },
            Err(_) => render_scalar(v),
        },
        _ => render_scalar(v),
    }
}

/// A declared scalar field as a value reference reads it: `(value, unit)`.
pub fn field_scalar(elem: &RawElement, decl: &UserTypeDecl, field: &str) -> Option<(String, Option<String>)> {
    let f = decl.field(field)?;
    let (v, _) = effective_value(&elem.frontmatter, decl, f)?;
    if f.list {
        return None;
    }
    if f.ty.numeric() {
        let n = number_in_unit(f, v).ok()?;
        return Some((crate::expr::format_number(n), f.unit.clone()));
    }
    Some((render_scalar(v), None))
}

/// A typed value for `--where custom.<field><op><value>` comparison.
#[derive(Debug, Clone, PartialEq)]
pub enum Typed {
    Num(f64),
    Date(String),
}

/// The comparable value of `field` on `elem` when its declaration makes it numeric or a date.
pub fn typed_value(elem: &RawElement, decl: &UserTypeDecl, field: &str) -> Option<Typed> {
    let f = decl.field(field)?;
    let (v, _) = effective_value(&elem.frontmatter, decl, f)?;
    match f.ty {
        FieldType::Integer | FieldType::Number => number_in_unit(f, v).ok().map(Typed::Num),
        FieldType::Date => v.as_str().filter(|s| crate::amendments::is_iso_date(s)).map(|s| Typed::Date(s.to_string())),
        FieldType::Datetime => v.as_str().map(|s| Typed::Date(s.to_string())),
        _ => None,
    }
}

/// Whether some declared type declares `field` as a number, integer, date or date-time (the
/// `--where custom.<field>` ordering operators are accepted for it).
pub fn is_ordered_field(reg: &UserTypeRegistry, field: &str) -> bool {
    reg.types().iter().any(|t| {
        t.field(field).is_some_and(|f| matches!(f.ty, FieldType::Integer | FieldType::Number | FieldType::Date | FieldType::Datetime))
    })
}

// ── Element checks ────────────────────────────────────────────────────────────

/// The findings of one element of a declared type (D4): `E004` (id, name, required fields),
/// `E006`, `E007`, `E770`, `E771`, `W771`, `W772`. Empty for any other element.
pub fn element_findings(
    elem: &RawElement,
    reg: &UserTypeRegistry,
    link_reg: &crate::link_types::LinkTypeRegistry,
    users: &HashMap<String, String>,
) -> Vec<Finding> {
    let fm = &elem.frontmatter;
    let Some(ElementType::User(r)) = &fm.element_type else { return Vec::new() };
    let Some(decl) = reg.get(r.name()) else { return Vec::new() };
    let file = elem.file_path.as_str();
    let label = fm.id.clone().unwrap_or_else(|| elem.qualified_name.clone());
    let mut out = Vec::new();
    let err = |code: &'static str, m: String| Finding { code, file: file.to_string(), message: m, severity: Severity::Error };
    let warn = |code: &'static str, m: String| Finding { code, file: file.to_string(), message: m, severity: Severity::Warning };

    if r.renamed() {
        out.push(warn(
            "W772",
            format!("'{label}' uses the former type name '{}' — the type is now '{}'; `syscribe types migrate` rewrites it", r.written(), decl.name),
        ));
    }

    // Identity (D5).
    if let Some(p) = &decl.id_prefix {
        match fm.id.as_deref() {
            None => out.push(err("E004", format!("`id` is required on {} (a {p}-* id; `syscribe next-id {p}-<AREA>`)", decl.name))),
            Some(id) if !decl.id_matches(id) => out.push(err(
                "E006",
                format!(
                    "`id` '{id}' does not match the {} id pattern `{}(-[A-Z0-9]{{2,12}})*-[0-9]{{3,8}}`{}",
                    decl.name,
                    p,
                    if decl.extra_prefixes.is_empty() { String::new() } else { format!(" (also accepted: {})", decl.extra_prefixes.join(", ")) }
                ),
            )),
            _ => {}
        }
        if fm.name.as_deref().is_none_or(|n| n.trim().is_empty()) {
            out.push(err("E004", format!("`name` is required on {}", decl.name)));
        }
    }

    // Lifecycle (REQ-TRS-USERTYPE-004).
    if let Some(s) = fm.status.as_deref() {
        if decl.statuses.is_empty() {
            out.push(err("E007", format!("`status: {s}` on '{label}' — the type {} declares no lifecycle (`statuses = []`), so it takes no status", decl.name)));
        } else {
            match decl.canonical_status(s) {
                Some((new, true)) => out.push(warn(
                    "W772",
                    format!("'{label}' uses the former status '{s}' — it is now '{new}'; `syscribe types migrate` rewrites it"),
                )),
                Some(_) => {}
                None => out.push(err("E007", format!("`status: {s}` on '{label}' is not a status of {} (declared: {})", decl.name, decl.statuses.join(", ")))),
            }
        }
    }

    // Fields (REQ-TRS-USERTYPE-003).
    let mut present: HashSet<&str> = HashSet::new();
    for (key, value) in &fm.custom_fields {
        match decl.field_for_key(key) {
            Some((f, renamed)) => {
                present.insert(f.name.as_str());
                if renamed {
                    out.push(warn(
                        "W772",
                        format!("custom_fields key '{key}' on '{label}' is the former name of '{}' — `syscribe types migrate` rewrites it", f.name),
                    ));
                }
                if let Some(p) = check_value(f, value, users) {
                    out.push(err(
                        "E770",
                        format!("custom_fields.{} = {} on '{label}' {p} (declared: {})", f.name, render_scalar(value), f.type_label()),
                    ));
                }
            }
            None if decl.open_fields || key.starts_with("mg_") => {}
            None => out.push(warn("W771", format!("custom_fields key '{key}' on '{label}' is not a field of {} ({})", decl.name, field_names_hint(decl)))),
        }
    }
    for f in &decl.fields {
        if f.required && !present.contains(f.name.as_str()) && f.default.is_none() {
            out.push(err("E004", format!("required field `custom_fields.{}` is absent on '{label}' ({})", f.name, f.type_label())));
        }
    }

    // Links (REQ-TRS-USERTYPE-005).
    if let (Some(admitted), crate::link_types::LinksField::Entries(entries)) = (&decl.links, crate::link_types::parse_links(fm)) {
        for key in entries.into_iter().filter(|e| e.key_ok).map(|e| e.key) {
            if !admitted.contains(&key) && link_reg.get(&key).is_some() {
                out.push(err(
                    "E771",
                    format!(
                        "`links.{key}` on '{label}' is not admitted by {} (admitted link types: {})",
                        decl.name,
                        if admitted.is_empty() { "none".to_string() } else { admitted.join(", ") }
                    ),
                ));
            }
        }
    }
    let mut keys: Vec<&str> = fm.user_type_keys.iter().map(String::as_str).collect();
    keys.sort_unstable();
    for key in keys {
        if COMMON_FIELDS.contains(&key) || decl.trace_links.iter().any(|t| t == key) {
            continue;
        }
        // ADR-SYS-RECUR-001 D8: a recurring type takes `recurs:`, and `completions:` unless it has a `doneField`.
        if decl.recurs && (key == "recurs" || (key == "completions" && decl.done_field.is_none())) {
            continue;
        }
        if RELATIONSHIP_FIELDS.contains(&key) {
            out.push(err(
                "E771",
                format!(
                    "`{key}` on '{label}' is a built-in relationship {} does not admit (traceLinks: {})",
                    decl.name,
                    if decl.trace_links.is_empty() { "none".to_string() } else { decl.trace_links.join(", ") }
                ),
            ));
        } else {
            out.push(warn(
                "W771",
                format!(
                    "field '{key}' on '{label}' is not a field of {} — a declared type takes {} and its declared fields under `custom_fields:`",
                    decl.name,
                    COMMON_FIELDS.join(", ")
                ),
            ));
        }
    }
    out
}

fn field_names_hint(decl: &UserTypeDecl) -> String {
    if decl.fields.is_empty() {
        "it declares no fields; set `openFields = true` to allow any".to_string()
    } else {
        format!("declared: {}", decl.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", "))
    }
}

/// The `W770` findings of a model's `[types]` table, reported on its `.syscribe.toml`.
pub fn declaration_findings(reg: &UserTypeRegistry, cfg_file: &str) -> Vec<Finding> {
    reg.defects()
        .iter()
        .map(|m| Finding { code: "W770", file: cfg_file.to_string(), message: m.clone(), severity: Severity::Warning })
        .collect()
}

// ── Surfaces ──────────────────────────────────────────────────────────────────

fn field_json(f: &FieldDecl) -> serde_json::Value {
    serde_json::json!({
        "name": f.name,
        "type": f.ty.name(),
        "values": if f.values.is_empty() { serde_json::Value::Null } else { serde_json::json!(f.values) },
        "unit": f.unit,
        "range": f.range.as_ref().map(|r| r.text.clone()),
        "pattern": f.pattern.as_ref().map(|p| p.0.clone()),
        "list": f.list,
        "required": f.required,
        "default": f.default.as_ref().and_then(|d| serde_json::to_value(d).ok()),
        "description": f.description,
        "expires": f.expires,
        "lead": f.lead,
    })
}

/// One declared type as JSON (`types --json`, MCP `element_types`).
pub fn type_json(t: &UserTypeDecl, counts: Option<&HashMap<String, usize>>) -> serde_json::Value {
    serde_json::json!({
        "name": t.name,
        "description": t.description,
        "identity": if t.is_id_identified() { "id" } else { "name" },
        "idPrefix": t.id_prefix,
        "extraPrefixes": t.extra_prefixes,
        "statuses": t.statuses,
        "fields": t.fields.iter().map(field_json).collect::<Vec<_>>(),
        "openFields": t.open_fields,
        "links": t.links,
        "traceLinks": t.trace_links,
        "sysmlKind": t.sysml_kind,
        "home": t.home,
        "renamedFrom": t.renamed_from,
        "renamed": { "fields": t.renamed_fields, "statuses": t.renamed_statuses },
        "recurs": t.recurs,
        "doneField": t.done_field,
        "elements": counts.map(|c| c.get(&t.name).copied().unwrap_or(0)),
    })
}

/// The element count of each declared type.
pub fn instance_counts(elements: &[RawElement]) -> HashMap<String, usize> {
    let mut m = HashMap::new();
    for e in elements {
        if let Some(ElementType::User(r)) = &e.frontmatter.element_type {
            *m.entry(r.name().to_string()).or_insert(0) += 1;
        }
    }
    m
}

/// `types --json` / MCP `element_types`: the declared vocabulary and every ignored declaration
/// with its `W770` reason (REQ-TRS-USERTYPE-006).
pub fn types_json(elements: &[RawElement], reg: &UserTypeRegistry) -> serde_json::Value {
    let counts = instance_counts(elements);
    serde_json::json!({
        "types": reg.types().iter().map(|t| type_json(t, Some(&counts))).collect::<Vec<_>>(),
        "ignored": reg.defects(),
    })
}

/// A one-line summary of a declared type for lists.
pub fn summary_line(t: &UserTypeDecl) -> String {
    let ident = match &t.id_prefix {
        Some(p) => format!("id-identified, {p}-*"),
        None => "name-identified".to_string(),
    };
    let statuses = if t.statuses.is_empty() { "no lifecycle".to_string() } else { t.statuses.join(" · ") };
    format!("**{}** ({ident}; status: {statuses}) — {}", t.name, t.description.as_deref().unwrap_or("(no description)"))
}

/// A markdown description of a declared type: what `help <Type>` and `types` print.
pub fn help_text(t: &UserTypeDecl, link_reg: &crate::link_types::LinkTypeRegistry) -> String {
    let mut s = format!("# {} — project element type\n\n", t.name);
    s.push_str(&format!("{}\n\n", t.description.as_deref().unwrap_or("(no description)")));
    s.push_str("Declared in `[types.");
    s.push_str(&t.name);
    s.push_str("]` of the model's `.syscribe.toml` (ADR-SYS-USERTYPE-001). A declared type is standalone: it takes the common fields, its declared fields under `custom_fields:`, its admitted `links:` and `traceLinks`.\n\n");
    s.push_str("## Identity\n\n");
    match &t.id_prefix {
        Some(p) => {
            s.push_str(&format!(
                "Id-identified: `id: {p}-<AREA>-001` and `name:` are required; the file is `<id>.md`. Next free id: `syscribe -m <root> next-id {p}-<AREA>`.\n"
            ));
            if !t.extra_prefixes.is_empty() {
                s.push_str(&format!("Also accepted prefixes ([ids.prefixes]): {}.\n", t.extra_prefixes.join(", ")));
            }
        }
        None => s.push_str("Name-identified: the file stem is the identity (a basic name, W042); `name:` is the label.\n"),
    }
    if let Some(h) = &t.home {
        s.push_str(&format!("New elements go under `{h}`.\n"));
    }
    s.push_str("\n## Lifecycle\n\n");
    if t.statuses.is_empty() {
        s.push_str("None: the type takes no `status:` (E007).\n");
    } else {
        s.push_str(&format!("`status:` {} (initial: {}; any other is E007).\n", t.statuses.join(" | "), t.statuses[0]));
    }
    s.push_str("\n## Fields (under `custom_fields:`)\n\n");
    if t.fields.is_empty() {
        s.push_str("None declared.\n");
    } else {
        s.push_str("| Field | Type | Required | Default | Description |\n|---|---|---|---|---|\n");
        for f in &t.fields {
            let mut ty = f.type_label();
            if let Some(r) = &f.range {
                ty.push_str(&format!(", range {}", r.text));
            }
            if let Some((p, _)) = &f.pattern {
                ty.push_str(&format!(", pattern `{p}`"));
            }
            s.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                f.name,
                ty.replace('|', "\\|"),
                if f.required { "yes" } else { "no" },
                f.default.as_ref().map(render_scalar).unwrap_or_default(),
                f.description.as_deref().unwrap_or("")
            ));
        }
    }
    s.push_str(&format!(
        "\nAn ill-typed value is E770; a key not declared here is W771{}.\n",
        if t.open_fields { " (off: `openFields = true`)" } else { "" }
    ));
    s.push_str("\n## Links\n\n");
    match &t.links {
        None => s.push_str("`links:` any declared link type.\n"),
        Some(l) if l.is_empty() => s.push_str("`links:` none.\n"),
        Some(l) => {
            for n in l {
                let d = link_reg.get(n).and_then(|d| d.description.clone()).unwrap_or_default();
                s.push_str(&format!("- `links: {{ {n}: <ref> }}` {d}\n"));
            }
        }
    }
    if !t.trace_links.is_empty() {
        s.push_str(&format!("- built-in trace fields: {}\n", t.trace_links.join(", ")));
    }
    s.push_str("\nAny other link type or relationship field is E771.\n");
    if !t.renamed_from.is_empty() || !t.renamed_fields.is_empty() || !t.renamed_statuses.is_empty() {
        s.push_str("\n## Former names\n\n");
        for r in &t.renamed_from {
            s.push_str(&format!("- type `{r}` → `{}`\n", t.name));
        }
        for (o, n) in &t.renamed_fields {
            s.push_str(&format!("- field `{o}` → `{n}`\n"));
        }
        for (o, n) in &t.renamed_statuses {
            s.push_str(&format!("- status `{o}` → `{n}`\n"));
        }
        s.push_str("\nA former name is W772; `syscribe types migrate` rewrites it.\n");
    }
    s.push_str(&format!(
        "\n## Commands\n\n    syscribe -m <root> template {n}\n    syscribe -m <root> list {n} [--where custom.<field>…]\n    syscribe -m <root> set <element> custom.<field>=<value>\n    syscribe -m <root> types [--json]\n",
        n = t.name
    ));
    s
}

/// A placeholder for a field in a template.
fn placeholder(f: &FieldDecl) -> String {
    format!("<{}>", f.name)
}

/// An example value for an optional field in a template (commented out).
fn example_value(f: &FieldDecl) -> String {
    if let Some(d) = &f.default {
        return render_scalar(d);
    }
    let one = match f.ty {
        FieldType::String => "\"…\"".to_string(),
        FieldType::Integer | FieldType::Number => match &f.range {
            Some(Range { lo: Some(Bound::Num(n)), .. }) => crate::expr::format_number(*n),
            _ => "0".to_string(),
        },
        FieldType::Boolean => "false".to_string(),
        FieldType::Date => "2026-01-01".to_string(),
        FieldType::Datetime => "2026-01-01T09:00:00Z".to_string(),
        FieldType::Enum => f.values.first().cloned().unwrap_or_default(),
        FieldType::User => "alice".to_string(),
    };
    if f.list {
        format!("[{one}]")
    } else {
        one
    }
}

/// A field's template comment: type, unit, values, range, description.
fn field_comment(f: &FieldDecl) -> String {
    let mut parts = Vec::new();
    if f.required {
        parts.push("required".to_string());
    }
    parts.push(match f.ty {
        FieldType::Enum => f.values.join(" | "),
        _ => f.type_label(),
    });
    if let Some(r) = &f.range {
        parts.push(format!("range {}", r.text));
    }
    if let Some((p, _)) = &f.pattern {
        parts.push(format!("pattern {p}"));
    }
    if let Some(d) = &f.description {
        parts.push(d.clone());
    }
    parts.join(" — ")
}

/// `template <Type>` for a declared type (REQ-TRS-USERTYPE-007): identity fields, every required
/// field with a placeholder, the rest commented, enum values and units as comments, the `home`
/// package as the suggested location.
pub fn template(t: &UserTypeDecl, link_reg: &crate::link_types::LinkTypeRegistry) -> String {
    let mut s = String::from("---\n");
    s.push_str(&format!("type: {}{}# {}\n", t.name, " ".repeat(26usize.saturating_sub(t.name.len())), t.description.as_deref().unwrap_or("a project element type")));
    let file = if t.is_id_identified() { "<id>.md" } else { "<Name>.md" };
    match &t.home {
        Some(h) => s.push_str(&format!("# save as {}/{file} (the type's home package)\n", h.replace("::", "/"))),
        None => s.push_str(&format!("# save as <package dir>/{file}\n")),
    }
    if let Some(p) = &t.id_prefix {
        s.push_str(&format!("id: {p}-PREFIX-001          # next free id: syscribe -m <root> next-id {p}-<AREA>; file name = <id>.md\n"));
        s.push_str("name: \"<name>\"\n");
    } else {
        s.push_str("name: \"<name>\"              # the file stem (a basic name) is the identity\n");
    }
    if let Some(first) = t.statuses.first() {
        s.push_str(&format!("status: {first}{}# {}\n", " ".repeat(20usize.saturating_sub(first.len())), t.statuses.join(" | ")));
    }
    if !t.fields.is_empty() {
        s.push_str("custom_fields:\n");
        for f in t.fields.iter().filter(|f| f.required && f.default.is_none()) {
            s.push_str(&format!("  {}: {}   # {}\n", f.name, placeholder(f), field_comment(f)));
        }
        for f in t.fields.iter().filter(|f| !(f.required && f.default.is_none())) {
            s.push_str(&format!("  # {}: {}   # {}\n", f.name, example_value(f), field_comment(f)));
        }
    }
    let admitted: Vec<&crate::link_types::LinkTypeDecl> = match &t.links {
        Some(l) => l.iter().filter_map(|n| link_reg.get(n)).collect(),
        None => Vec::new(),
    };
    if !admitted.is_empty() {
        let required: Vec<_> = admitted.iter().filter(|d| d.cardinality.min > 0).collect();
        if required.is_empty() {
            s.push_str("# links:\n");
        } else {
            s.push_str("links:\n");
        }
        for d in &admitted {
            let target = d.target_types.as_ref().and_then(|v| v.first().cloned()).unwrap_or_else(|| "element".to_string());
            let line = format!("{}: <{}>   # {} ({}){}", d.name, target, d.description.as_deref().unwrap_or(""), d.cardinality, if d.cardinality.min > 0 { ", required" } else { "" });
            if d.cardinality.min > 0 {
                s.push_str(&format!("  {line}\n"));
            } else if required.is_empty() {
                s.push_str(&format!("#   {line}\n"));
            } else {
                s.push_str(&format!("  # {line}\n"));
            }
        }
    }
    for tl in &t.trace_links {
        s.push_str(&format!("# {tl}: [<ref>]\n"));
    }
    s.push_str("# tags: []\n---\n\n");
    s.push_str(&format!("{}\n", t.description.as_deref().unwrap_or("Describe it here.")));
    s
}

/// The `## Project element types` section appended to `--agent-instructions` for a model that
/// declares types (REQ-TRS-USERTYPE-006). `None` when none is declared.
pub fn agent_instructions_section(reg: &UserTypeRegistry) -> Option<String> {
    if reg.is_empty() && reg.defects().is_empty() {
        return None;
    }
    let mut s = String::from("## Project element types\n\n");
    s.push_str(
        "This project declares its own element types in `[types]` of `.syscribe.toml`. Use only these and the built-in types — never invent a type: an unknown `type:` is E005. Run `syscribe -m <root> types` for the full declarations and `syscribe -m <root> template <Type>` for a skeleton. Declared fields go under `custom_fields:` and are typed (E770 on a bad value, W771 on an undeclared key); relationships go under `links:` (only the link types each type admits, E771).\n\n",
    );
    for t in reg.types() {
        s.push_str(&format!("- {}\n", summary_line(t)));
        if !t.fields.is_empty() {
            let fs: Vec<String> = t.fields.iter().map(|f| format!("{}{}: {}", f.name, if f.required { "*" } else { "" }, f.type_label())).collect();
            s.push_str(&format!("  - fields: {}\n", fs.join("; ")));
        }
        if let Some(l) = &t.links {
            if !l.is_empty() {
                s.push_str(&format!("  - links: {}\n", l.join(", ")));
            }
        }
        if !t.trace_links.is_empty() {
            s.push_str(&format!("  - trace fields: {}\n", t.trace_links.join(", ")));
        }
    }
    if !reg.defects().is_empty() {
        s.push_str("\nIgnored declarations (W770 — fix the config before using them):\n\n");
        for d in reg.defects() {
            s.push_str(&format!("- {d}\n"));
        }
    }
    Some(s)
}

// ── Migration ─────────────────────────────────────────────────────────────────

/// One rewrite `types migrate` makes to a file.
#[derive(Debug, Clone, PartialEq)]
pub struct MigrationChange {
    pub description: String,
}

/// Rewrite the former names in one element file's text (REQ-TRS-USERTYPE-009): `type:` from a
/// `renamedFrom` entry, `status:` from `renamed.statuses`, `custom_fields:` keys from
/// `renamed.fields`; with `drop`, remove those undeclared `custom_fields:` keys (and their nested
/// lines). Never touches an `id`, a value or a status without a `renamed` entry. `None` when
/// nothing changes.
pub fn migrate_text(text: &str, elem: &RawElement, decl: &UserTypeDecl, drop: &[String]) -> Option<(String, Vec<MigrationChange>)> {
    let (fm, _body) = crate::frontmatter::split_frontmatter(text);
    let fm = fm?;
    let fmv = &elem.frontmatter;
    let mut changes = Vec::new();
    let mut out_lines: Vec<String> = Vec::new();
    let lines: Vec<&str> = fm.lines().collect();
    let mut i = 0;
    let mut in_custom = false;
    let mut custom_indent: Option<usize> = None;
    while i < lines.len() {
        let line = lines[i];
        let indent = line.len() - line.trim_start().len();
        let trimmed = line.trim_start();
        if indent == 0 && !trimmed.is_empty() && !trimmed.starts_with('#') {
            in_custom = trimmed.starts_with("custom_fields:");
            custom_indent = None;
            if let Some(rest) = trimmed.strip_prefix("type:") {
                let v = rest.trim().trim_matches(|c| c == '"' || c == '\'');
                if v != decl.name && decl.renamed_from.iter().any(|r| r == v) {
                    changes.push(MigrationChange { description: format!("type: {v} → {}", decl.name) });
                    out_lines.push(format!("type: {}", decl.name));
                    i += 1;
                    continue;
                }
            }
            if let Some(rest) = trimmed.strip_prefix("status:") {
                let (val, comment) = split_comment(rest);
                let v = val.trim().trim_matches(|c| c == '"' || c == '\'');
                if let Some(new) = decl.renamed_statuses.get(v).filter(|n| decl.statuses.contains(n)) {
                    changes.push(MigrationChange { description: format!("status: {v} → {new}") });
                    out_lines.push(format!("status: {new}{comment}"));
                    i += 1;
                    continue;
                }
            }
            out_lines.push(line.to_string());
            i += 1;
            continue;
        }
        if in_custom && !trimmed.is_empty() && !trimmed.starts_with('#') {
            let ci = *custom_indent.get_or_insert(indent);
            if indent == ci {
                if let Some((key, rest)) = trimmed.split_once(':') {
                    let key_clean = key.trim().trim_matches(|c| c == '"' || c == '\'');
                    if drop.iter().any(|d| d == key_clean) && decl.field(key_clean).is_none() && fmv.custom_fields.contains_key(key_clean) {
                        changes.push(MigrationChange { description: format!("custom_fields.{key_clean} dropped") });
                        i += 1;
                        while i < lines.len() {
                            let l = lines[i];
                            let li = l.len() - l.trim_start().len();
                            if l.trim().is_empty() || li > ci || (li == ci && l.trim_start().starts_with("- ")) {
                                i += 1;
                            } else {
                                break;
                            }
                        }
                        continue;
                    }
                    if let Some(new) = decl.renamed_fields.get(key_clean).filter(|n| decl.field(n).is_some()) {
                        if !fmv.custom_fields.contains_key(new) {
                            changes.push(MigrationChange { description: format!("custom_fields.{key_clean} → {new}") });
                            out_lines.push(format!("{}{new}:{rest}", " ".repeat(indent)));
                            i += 1;
                            continue;
                        }
                    }
                }
            }
        }
        out_lines.push(line.to_string());
        i += 1;
    }
    if changes.is_empty() {
        return None;
    }
    let mut new_fm = out_lines.join("\n");
    if fm.ends_with('\n') {
        new_fm.push('\n');
    }
    Some((crate::frontmatter::splice_frontmatter(text, fm, &new_fm), changes))
}

/// `value # comment` → (`value`, ` # comment`).
fn split_comment(s: &str) -> (&str, &str) {
    match s.find(" #") {
        Some(i) => (&s[..i], &s[i..]),
        None => (s, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reg(toml: &str) -> UserTypeRegistry {
        UserTypeRegistry::from_toml_str(toml)
    }

    #[test]
    fn no_table_is_not_declared() {
        let r = reg("[ids]\nmax_digits = 4\n");
        assert!(!r.is_declared() && r.is_empty() && r.defects().is_empty());
    }

    #[test]
    fn a_full_declaration_parses() {
        let r = reg("[types.Habit]\nidPrefix = \"HAB\"\nstatuses = [\"active\", \"paused\"]\nsysml_kind = \"occurrence\"\n[types.Habit.fields.cadence]\ntype = \"enum\"\nvalues = [\"daily\", \"weekly\"]\nrequired = true\n[types.Habit.fields.target]\ntype = \"number\"\nunit = \"min\"\nrange = \"1..\"\ndefault = 10\n");
        assert!(r.defects().is_empty(), "{:?}", r.defects());
        let h = r.get("Habit").unwrap();
        assert_eq!(h.id_prefix.as_deref(), Some("HAB"));
        assert_eq!(h.sysml_kind, "occurrence");
        assert_eq!(h.fields.len(), 2);
        assert!(h.id_matches("HAB-001") && h.id_matches("HAB-RUN-0001") && !h.id_matches("HAB-1") && !h.id_matches("HABX-001"));
    }

    #[test]
    fn defects_ignore_the_declaration() {
        for t in [
            "[types.habit]\n",
            "[types.Requirement]\n",
            "[types.X]\nidPrefix = \"TC\"\n",
            "[types.X.fields.a]\ntype = \"enum\"\n",
            "[types.X.fields.a]\ntype = \"integer\"\ndefault = \"x\"\n",
            "[types.X]\ntraceLinks = [\"derivedFrom\"]\n",
            "[types.X]\nlinks = [\"nope\"]\n",
            "[types.X]\nsysmlKind = \"port\"\n",
            "[types.X.renamed]\nfields = { a = \"b\" }\n",
        ] {
            let r = reg(t);
            assert!(r.is_empty(), "{t}: {:?}", r.types());
            assert!(!r.defects().is_empty(), "{t}");
        }
    }

    #[test]
    fn units_convert_within_a_dimension() {
        let f = FieldDecl {
            name: "t".into(),
            ty: FieldType::Number,
            values: vec![],
            unit: Some("min".into()),
            range: parse_range("1..", FieldType::Number),
            pattern: None,
            list: false,
            required: false,
            default: None,
            description: None,
            expires: false,
            lead: None,
        };
        assert_eq!(number_in_unit(&f, &Y::String("30 h".into())).unwrap(), 1800.0);
        assert!(check_value(&f, &Y::String("30 kg".into()), &HashMap::new()).is_some());
        assert!(check_value(&f, &Y::Number(0.into()), &HashMap::new()).is_some());
        assert!(check_value(&f, &Y::Number(5.into()), &HashMap::new()).is_none());
    }

    #[test]
    fn an_opaque_unit_accepts_only_itself() {
        let f = FieldDecl {
            name: "p".into(),
            ty: FieldType::Number,
            values: vec![],
            unit: Some("EUR".into()),
            range: None,
            pattern: None,
            list: false,
            required: false,
            default: None,
            description: None,
            expires: false,
            lead: None,
        };
        assert!(check_value(&f, &Y::String("3200 EUR".into()), &HashMap::new()).is_none());
        assert!(check_value(&f, &Y::String("3200 USD".into()), &HashMap::new()).is_some());
    }
}

/// `blake3:<hex>` over the `[types]` and `[linkTypes]` tables of `<model_root>/.syscribe.toml`, in
/// canonical (key-sorted) form, or `None` when the model declares neither. A baseline manifest records
/// it so `baseline verify` can say the vocabulary its elements were sealed against has changed.
pub fn vocabulary_digest(model_root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(model_root.join(".syscribe.toml")).ok()?;
    let table: toml::Table = text.parse().ok()?;
    let types = table.get("types");
    let links = table.get("linkTypes");
    if types.is_none() && links.is_none() {
        return None;
    }
    let canon = |v: Option<&toml::Value>| v.map(|v| serde_json::to_string(v).unwrap_or_default()).unwrap_or_default();
    let mut h = blake3::Hasher::new();
    h.update(b"types\0");
    h.update(canon(types).as_bytes());
    h.update(b"\0linkTypes\0");
    h.update(canon(links).as_bytes());
    Some(format!("blake3:{}", h.finalize().to_hex()))
}
