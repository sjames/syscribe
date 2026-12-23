//! Type-centric help and keyword search (GH #438): `help <Type>`, `help --search <kw>`,
//! `help tasks`. Everything here is derived from data the tool already ships — the man
//! pages, the spec sections, the validation catalogue, the MCP type schema and the
//! `template` skeletons — so it cannot drift from them.

use crate::help;
use std::fmt::Write as _;

/// Commands that act on any element, whatever its type.
const UNIVERSAL: &[&str] = &["show", "list", "find", "ls", "links", "trace", "impact", "set", "move", "validate"];

/// File kinds with a `type:` that are not elements of the model: an `Overlay` (ADR-SYS-OVERLAY-001) is
/// the local half of an imported requirement or package, merged into its base at load time. They have a
/// `help <Type>` page, a template and search hits, but are never listed, referenced or created as elements.
pub const PSEUDO_TYPES: &[&str] = &["Overlay"];

/// The commands that act on an overlay, in the order the `help Overlay` page lists them.
const OVERLAY_COMMANDS: &[&str] = &["overlay", "set", "applies-when", "import-reqif", "suspect", "show", "next-id", "validate"];

/// The canonical spelling of an element-type name (or a [`PSEUDO_TYPES`] name), matched case-insensitively.
pub fn resolve_type(name: &str) -> Option<&'static str> {
    crate::mcp::known_type_names()
        .into_iter()
        .chain(PSEUDO_TYPES.iter().copied())
        .find(|t| t.eq_ignore_ascii_case(name))
}

fn mentions(text: &str, word: &str) -> bool {
    let b = text.as_bytes();
    let mut from = 0;
    while let Some(i) = text[from..].find(word) {
        let s = from + i;
        let e = s + word.len();
        let ok_before = s == 0 || !(b[s - 1].is_ascii_alphanumeric() || b[s - 1] == b'_');
        let ok_after = e >= b.len() || !(b[e].is_ascii_alphanumeric() || b[e] == b'_');
        if ok_before && ok_after {
            return true;
        }
        from = e;
    }
    false
}

/// The commands that read or mutate elements of type `ty`: the universal ones, plus every
/// command whose man page names the type. `(command, one-line summary, specific?)`.
pub fn commands_for(ty: &str) -> Vec<(&'static str, &'static str, bool)> {
    if ty == "Overlay" {
        // An overlay is written through the imported element it belongs to, so the commands that act on it
        // are named rather than found by mention.
        return OVERLAY_COMMANDS
            .iter()
            .filter_map(|c| help::entries().find(|(n, _)| n == c).map(|(n, body)| (n, help::summary(body), true)))
            .collect();
    }
    let mut out: Vec<(&'static str, &'static str, bool)> = Vec::new();
    for (name, body) in help::entries() {
        if name == "help" {
            continue;
        }
        let universal = UNIVERSAL.contains(&name);
        // The SEE ALSO block only lists neighbours; it must not make a page "about" the type.
        let text = body.split("\n## SEE ALSO").next().unwrap_or(body);
        let specific = mentions(text, ty);
        if universal || specific {
            out.push((name, help::summary(body), specific));
        }
    }
    // Specific ones first, then the universal ones, each in registry order.
    out.sort_by_key(|(_, _, specific)| !*specific);
    out
}

/// Validation-catalogue rows that name `ty`: `(code, first sentence)`.
pub fn codes_for(ty: &str) -> Vec<(String, String)> {
    let Some((_, text)) = crate::spec::SECTIONS.iter().find(|(n, _)| *n == "validation") else { return Vec::new() };
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with('|') {
            continue;
        }
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        let Some(code) = cells.first().map(|c| c.trim_matches('`')) else { continue };
        let is_code = code.len() >= 4
            && matches!(code.as_bytes()[0], b'E' | b'W' | b'I')
            && code[1..].bytes().all(|b| b.is_ascii_digit());
        // The overlay family (E570–E574, W570–W572) is one code range; not every row spells "Overlay".
        let in_family = ty == "Overlay" && code.len() == 4 && &code[1..3] == "57";
        if is_code && (in_family || mentions(line, ty)) {
            let desc = cells.last().copied().unwrap_or("");
            let first = desc.split(". ").next().unwrap_or(desc);
            out.push((code.to_string(), truncate(first, 110)));
        }
    }
    out
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>().trim_end())
    }
}

/// The `help <Type>` page.
pub fn type_page(ty: &str) -> String {
    let mut o = String::new();
    if PSEUDO_TYPES.contains(&ty) {
        let _ = writeln!(o, "# {ty} — file type (not an element)\n");
    } else {
        let _ = writeln!(o, "# {ty} — element type\n");
    }
    let _ = writeln!(o, "## FIELDS");
    let _ = writeln!(o, "Core fields (`syscribe spec fields` has the full reference):");
    for f in crate::mcp::type_field_specs(ty) {
        let name = f["name"].as_str().unwrap_or("");
        let req = if f["required"].as_bool().unwrap_or(false) { "required" } else { "optional" };
        let kind = f["type"].as_str().unwrap_or("");
        let domain = f["enum"]
            .as_array()
            .map(|a| format!(": {}", a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(" | ")))
            .unwrap_or_default();
        let _ = writeln!(o, "    {name:<16} {req:<9} {kind}{domain}");
    }
    let _ = writeln!(o);
    if let Some(t) = crate::query::template_str(ty) {
        let _ = writeln!(o, "## EXAMPLE");
        let _ = writeln!(o, "A skeleton (`syscribe template {ty}` prints it; no model needed):\n");
        for line in t.trim_end().lines() {
            let _ = writeln!(o, "    {line}");
        }
        let _ = writeln!(o);
    }
    let value_notes = value_ref_notes(ty);
    if type_notes(ty).is_some() || value_notes.is_some() {
        let _ = writeln!(o, "## NOTES");
        let notes: Vec<&str> = [type_notes(ty), value_notes].into_iter().flatten().map(str::trim_end).collect();
        let _ = writeln!(o, "{}", notes.join("\n\n"));
        let _ = writeln!(o);
    }
    let codes = codes_for(ty);
    if !codes.is_empty() {
        let _ = writeln!(o, "## VALIDATION CODES");
        let _ = writeln!(o, "Catalogue rows that name {ty} (`syscribe explain <code>` for any code):");
        for (c, d) in &codes {
            let _ = writeln!(o, "    {c:<6} {d}");
        }
        let _ = writeln!(o);
    }
    let _ = writeln!(o, "## COMMANDS");
    let cmds = commands_for(ty);
    let _ = writeln!(o, "Commands that read or change a {ty}:");
    for (name, summary, specific) in &cmds {
        let mark = if *specific { "" } else { "  (any element)" };
        let _ = writeln!(o, "    {name:<18} {summary}{mark}");
    }
    if PSEUDO_TYPES.contains(&ty) {
        let _ = writeln!(o, "    {:<18} every overlay with its state (it is not an element: `list` does not show it)", "overlay list");
    } else {
        let _ = writeln!(o, "    {:<18} list only {ty} elements", format!("list {ty}"));
    }
    let _ = writeln!(o, "    {:<18} print the skeleton above", format!("template {ty}"));
    let _ = writeln!(o, "    {:<18} findings for one element's file", "validate --file");
    let _ = writeln!(o, "\nDetails: `syscribe help <command>`.");
    o
}

/// Type-specific notes that no field schema conveys: body conventions and how to cite parts
/// of an element (GH #453).
fn type_notes(ty: &str) -> Option<&'static str> {
    match ty {
        "Requirement" => Some(
            "Item anchors: each top-level numbered item of the body is citable. Write `{#slug}` after the\n\
             number to anchor it (`1. {#grant-keys} **Server keys.** ...`; slug `[a-z][a-z0-9-]*`); show\n\
             and export-html hide the token. Cite an item from any element body as `REQ-X#grant-keys`\n\
             (preferred), `REQ-X#5` or `REQ-X item 5` (by position — shifts when an item is inserted).\n\
             validate: W092 dangling item reference or duplicate/malformed anchor. Resolve with\n\
             `check-ref REQ-X#grant-keys`; list citers with `refs REQ-X#grant-keys`; `impact REQ-X#grant-keys`;\n\
             baseline one item with `suspect accept <src> REQ-X#grant-keys` (anchors only).\n\n\
             Amendments: once approved (or implemented/verified), record each change to the text in\n\
             `amendments:` instead of editing silently — `syscribe set REQ-X amendment.add\n\
             kind=clarification|scope-change reason=\"…\" [ref=PI-X#Q1|RR-id|<commit>] --by <you>` (date = today).\n\
             E330 malformed entry or unresolved ref; W325 a scope-change without an owner reference\n\
             (answered question, ReviewRecord, or a person's commit); W324 (opt-in, [traceability]\n\
             require_amendments = true) the normative content changed since approval with no amendment\n\
             dated on or after the change. An amendment alone never makes links suspect.\n\n\
             Requirement lint: `req-lint` checks the obligation sentences for vague terms (W110), escape\n\
             clauses (W111), placeholders (W112), `must`/`should` (W113), a bound with no unit (W115) and, opt-in,\n\
             two `shall` in a sentence (W114) and undefined acronyms (W116). A word defined as a `Term` is not\n\
             vague there (`help Term`, `glossary candidates`). `earsPattern: event` declares the EARS class every\n\
             obligation sentence must have (W118; E132 malformed). Waive a judged finding with `set REQ-X\n\
             lintWaiver.add code=W110 match=<word> reason=\"…\" --by <you>`. validate raises them only with\n\
             [reqLint] validate = true, past draft.",
        ),
        "Term" => Some(
            "A Term is one word or phrase of the project glossary (ADR-SYS-REQLINT-001): its definition is the\n\
             body. Requirements reference it by its plain words, no markup: wherever its name, a synonym or its\n\
             acronym appears (case-insensitive, whole words, a trailing s/es accepted) the requirement lint does\n\
             not report it as vague (W110), an escape clause (W111), a bound without a unit (W115) or an undefined\n\
             acronym (W116). A word under `avoid:` is W117, naming this term. A deprecated term still quietens;\n\
             with `replacedBy:` its use is W117 naming the successor. Terms are model-wide, plus the Terms of\n\
             [repos] peers mounted with repoImports:. Write many at once on a `type: Glossary` sheet. E130\n\
             malformed (no name, empty definition, bad synonyms/avoid/acronym/status/replacedBy); E131 a word\n\
             defined twice. `glossary list|show|uses|candidates` reads them.",
        ),
        "Configuration" => Some(
            "Effective selection (spec §9.8, ADR-SYS-CFGVAL-002): name only the product's choices in `features:`.\n\
             Every command reads the selection closed under the feature tree: an unnamed parent of a selected\n\
             feature is selected (`implied`), an unnamed `mandatory: true` member takes its parent's state and a\n\
             mandatory top-level feature is selected (`mandatory`); an explicit true/false is never changed, and\n\
             a redundant entry is silent. E216 only for a mandatory feature set to false; E244 a selected feature\n\
             whose parent is set to false. `show <CONF>` marks implied entries, `matrix --features` shows them as\n\
             (✓), `configure <CONF>` reports validity as validate reads it (`--open`: every unnamed feature open).\n\
             A feature has no default (`defaultValue:` is W047): use `mandatory: true`, an entry per\n\
             Configuration, or a shared `derivedFrom:` base.\n\
             Configuration inheritance (spec §9.8, ADR-SYS-CFGVAL-003): `derivedFrom:` one approved base inherits\n\
             its features: and parameterBindings: (own entries win; implied entries are re-derived, not\n\
             inherited; an inherited binding of a feature the effective selection deselects is dropped). A\n\
             staged chain is specialization: a staged ancestor's decision is closed for every descendant (E754).\n\
             Otherwise a child may override, i.e. give a key a different value than the nearest ancestor that\n\
             names it: list the key in `overrides:` (not inherited), else W234 (gate with --deny W234); W235 a\n\
             stale entry, E245 a malformed one. Restating a value is silent. `show`/`configure --json` mark an\n\
             override with the ancestor and the value it replaced (source kind `override`).\n\
             Levels of variability (ADR-SYS-HPLE-002): one Configuration selects the features of every level of\n\
             its catalogue. To consolidate another product line, name its Configuration in `subConfigurations:`;\n\
             an upper feature's requires:/excludes: may name a lower-tier FeatureDef and is judged against the\n\
             consolidated selections (E219/E220). `featureModel:` stays required (E201) and names the catalogue\n\
             root; it does not scope validity. `satisfies:` on a Configuration is retired (W047).",
        ),
        "FeatureDef" => Some(
            "Every variability link points from the user to the used (ADR-SYS-HPLE-002): an upper feature names\n\
             the lower feature it needs with `requires:`/`excludes:` (or a `crossTreeConstraints:` entry), and a\n\
             driving parameter names the parameters that take its value with `drives: [<FeatureDef>.<param>]`.\n\
             The driven parameter takes the driver's value after its own binding and fixed `value:`, before its\n\
             `default:`; its `range:` narrows it (E202, feature-check) and E229 checks the windows. E256 a\n\
             malformed or unresolved entry (drives: stays in one model; a lower tier's parameter is bound with\n\
             parameterBindings:), E257 two drivers, a fixed/derived/self-driven parameter or a cycle. The\n\
             upward `bindTo:` on the driven parameter still works and is W256, naming the drives: to write.\n\
             A requires:/excludes: may name a FeatureDef of a lower tier consolidated through\n\
             subConfigurations: (peer qname, FEAT- id or mount path), unless its package's `exports:` leaves\n\
             it out (E524). `contributesTo:` is retired (W047).\n\
             Lifecycle (ADR-SYS-FEATLIFE-001): `status: proposed | active | deprecated | retired` (absent =\n\
             active, another value E007; a featureTree: entry takes it too; never inherited by children) and,\n\
             on a deprecated or retired feature, `replacedBy:` naming its successor (E258 otherwise or when it\n\
             names no feature, itself or a retired one). A review/approved/released Configuration selecting a\n\
             deprecated feature is W236 (naming the replacement), an approved/released one selecting a proposed\n\
             feature W237, any non-retired one selecting a retired feature E246. Every analysis deselects a\n\
             retired feature; what that makes dead is W241. Withdraw a feature in two steps: deprecate with\n\
             `set FEAT-X status=deprecated` and `set FEAT-X replacedBy.add FEAT-Y`, migrate the products,\n\
             then retire it.",
        ),
        "Glossary" => Some(
            "A Glossary sheet carries many Terms in one file: a flat `terms:` list of `{name, definition, id?,\n\
             synonyms?, acronym?, avoid?, status?, replacedBy?}` entries, exploded by the walker into ordinary Term\n\
             elements (qualified name `<sheet>::<id>`), exactly as a FeatureModel's featureTree: is. An omitted\n\
             id is derived from the name: words uppercased, non-[A-Z0-9] dropped, a one-letter word joined to the\n\
             next, each segment cut to 12 characters, joined with `-`, prefixed `TERM-` (\"normal band\" ->\n\
             TERM-NORMAL-BAND); an explicit `id:` wins. Per-file Terms and sheets mix. E130 an entry with no\n\
             name; E131 an entry whose id another element has; W048 `terms:` on another type.",
        ),
        "ADR" => Some(
            "Amendments: an accepted decision is amended, never silently edited. When implementation shows\n\
             it must change, edit the text and record why in `amendments:` — `syscribe set ADR-X amendment.add\n\
             kind=clarification|scope-change reason=\"…\" [ref=PI-X#Q1|RR-id|<commit>] --by <you>` fills\n\
             `date` (today) and `by`. `kind: clarification` keeps the meaning; `kind: scope-change` changes it\n\
             and needs `ref:` to the owner's decision — an answered question, a ReviewRecord, or a commit a\n\
             person made (else W325). E330: malformed entry or a ref that resolves to nothing. W324 (opt-in,\n\
             [traceability] require_amendments = true): the body or normative fields changed since the commit\n\
             that set `accepted`, with no amendment dated on or after the change. show and export-html print\n\
             the history; to replace a decision instead, write a new ADR with `supersedes:`.",
        ),
        "Overlay" => Some(
            "An overlay is the local half of an imported requirement or package (ADR-SYS-OVERLAY-001;\n\
             `syscribe spec import`). A package whose `_index.md` declares `importedFrom: <label>` holds\n\
             read-only base files written by an importer (`import-reqif`, or any tool following the importer\n\
             contract). At load time each `type: Overlay` file is merged into the base its `overlays:` names\n\
             (exactly: a requirement's stable id, a package's qualified name), so the rest of the model sees one\n\
             ordinary Requirement or Package. It is not an element: no qualified name, never listed or referenced.\n\n\
             Source-owned (base file only): `type`, `id`, `name`, `extRef`, the body, `sourceStatus` (the source\n\
             tool's status, never read by a rule) and `origin: {document, importedAt}` (informational); on a\n\
             package also `importedFrom`. Local (overlay only): everything else — `status` (draft when no overlay\n\
             sets it), `reqClass`, `reqDomain`, `appliesWhen`, `derivedFrom`, `breakdownAdr`, `refines`, `links`,\n\
             tags, safety fields, custom fields, `traceBaselines`, `amendments`. Overlays only add fields; the\n\
             overlay body is local notes, shown after the source text and searched by `find`.\n\n\
             `baseHash: blake3:<hex>` is written by Syscribe (never by hand) when the overlay is created and by\n\
             `overlay accept`; it covers the base's type, id, name, extRef and body. When the base changes after\n\
             it — a re-import or a hand edit — the overlay is stale (W570): re-review the local fields, then run\n\
             `syscribe overlay accept <id>`. Default location `Overlays/<package path>/<id>.md` (`[overlays] dir`\n\
             in `.syscribe.toml`); anywhere outside the imported subtree works, since it is found by `overlays:`.\n\n\
             Never edit a file under an `importedFrom:` package: `set`, `applies-when`, `suspect accept`, `bind`,\n\
             `amendment.add` and the MCP/web writes write the overlay (creating it with baseHash); a base file is\n\
             refused to every writer except the importer, and `set` of a source-owned field says to change it in\n\
             the source and re-import. Codes: E570 no/dangling target, E571 target is not an imported\n\
             Requirement/Package, E572 a source-owned field in the overlay, E573 two overlays of one target, E574\n\
             a local field in a base file, W570 stale overlay, W571 overlay inside the imported subtree, W572\n\
             malformed `importedFrom:`/`origin:`.",
        ),
        "Package" => Some(
            "Imported packages: `importedFrom: <label>` on a package `_index.md` (free text naming the source —\n\
             `reqif`, `dng`, `polarion`; provenance only) makes every element file of the subtree a read-only base\n\
             file written by an importer. Base files hold only `type`, `id`, `name`, `extRef`, the body and the\n\
             optional `sourceStatus`/`origin:`; local fields go in an overlay (`syscribe help Overlay`). An empty\n\
             or non-string label is W572 and the subtree is not imported; a local field in a base file is E574.\n\
             `import-reqif --into <pkg>` sets it when it creates the package; `import-reqif --adopt <pkg>` converts\n\
             an earlier import.",
        ),
        "PartDef" | "Part" | "ItemDef" | "Item" | "PortDef" | "Port" | "ActionDef" | "Action" | "AttributeDef" => Some(
            "features: entries (`syscribe spec fields`, \"Writing a features: entry\"): `type:` is the usage kind\n\
             (Part, Port, Attribute, …; default Attribute) and `typedBy:` the type — `type: ISQ::MassValue` is W066.\n\
             A valued entry with no type is typed by its value (Real with a unit, else Integer/Real/Boolean);\n\
             `show` marks it (inferred). An entry named like an inherited feature redefines it and inherits its\n\
             type — in a specialization write just `{name: capacity, value: 100, unit: Ah}`; `redefines:` only\n\
             when the name changes. A conflicting restated type is W069. A unit near miss (`kgg`) is W057;\n\
             declare project units under `[units]` in .syscribe.toml. An unknown entry key is W047.\n\
             A value is checked against the feature's effective type — its own `typedBy:`, else the type of the\n\
             feature it redefines or subsets (GH #599): E682 outside the type's range/pattern (or a `range:`/\n\
             `pattern:` on the entry itself, which narrows it; E683 if it widens), E684 not a literal of its\n\
             enumeration, E685 a reference (`isReference: true` or a PartDef/ItemDef/… type) that names no\n\
             element — a qualified name or id, optionally `.feature` — W684 one of the wrong type (also for\n\
             `subsets:`), E686 more values than the multiplicity (default 1). A list is checked member by member.\n\
             A value bound to a feature parameter (`value: \"{{Features::F.p}}\"`) is checked at the value it\n\
             takes in each stored Configuration; the E682/E684 names the Configurations (GH #625).\n\
             Variations: `isVariation: true` on an element or an entry (its nested entries are the variants); a\n\
             usage it owns that is not `isVariant: true`, or a variation def specialising one, is E687; a\n\
             redefinition choosing none of the variants (`value:`, `typedBy:` a variant's type, `subsets:`) is E688.\n\
             `metadata:` on an entry is checked like an element's (E317/W045). `isComplete: true` on a usage (or a\n\
             package `_index.md`, or an owning usage) is opt-in: W685 lists each inherited mandatory attribute given\n\
             no value, each mandatory reference with too few targets (`value:`/`references:`) and each mandatory\n\
             part/item/port with too few usages. A child usage counts for feature F only with `subsets: [F]`,\n\
             `redefines: F` or the name F, adding its lower bound (its own `multiplicity:`, else F's); one with only\n\
             a type counts for nothing. W686 (complete or not): the usages for F add up to more than F's upper\n\
             bound — give each `multiplicity: \"1\"` or remove one; `--deny W686` gates it.",
        ),
        "PlanningItem" => Some(
            "Questions are citable from any element body as `PI-X#Q3`. validate: W092 the question does not\n\
             exist; W093 an element past draft cites a question that is still open; W094 an answered question\n\
             is cited with \"to confirm\"-style wording ([references] open_markers). `check-ref PI-X#Q3` prints\n\
             its status and answer; `refs PI-X#Q3` lists who cites it.\n\
             \n\
             Priority (GH #622): optional `priority: urgent | high | medium | low` (absent = medium; another\n\
             value is E729 — `normal` means medium). `next` offers the most pressing item first, by the\n\
             effective priority: the highest own priority of the item and of every open item waiting on it\n\
             (blockedBy:, a composite on its open steps, an item blocked by an unmet ADR on the item that\n\
             achieves: it). Computed, never written; `set PI-X priority=high`, `list PlanningItem --priority\n\
             high`, and `steps`/`show`/`context` show what raised it.\n\
             \n\
             Acceptance criteria (GH #624): optional `acceptance: [{id: A1, text}]` states what the item must\n\
             deliver (a deliverable of the work; a product obligation belongs in a Requirement). An evidence\n\
             entry names the criteria it proves with `criterion: A1` (or a list). A criterion is met by a\n\
             resolving, unwaived entry naming it (a `ref:` to a PlanningItem once that item is done) or by a\n\
             waived one (shown as waived). E734 malformed, E735 duplicate id, E736 a criterion: naming none of\n\
             the item's, E737 a done item (leaf or composite) with an unmet criterion, W335 the field on another\n\
             type, I914 (--hints) a prose acceptance section or task list with no field. `set PI-X\n\
             acceptance.add text=…`, `set PI-X evidence.add ref=… criterion=A1` (an existing entry gains the\n\
             criterion); `done` checks them, `check-ref PI-X#A1` prints the state, `show`/`context`/`steps`/`list\n\
             --json` display them. Under [agents] an agent may add a criterion but not remove or reword one.\n\
             \n\
             Recurrence (GH #638): `recurs: P1M` (or `weekly`, `every 6 weeks`, `{every: P1M, on: \"01\", grace:\n\
             P7D, lead: P3D}`) makes a chore that falls due again. Each occurrence is logged in `completions:\n\
             [{date, outcome: done|skipped|failed, by, evidence, note}]` with `set PI-X completion.add` (E781\n\
             malformed); never set a recurring item done for an occurrence — `status: done` ends the recurrence.\n\
             `due` lists the next due date; `next` offers a recurring item only when it is due, soon or overdue\n\
             (overdue first within a priority); `validate --as-of D` raises W780 overdue, I780 due.",
        ),
        "TestCase" => Some(
            "Recurrence (GH #638): `recurs: {every: P1Y, grace: P1M}` makes a periodic proof test: it falls due\n\
             a period after its latest pass (the result's finishedAt, else startedAt, else the ingest date; with\n\
             runsOn: the oldest per-rig pass). A later failure shows it `failing`. `syscribe due --type TestCase`\n\
             lists them; `validate --as-of D` raises W780 overdue or never run, I780 due soon.",
        ),
        "ReviewRecord" => Some(
            "Recurrence (GH #638): `recurs: P1Y` on the first ReviewRecord of a periodic review; each later\n\
             occurrence is its own ReviewRecord with `repeats: <first RR>` (E782 when it does not resolve to a\n\
             ReviewRecord with recurs:). The done date is the latest reviewDate of a closed record of the chain;\n\
             `syscribe due` lists the next one.",
        ),
        _ => None,
    }
}

/// Value references (GH #452): how a body states a design value without copying it — on the
/// types whose bodies commonly state values, and on the types that hold them.
fn value_ref_notes(ty: &str) -> Option<&'static str> {
    match ty {
        "Requirement" | "TestCase" | "PlanningItem" | "ADR" => Some(
            "Value references: state a design value as `{{Elem.attr}}` instead of copying the number —\n\
             `Elem` is a stable id, qualified name or unique basic name, `attr` an attribute of it (a `features:` entry with a\n\
             value, an Attribute child, a tagged value `Stereotype.key`, or a budget field such as `ram`;\n\
             dotted for nested features). It resolves in the body and in ```gherkin scenarios, not in other\n\
             code; show and export-html render the value with its unit (`47244 B`). Executable scenario steps\n\
             and state-machine guards, timers and effects read it too: `after: \"{{Grid.clearingMs}}\"` with\n\
             `unit: ms` is a 0.6 s timer (write no unit after the reference). validate: E331 an\n\
             unresolvable reference (lists the attributes); W096 a literal equal to a previous value of an\n\
             attribute of a linked element (a stale copy, from git history); W095 (opt-in, [references]\n\
             copied_values = true) a literal equal to its current value. `refs Elem.attr` lists the uses,\n\
             literal copies and stale copies. `knockout Elem.attr` changes the value in memory and grades it by\n\
             what notices (killed, loose, exported, mentioned-only, unnoticed); W333 (opt-in, [references]\n\
             knockout = true) flags a cited value nothing checks.\n\n\
             Feature parameters in steps: in a TestCase with a `subject:`, a placeholder `{{Features::F.p}}`\n\
             in a step line or an Examples row takes the product's value under --config, as in the machine and\n\
             with its unit rule (as written: `When {{Features::Mppt::GlobalScan.scanPeriodS}} s elapses`, or\n\
             `|unit`); titles keep it. Without --config the step errors quoting it; validate checks it at the\n\
             default (W248 when there is none). A step that reads the same parameter as the machine changes\n\
             with it and cannot catch a wrong value: keep an independent expected value (GH #609).\n\n\
             Link provenance: `linkProvenance: {REQ-X-001: {method: agent, by: agent-7, date: 2026-01-31}}`\n\
             records how a `verifies:` link was asserted; `link-review list` shows the links no person has\n\
             reviewed. Under [traceability] require_reviewed_links = true those give no coverage credit.",
        ),
        "PartDef" | "Part" | "AttributeDef" | "Attribute" | "InterfaceDef" | "ItemDef" | "PortDef" => Some(
            "Value references: an attribute with a single value — a `features:` entry's `value:` (else\n\
             `default:`) and `unit:`, an Attribute child's `value:`, a tagged value, or a budget field\n\
             (`ram`, `flash`, `period`, `wcet`, …) — is cited from any body as `{{Elem.attr}}` (dotted for\n\
             nested features, `{{Elem.Stereotype.key}}` for a tagged value) and rendered with its unit by\n\
             show and export-html, and read by state-machine guards, timers and effects and by executable\n\
             scenario steps. `refs Elem.attr` lists every use, literal copy and stale copy.\n\n\
             Link provenance: `linkProvenance: {REQ-X-001: {method: agent, by: agent-7, date: 2026-01-31}}`\n\
             records how a `satisfies:` (or other) link was asserted; `link-review list` shows the links\n\
             no person has reviewed. E332 malformed, W330 no such link.",
        ),
        "StateDef" | "State" => Some(
            "Value references: a guard, `after:` timer, `when:` condition, assignment, effect or initial value\n\
             may read a design value as `{{Elem.attr}}` (an attribute of another element, see `help refs`).\n\
             It is replaced by the current value before the machine is lowered — under\n\
             --config the projected value — so running the scenarios checks it and `knockout` can kill it. A\n\
             number with a known `unit:` enters as a quantity: `after: \"{{Grid.clearingMs}}\"` with `unit: ms`\n\
             is a 0.6 s timer; write no unit after the reference. E331: a reference that does not resolve (the\n\
             machine does not run). A feature parameter stays a placeholder (`{{Features::F.p}}`, --config),\n\
             in the machine and in the scenario steps that read it alike (GH #609).",
        ),
        _ => None,
    }
}

/// The `help tasks` page: intents mapped to commands.
pub const TASKS: &str = include_str!("../../../prompts/help/tasks.md");

/// The `help tasks` lines for the declared project element types of the model given with -m
/// (ADR-SYS-USERTYPE-001); empty without any.
pub fn user_type_tasks(reg: &syscribe_model::user_types::UserTypeRegistry) -> String {
    if reg.is_empty() {
        return String::new();
    }
    let mut o = String::from("
## Project element types (declared in .syscribe.toml)

");
    for t in reg.types() {
        let _ = writeln!(o, "author a {n}:  syscribe -m <root> template {n}{id}", n = t.name, id = t.id_prefix.as_ref().map(|p| format!("   (id: syscribe -m <root> next-id {p}-<AREA>)")).unwrap_or_default());
        let _ = writeln!(o, "list {n}s:     syscribe -m <root> list {n} [--where custom.<field>…]", n = t.name);
    }
    let _ = writeln!(o, "describe one: syscribe -m <root> help <Type>;  all of them: syscribe -m <root> types");
    let _ = writeln!(o, "set a field:  syscribe -m <root> set <element> custom.<field>=<value>   (checked against the declaration)");
    let _ = writeln!(o, "after a rename in [types]: syscribe -m <root> types migrate [--dry-run]");
    o
}

/// One search result.
pub struct Hit {
    pub kind: &'static str,
    pub name: String,
    pub line: String,
    pub score: u32,
}

/// Ranked matches of `keyword` over command names, synopses, page text, element-type
/// names and spec sections. Case-insensitive; every word of a multi-word keyword must occur.
pub fn search(keyword: &str) -> Vec<Hit> {
    let words: Vec<String> = keyword.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let all = |s: &str| {
        let l = s.to_lowercase();
        words.iter().all(|w| l.contains(w))
    };
    let mut hits: Vec<Hit> = Vec::new();
    for (name, body) in help::entries() {
        let mut score = 0;
        if name.eq_ignore_ascii_case(keyword) {
            score += 100;
        } else if all(name) {
            score += 60;
        }
        let summary = help::summary(body);
        if all(summary) {
            score += 40;
        }
        // The best line: a synopsis/option line beats prose; take the first match of the best kind.
        let mut best: Option<(u32, &str)> = None;
        let mut section = "";
        for line in body.lines() {
            if let Some(h) = line.strip_prefix("## ") {
                section = h.trim();
                continue;
            }
            if line.trim().is_empty() || !all(line) {
                continue;
            }
            let w = match section {
                "SYNOPSIS" => 30,
                "OPTIONS" => 25,
                "SEE ALSO" => 2,
                _ => 10,
            };
            if best.is_none_or(|(b, _)| w > b) {
                best = Some((w, line.trim()));
            }
        }
        if let Some((w, _)) = best {
            score += w;
        }
        if score > 0 {
            let line = best.map(|(_, l)| l.to_string()).unwrap_or_else(|| summary.to_string());
            hits.push(Hit { kind: "command", name: name.to_string(), line, score });
        }
    }
    for t in crate::mcp::known_type_names().into_iter().chain(PSEUDO_TYPES.iter().copied()) {
        if all(t) {
            let score = if t.eq_ignore_ascii_case(keyword) { 90 } else { 50 };
            hits.push(Hit { kind: "type", name: t.to_string(), line: format!("element type — `syscribe help {t}`"), score });
        }
    }
    // Declared project element types of the model given with -m (ADR-SYS-USERTYPE-001).
    for t in crate::help::user_types().types() {
        let text = format!("{} {}", t.name, t.description.as_deref().unwrap_or(""));
        if all(&text) || t.fields.iter().any(|f| all(&f.name)) {
            let score = if t.name.eq_ignore_ascii_case(keyword) { 90 } else { 50 };
            hits.push(Hit {
                kind: "type",
                name: t.name.clone(),
                line: format!("project element type — {} `syscribe help {}`", t.description.as_deref().unwrap_or(""), t.name),
                score,
            });
        }
    }
    // The task rows of `help tasks`: a job phrased the way a user asks for it. Ranked below a command
    // page whose text matches, above spec sections; at most five, the rows whose title matches first.
    let mut tasks: Vec<Hit> = TASKS
        .lines()
        .filter(|l| l.starts_with("    ") && all(l))
        .map(|l| {
            let title = l.trim().split("  ").next().unwrap_or("");
            Hit { kind: "task", name: "tasks".to_string(), line: l.trim().to_string(), score: if all(title) { 9 } else { 6 } }
        })
        .collect();
    tasks.sort_by(|a, b| b.score.cmp(&a.score));
    hits.extend(tasks.into_iter().take(5));
    for (sec, text) in crate::spec::SECTIONS {
        if let Some(line) = text.lines().find(|l| !l.trim().is_empty() && all(l)) {
            hits.push(Hit { kind: "spec", name: format!("spec {sec}"), line: truncate(line.trim(), 110), score: 5 });
        }
    }
    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
    hits
}

/// Render [`search`] results.
pub fn search_page(keyword: &str) -> String {
    let hits = search(keyword);
    let mut o = String::new();
    if hits.is_empty() {
        let _ = writeln!(o, "No help matches '{keyword}'. Try `syscribe help` for the command index or `syscribe help tasks`.");
        return o;
    }
    let _ = writeln!(o, "Matches for '{keyword}' ({}):\n", hits.len());
    for h in hits.iter().take(25) {
        let _ = writeln!(o, "  {:<22} [{}]", h.name, h.kind);
        let _ = writeln!(o, "      {}", truncate(&h.line, 100));
    }
    if hits.len() > 25 {
        let _ = writeln!(o, "\n  … {} more; narrow the keyword.", hits.len() - 25);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_reaches_the_task_rows() {
        // `help --search` indexes `help tasks`: a job phrased only there is found.
        for kw in ["one-sided", "open end", "Publish a lower-tier"] {
            let hits = search(kw);
            assert!(hits.iter().any(|h| h.kind == "task" && h.name == "tasks"), "{kw}: no task hit");
        }
        assert!(search_page("one-sided").contains("range:"), "{}", search_page("one-sided"));
    }

    #[test]
    fn type_names_resolve_case_insensitively() {
        assert_eq!(resolve_type("planningitem"), Some("PlanningItem"));
        assert_eq!(resolve_type("nope"), None);
    }

    #[test]
    fn a_planning_item_page_lists_claim_and_release() {
        let p = type_page("PlanningItem");
        assert!(p.contains("    claim "), "{p}");
        assert!(p.contains("    release "), "{p}");
        assert!(p.contains("todo | in_progress | blocked | done"), "{p}");
        assert!(p.contains("## EXAMPLE") && p.contains("## VALIDATION CODES"), "{p}");
        assert!(p.contains("E708"), "{p}");
    }

    #[test]
    fn searching_evidence_finds_set_ingest_results_and_results() {
        let names: Vec<String> = search("evidence").into_iter().map(|h| h.name).collect();
        for want in ["set", "ingest-results", "results"] {
            assert!(names.iter().any(|n| n == want), "{want} missing from {names:?}");
        }
    }

    #[test]
    fn questions_reserved_to_a_person_are_discoverable() {
        // GH #457: `answerBy`, `human_only_answers` and W323 reach the type page, the template and search.
        let p = type_page("PlanningItem");
        assert!(p.contains("answerBy: human") && p.contains("W323"), "{p}");
        for kw in ["answerBy", "human_only_answers", "owner", "answer human"] {
            let names: Vec<String> = search(kw).into_iter().map(|h| h.name).collect();
            assert!(names.iter().any(|n| n == "questions" || n == "policy"), "{kw}: {names:?}");
        }
    }

    #[test]
    fn harness_config_backstop_and_brief_are_discoverable() {
        // GH #485 step 2: harness configuration, the commit-msg backstop and the PlanningItem brief.
        let first = |kw: &str| search(kw).into_iter().take(3).map(|h| h.name).collect::<Vec<String>>();
        for kw in ["harness", "settings.json", "cursor", "SessionStart", "alwaysApply"] {
            assert!(first(kw).iter().any(|n| n == "agent-guide"), "{kw}: {:?}", first(kw));
        }
        for kw in ["commit-msg", "backstop"] {
            assert!(first(kw).iter().any(|n| n == "check-staged"), "{kw}: {:?}", first(kw));
        }
        for kw in ["hazards", "ancestors", "briefing"] {
            assert!(first(kw).iter().any(|n| n == "context"), "{kw}: {:?}", first(kw));
        }
        for cmd in ["--harness claude-code --write", "--harness cursor", "check-staged --install-hook", "context <PI-id>"] {
            assert!(TASKS.contains(cmd), "{cmd}");
        }
    }

    #[test]
    fn harness_guard_lease_and_owners_are_discoverable() {
        // GH #485: `guard`, the claim lease and `owners` reach search, the tasks page and the type page.
        let first = |kw: &str| search(kw).into_iter().take(3).map(|h| h.name).collect::<Vec<String>>();
        for kw in ["guard", "hook", "protected_paths", "PreToolUse"] {
            assert!(first(kw).iter().any(|n| n == "guard"), "{kw}: {:?}", first(kw));
        }
        for kw in ["claim_ttl", "expired claim", "claim expires", "leases"] {
            assert!(first(kw).iter().any(|n| n == "claim" || n == "policy"), "{kw}: {:?}", first(kw));
        }
        for kw in ["owners", "which requirements", "tests to run"] {
            assert!(first(kw).iter().any(|n| n == "owners"), "{kw}: {:?}", first(kw));
        }
        for cmd in ["guard --hook claude-code", "owners ", "claim_ttl"] {
            assert!(TASKS.contains(cmd), "{cmd}");
        }
        let p = type_page("PlanningItem");
        assert!(p.contains("claim"), "{p}");
    }

    #[test]
    fn model_format_capabilities_are_discoverable() {
        // GH #629: `capabilities` (modelFormat), `[syscribe] requires` and the build reach search and the tasks page.
        let first = |kw: &str| search(kw).into_iter().take(3).map(|h| h.name).collect::<Vec<String>>();
        for kw in ["capability", "modelFormat", "requires", "build commit"] {
            assert!(first(kw).iter().any(|n| n == "capabilities"), "{kw}: {:?}", first(kw));
        }
        for t in ["Require a newer Syscribe", "requires = [\"planningPriority\"]", "syscribe --version"] {
            assert!(TASKS.contains(t), "{t}");
        }
    }

    #[test]
    fn value_references_are_discoverable() {
        // GH #452: `{{Elem.attr}}`, `refs Elem.attr`, W095/W096 reach search and the type pages.
        for kw in ["value reference", "attribute", "copied value", "stale"] {
            let names: Vec<String> = search(kw).into_iter().map(|h| h.name).collect();
            assert!(names.iter().any(|n| n == "refs"), "{kw}: {names:?}");
        }
        for t in ["TestCase", "Requirement", "PartDef"] {
            let p = type_page(t);
            assert!(p.contains("{{Elem.attr}}") && p.contains("refs Elem.attr"), "{t}: {p}");
        }
    }

    #[test]
    fn lsp_field_completion_is_discoverable() {
        // GH #381: field-name completion, skeletons, field hover and value hints reach search.
        for kw in ["skeleton", "field completion", "field hover", "value hints", "completion"] {
            let names: Vec<String> = search(kw).into_iter().map(|h| h.name).collect();
            assert!(names.iter().any(|n| n == "lsp"), "{kw}: {names:?}");
        }
    }

    #[test]
    fn lsp_validate_on_type_is_discoverable() {
        // GH #382: validating unsaved buffers reaches search.
        for kw in ["validate on type", "validateOnType", "unsaved", "debounce", "validateDebounceMs"] {
            let names: Vec<String> = search(kw).into_iter().map(|h| h.name).collect();
            assert!(names.iter().any(|n| n == "lsp"), "{kw}: {names:?}");
        }
    }

    #[test]
    fn lsp_incremental_revalidation_is_discoverable() {
        // GH #429: the incremental whole-model pass reaches search.
        for kw in ["incremental revalidation", "incremental"] {
            let names: Vec<String> = search(kw).into_iter().map(|h| h.name).collect();
            assert!(names.iter().any(|n| n == "lsp"), "{kw}: {names:?}");
        }
    }

    #[test]
    fn lsp_configuration_awareness_is_discoverable() {
        // GH #383: selecting a configuration in the language server reaches search.
        for kw in ["syscribe.configuration", "configuration awareness", "didChangeConfiguration", "validateAllConfigurations", "inactive elements", "projected diagnostics"] {
            let names: Vec<String> = search(kw).into_iter().map(|h| h.name).collect();
            assert!(names.iter().any(|n| n == "lsp"), "{kw}: {names:?}");
        }
    }

    #[test]
    fn lsp_quick_fixes_are_discoverable() {
        // GH #384 and the GH #383 follow-ups reach search.
        for kw in ["quick fix", "Create draft TestCase", "codeAction/resolve", "did you mean", "Create child requirement", "Rephrase with", "resourceOperations", "workDoneProgress", "status-bar", "Select configuration"] {
            let names: Vec<String> = search(kw).into_iter().map(|h| h.name).collect();
            assert!(names.iter().any(|n| n == "lsp"), "{kw}: {names:?}");
        }
    }

    #[test]
    fn lsp_self_explaining_diagnostics_are_discoverable() {
        // GH #386: rule links, related information, the explanation on hover and the requirement hover reach search.
        for kw in ["codeDescription", "relatedInformation", "docsBaseUrl", "rule reference", "Deprecated", "requirement hover", "self-explaining"] {
            let names: Vec<String> = search(kw).into_iter().map(|h| h.name).collect();
            assert!(names.iter().any(|n| n == "lsp"), "{kw}: {names:?}");
        }
    }

    #[test]
    fn lsp_trace_navigation_is_discoverable() {
        // GH #385: the hierarchy views, document links, outline and folding reach search.
        for kw in ["type hierarchy", "call hierarchy", "prepareTypeHierarchy", "incomingCalls", "documentLink", "document links", "outline", "documentSymbol", "folding", "containerName"] {
            let names: Vec<String> = search(kw).into_iter().map(|h| h.name).collect();
            assert!(names.iter().any(|n| n == "lsp"), "{kw}: {names:?}");
        }
    }

    #[test]
    fn an_exact_command_name_ranks_first() {
        assert_eq!(search("claim")[0].name, "claim");
    }

    #[test]
    fn every_type_page_renders() {
        for t in crate::mcp::known_type_names() {
            assert!(type_page(t).contains("## COMMANDS"), "{t}");
        }
    }
}
