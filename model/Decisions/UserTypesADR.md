---
type: ADR
id: ADR-SYS-USERTYPE-001
name: "User-defined element types: declared in .syscribe.toml as [types.<Name>], standalone (no inherited built-in rules), fields typed under custom_fields:, relationships through [linkTypes], exported to SysML v2 as semantic-metadata keywords"
status: proposed
tags:
  - user-types
  - config
  - extensibility
---

## Context

Every element type Syscribe knows is hard-coded: a variant of `ElementType`, a schema in
`RawFrontmatter`, a handler with its own rules, a template, a help page. A `type:` value outside
that inventory is `E005` and the element is otherwise inert. GH #637 asks for types the format
does not name, declared by the project, in two settings:

1. **Life in general.** The owner wants to keep a personal or household model in Syscribe —
   `Habit`, `Asset`, `Document`, `Person`, `JournalEntry` — with the same validation, `next-id`,
   `list`/`show`/`find` and agent discovery a `Requirement` gets. Here there is nothing SysML-ish
   to inherit; the value is a typed, checked, queryable, linkable note.
2. **Engineering.** Users want `ChangeRequest`, `Supplier`, `Risk`, `Control`, `Inspection` and
   similar kinds the format does not name. Today they bend a built-in type (inheriting rules
   that do not fit) or put the data in `custom_fields:` on a `Package`, where nothing is typed.

What already exists, and what each gives:

| Mechanism | What it is | What it lacks for this need |
|---|---|---|
| `[linkTypes]` (`ADR-SYS-LINKTYPE-001`) | Config-declared, additive relationship vocabulary, `W630` for a bad declaration, `E630`–`E636` at use sites, discoverable via `link-types` and `--agent-instructions` | Relationships only; source/target type lists name built-in types only |
| `custom_fields:` (§3.15) | Freeform scalar map on every element, queryable (`custom.<key>`), exempt from `W047` | No schema: no required key, no value type, no typo detection |
| MagicGrid overlay (`[profiles.magicgrid]`) | A hard-coded schema (`mg_*` keys) over `custom_fields:`, checks gated by a profile | Fixed in code; overlays built-in types, does not add new kinds |
| `MetadataDef` stereotypes (§8.15) | SysML v2 metadata applied to an element: typed tagged values (`typedBy`, `unit`, `range`, `enumValues`, `multiplicity`, `default`), `constraints:`/`checks:`, profiles, `autoApply:` | Adds data and checks to an element **of an existing type**; does not create a type, an id prefix, a lifecycle, a template or a `help` page |
| `[ids.prefixes]` | Extra id prefixes for an existing id-identified type | Identity only |

SysML v2 itself has the concept we need: **semantic metadata** (`SemanticMetadata`, §7.27.3) and
**user-defined keywords** (§7.27.4). `metadata def <habit> Habit :> SemanticMetadata { :>> baseType
= ... }` lets a model write `#habit item morningRun;` — a new kind of element that is, underneath,
an ordinary usage of a language kind. The textual keyword is the user's, the semantics are the
base kind's plus whatever the metadata declares.

Comparable tools all treat the type schema as **project administration**, separate from content:
Polarion work-item types with custom fields, enumerations and per-type workflows in the project
configuration; Jama item types with fields, pick lists and relationship rules; Codebeamer tracker
configuration (fields, state transitions); Jira issue types with custom fields, field
configurations and workflows; Capella extends its metamodel through viewpoints / Capella Studio
(heavyweight, compiled) or untyped property values (lightweight, unchecked). Obsidian keeps
property types vault-wide in `.obsidian/types.json`; Notion keeps the schema on the database.
All of them separate a type's *declaration* (fields, value types, lifecycle, allowed links) from
its *instances*, and all type a field once per type rather than per instance.

## Decision

### D1. Declaration lives in `.syscribe.toml`, in `[types.<Name>]` tables

The same config-gated, opt-in, additive posture as `[linkTypes]`, `[ids.prefixes]` and `[users]`.
A model with no `[types]` table behaves exactly as before: no new finding, no output change. Keys
may be written camelCase or snake_case.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `description` | string | absent | One-paragraph purpose; printed by `help <Type>`, `types`, the template and the agent-instructions section. A declaration without one is accepted (advice only) |
| `idPrefix` | string `^[A-Z][A-Z0-9]{1,11}$` | absent | Present ⇒ the type is **id-identified**: `id:` and `name:` are required, ids follow `^<P>(-[A-Z0-9]{2,12})*-[0-9]{3,8}$` (`[ids] max_digits` applies), files are `<id>.md`. Absent ⇒ **name-identified**: the file stem is the identity segment and `W042` governs it |
| `statuses` | list of strings | `["draft", "active", "retired"]` | The lifecycle. The first entry is the initial status, assumed when an element omits `status:`. `[]` declares a type with no lifecycle, on which any `status:` is `E007`. A status named `draft` has the format-wide draft meaning (draft-suppressed warnings stay silent) |
| `fields` | sub-tables `[types.<Name>.fields.<field>]` | none | Declared fields, see D3 |
| `openFields` | bool | `false` | `true` lets `custom_fields:` carry keys the type does not declare without `W771` |
| `links` | list of link-type names | absent = any | The `[linkTypes]` this type may hold as a source (`links:` keys). A declared link type's own `sourceTypes` still applies (`E633`) |
| `traceLinks` | list ⊆ `satisfies`, `refines`, `allocatedTo`, `dependsOn` | `[]` | The built-in relationship fields this type may hold. Each keeps every built-in rule and reverse index unchanged (a `Control` that `satisfies:` a requirement counts as a satisfying element for `W300`) |
| `sysmlKind` | `item` \| `part` \| `occurrence` \| `action` \| `attribute` \| `requirement` \| `constraint` \| `concern` | `item` | The SysML v2 base kind used by `export sysml` (D7). No Syscribe rule depends on it |
| `home` | package qualified name | absent | Where `template --write`, MCP `create_element` and the web create form put a new element when no location is given |
| `renamedFrom` | list of type names | `[]` | Former names of this type (D9) |
| `renamed` | sub-table `{ fields = {old = "new"}, statuses = {old = "new"} }` | none | Former field and status names (D9) |

Naming: a type name is a SysML v2 basic name in UpperCamel, `^[A-Z][A-Za-z0-9]*$`. It must not
equal (case-insensitively) a built-in element type name or alias, `Unknown`, a declared link
type, or another declared type or `renamedFrom` entry; an `idPrefix` must not equal a built-in
prefix, another declared type's prefix, or a prefix in `[ids.prefixes]`.

A structurally invalid declaration — bad or colliding name or prefix, an unknown field value
type, an enum with no values, a `default` that violates its own field, `links` naming an
undeclared link type, `traceLinks` naming an unsupported field, a rename cycle — is warning
**`W770`** naming the type and the defect, and **the declaration is ignored as a whole** (its
elements then raise `E005`, which lists the declared types). An unknown key is `W770` and is
otherwise ignored. This is the `W630` posture: a broken declaration can never half-apply.

### D2. A declared type is standalone: it inherits no built-in type's rules

`type: Habit` is its own kind. It accepts the **common** fields every element accepts — `type`,
`id`, `name`, `status`, `tags`, `extRef`, `displayOrder`, `custom_fields`, `links`, `metadata`,
`appliesWhen`, `traceBaselines`, `linkProvenance` — plus the fields in its own `traceLinks`.
Any other built-in field (`features:`, `supertype:`, `verifies:`, `reqDomain:` …) on a
user-type element is `W771`.

A type that should **behave as a built-in** — a `SafetyGoal` that counts for requirement
coverage, an `Inspection` that verifies — is not a user type. It is the built-in type with a
stereotype: `type: Requirement` + `metadata: [Safety::SafetyGoal]`, an extra prefix through
`[ids.prefixes] Requirement = ["SG"]`, typed tagged values and `checks:` on the `MetadataDef`,
`list Requirement --metadata Safety::SafetyGoal`. That route already exists, is the SysML v2
mechanism for specialising a language kind, and keeps every coverage and safety rule bound to the
type it was written for. `verifies` and `derivedFrom` are therefore not admissible in
`traceLinks` (their rules are TestCase- and Requirement-specific); a project wanting a looser
variant declares a link type with `extends`/`relax` (`ADR-SYS-LINKTYPE-001`). Open question 2
records the alternative.

### D3. Declared fields are typed values under `custom_fields:`

Fields are authored where author-defined data already lives, `custom_fields:`. Keeping them out
of the top-level frontmatter means a declared field can never collide with a built-in field added
by a later release, needs no `W047` special case, and keeps `--where custom.<key>`, `W041`,
sorted serialisation and the suspect projection (custom fields are normative content) working
unchanged. A declaration turns the freeform map into a checked one for elements of that type.

`[types.<Name>.fields.<field>]` — a field name is a basic name `^[A-Za-z_][A-Za-z0-9_]*$`:

| Key | Type | Default | Meaning |
|---|---|---|---|
| `type` | `string` \| `integer` \| `number` \| `boolean` \| `date` \| `datetime` \| `enum` \| `user` | `string` | Value type. `date` is ISO 8601 `YYYY-MM-DD`; `datetime` is RFC 3339; `user` is a username checked like `assignedTo:` (grammar always, the `[users]` roster when non-empty) |
| `values` | list of strings | — | Required for `enum` |
| `unit` | string | absent | For `integer`/`number`. The value is a bare number in this unit, or `"<number> <unit>"` of the same dimension (converted for display). A symbol the unit table does not know is an opaque label: only that exact symbol is accepted |
| `range` | `"lo..hi"` (either end may be empty) | absent | Inclusive bounds for `integer`/`number`/`date` |
| `pattern` | regex | absent | For `string` |
| `list` | bool | `false` | The value is a list of the declared type (a YAML list of scalars) |
| `required` | bool | `false` | Absent value is `E004` |
| `default` | value | absent | Assumed when the value is absent — by `show`, value references, `--where` and the template; never written into the file |
| `description` | string | absent | Shown by `help <Type>`, the template comment and the web detail panel |

There is no reference-valued field type. A relationship to another element is a declared link
type whose `targetTypes` names the user type (`[linkTypes.ownedBy] sourceTypes = ["Asset"],
targetTypes = ["Person"], cardinality = "0..1"`), so it resolves, validates, traverses (`follow`,
`impact`), takes part in suspect links and is visible from the target. One relationship
mechanism, not two. `[linkTypes]` `sourceTypes`/`targetTypes`, `MetadataDef` `annotates:` and a
reference-typed `MetadataDef` feature (`typedBy: Person`) accept declared type names.

### D4. Use-site checking reuses the codes whose meaning already fits

| Condition | Code |
|---|---|
| `type:` names neither a built-in nor a declared type | `E005` (existing) — the message now lists the declared types, or says none are declared and how to add a `[types.<Name>]` table, so a wrong guess self-corrects |
| A required field, `id:` or `name:` is absent | `E004` (existing) |
| `id:` does not match the type's id grammar | `E006` (existing); duplicates are `E101` |
| `status:` is not one of the type's statuses | `E007` (existing) — the message lists the declared statuses |
| A declared field's value has the wrong value type, is outside `values`/`range`/`pattern`, has a unit of another dimension, or is a list where a scalar is declared (or the reverse) | **`E770`** (new) — names the field, the declared type and the value |
| A `links:` key the type's `links` does not admit, or a built-in relationship field the type's `traceLinks` does not admit | **`E771`** (new) — names the field and the admissible ones |
| A `custom_fields:` key the type does not declare (unless `openFields`), or a built-in field outside the common set and `traceLinks` | **`W771`** (new, advisory, `--deny`-gateable) — the typo catcher, the `W047` of a declared type. `mg_*` keys are exempt (the MagicGrid overlay owns them) |
| A former type, field or status name from `renamedFrom`/`renamed` is in use | **`W772`** (new) — the value is still checked under the new name; `types migrate` rewrites it |
| The `[types]` table or one of its entries is malformed | **`W770`** (new), declaration ignored whole |

`E77x`/`W77x` are unused today. Draft suppression follows the format: `W771`/`W772` are
reported on drafts too (they are typos and stale names, not incompleteness).

### D5. Identity and ids

An id-identified user type is a first-class id type: `next-id <PREFIX>-<AREA>` (and
`--reserve`), `E101`, `check-ref`, resolution by id in every reference field, `move`. `[ids.prefixes]`
accepts a declared id-identified type as a key (widening `W046`), so a type can keep an old
prefix valid after its `idPrefix` changes. A name-identified user type is resolved by qualified
name like a `PartDef`.

### D6. A declared type gets the same surfaces as a built-in

- **Authoring**: `template <Type>` (with `-m`, from the declaration: required fields first, enum
  values and units as comments, `home` as the suggested location); `next-id`; `set <id>
  custom.<field>=<value>` and `custom.<field>.add` checked against the declaration before
  anything is written (today custom fields are read-only through `set` and `PUT`; for a declared
  field they become writable because they are now checkable); MCP `create_element` /
  `update_element` / `apply_changes` through the guarded-write engine, which re-validates.
- **Reading**: `list <Type>`, `ls`, `find`, `show` (declared fields as a labelled table with
  units, defaults marked `(default)`), `--where custom.<field>…` with typed comparison for
  numbers and dates, value references `{{HAB-001.target}}`, `links`/`follow`/`impact`.
- **Discovery**: `help <Type>` renders the declaration; `help --search` and `help tasks`
  ("author a <Type>") include declared types; a new `types [--json]` command and read-only MCP
  `element_types` tool list the vocabulary (mirroring `link-types`/`link_types`);
  `--agent-instructions` given a model root appends a `## Project element types` section, and the
  authoring prompt tells an agent to run `types` and never invent a type; the generated model
  guide's "Ids" and "Types" tables include declared types.
- **Web UI and `export-html`**: tree, detail panel and export render a declared type like any
  element, with the typed field table and status badge; the create form offers declared types.
- **Capabilities**: `[types]` is a model-format capability (`ADR-SYS-CAPS-001`): a model that
  uses it requires the release that introduced it, and an older binary says so instead of
  reporting `E005` on every element.

### D7. SysML v2 mapping: a user type is a semantic-metadata user-defined keyword

`export sysml` emits, once per declared type, `metadata def <Name> :> SemanticMetadata` with
`baseType` bound to the base usage of `sysmlKind` (`items`, `parts`, `occurrences`, …), and each
element as `#<Name> <kind> '<id-or-name>' { attribute <field> = <value>; … }`. Declared fields
become attributes; declared units go through the existing unit mapping. This is the SysML v2
reading of `type: Habit`: the Markdown spelling of `#Habit item`. SysML v2 ingestion of such a
keyword maps back to the declared type when the names match, otherwise to the base kind with the
metadata applied.

### D8. Interaction with existing mechanisms

- **Stereotypes**: `metadata:` is accepted on a user type and checked as on any element;
  `annotates:` may name a user type (`E318` widened).
- **MagicGrid**: unaffected. `mg_*` keys remain the overlay's; the overlay validates built-in
  types only.
- **Product lines**: `appliesWhen:` on a user-type element projects like any element.
- **Multi-repo**: a peer's elements are validated against the peer's own `[types]`; a local
  link's `targetTypes` matches a peer element by its declared type name.
- **Built-in collision over releases**: if a later release adds a built-in type whose name a
  project declared, the built-in wins, the declaration becomes `W770` naming the new built-in,
  and the capabilities registry lists the new name so the release notes can warn.

### D9. Migration when a declaration changes

The declaration is policy, the data is content; changing the policy never rewrites content
silently.

- **Field removed**: existing values stay and raise `W771`. `types migrate <Type> --drop <field>`
  removes them.
- **Field or status renamed**: the declaration records the old name in `renamed` (`fields = {
  freq = "cadence" }`, `statuses = { ongoing = "active" }`). The old name is accepted, checked
  under the new one, and raises `W772`; `types migrate [<Type>] [--dry-run] [--by … --commit]`
  rewrites old keys and statuses through the guarded-write engine (`fsio`, protected paths and
  agent attribution apply).
- **Status removed** without a rename: elements in it raise `E007` — a deliberate forced choice.
- **Field type narrowed** (string → enum, new range): non-conforming values raise `E770`; no
  automatic conversion.
- **Type renamed**: `renamedFrom = ["OldName"]` on the new table; `type: OldName` is accepted with
  `W772` and rewritten by `types migrate`.
- **`idPrefix` changed**: ids are stable and never rewritten. New ids take the new prefix; the old
  one stays valid by listing it in `[ids.prefixes]`.
- **Type removed**: its elements raise `E005`.

## Worked example: a life model

`model/.syscribe.toml`:

```toml
[types.Person]
description = "Someone in the household or a contact."   # name-identified: People/Ana.md
statuses = []
home = "People"
[types.Person.fields.birthday]
type = "date"
[types.Person.fields.email]
type = "string"
pattern = '^[^@\s]+@[^@\s]+$'

[types.Habit]
description = "A recurring practice, tracked over time."
idPrefix = "HAB"
statuses = ["active", "paused", "retired"]
links = ["keptBy"]
home = "Habits"
sysmlKind = "occurrence"
[types.Habit.fields.cadence]
type = "enum"
values = ["daily", "weekly", "monthly"]
required = true
[types.Habit.fields.target]
type = "number"
unit = "min"
range = "1.."
[types.Habit.fields.startedOn]
type = "date"

[types.Asset]
description = "Something owned that has a value, a warranty or a service schedule."
idPrefix = "AST"
statuses = ["owned", "lent", "sold", "disposed"]
links = ["ownedBy"]
home = "Assets"
[types.Asset.fields.purchased]
type = "date"
[types.Asset.fields.price]
type = "number"
unit = "EUR"            # unknown to the unit table: an opaque label
[types.Asset.fields.warrantyUntil]
type = "date"
[types.Asset.fields.serial]
type = "string"

[linkTypes.keptBy]
description = "The person who keeps this habit."
sourceTypes = ["Habit"]
targetTypes = ["Person"]
cardinality = "1"

[linkTypes.ownedBy]
description = "The owner of this asset."
inverse = "owns"
sourceTypes = ["Asset"]
targetTypes = ["Person"]
cardinality = "0..1"
```

`model/Habits/HAB-001.md`:

```markdown
---
type: Habit
id: HAB-001
name: Morning run
status: active
custom_fields:
  cadence: daily
  target: 30
  startedOn: 2026-01-05
links:
  keptBy: People::Ana
---

Run before breakfast. Counts on days with at least {{HAB-001.target}}.
```

`model/Assets/AST-004.md`:

```markdown
---
type: Asset
id: AST-004
name: Cargo bike
status: owned
custom_fields:
  purchased: 2025-04-12
  price: 3200
  warrantyUntil: 2027-04-12
  serial: "WTU-88123-K"
links:
  ownedBy: People::Ana
---

Service every spring; receipt scanned under Documents.
```

`custom_fields: { cadence: daly }` is `E770` (not one of `daily|weekly|monthly`), `cadance: daily`
is `W771` (undeclared) plus `E004` (`cadence` required), `type: Habbit` is `E005` listing
`Asset, Habit, Person`, and `links: { ownedBy: … }` on a Habit is `E771`.

An engineering type is declared the same way:

```toml
[types.ChangeRequest]
description = "A requested change to approved content, with its disposition."
idPrefix = "CR"
statuses = ["submitted", "assessed", "accepted", "rejected", "implemented"]
links = ["affects"]
[types.ChangeRequest.fields.raisedBy]
type = "user"
required = true
[types.ChangeRequest.fields.severity]
type = "enum"
values = ["minor", "major", "critical"]
```

**Shipping a life profile** is a later, separate step: first a validated worked model under
`examples/life/` (exercised in CI like `examples/link-types/`), then `init --profile life`
writing the same `[types]`/`[linkTypes]` tables from an embedded TOML. Nothing in this ADR
depends on it.

## Consequences

- Purely additive: no `[types]` table ⇒ no new finding and no output change. New codes `E770`,
  `E771`, `W770`, `W771`, `W772`; `E004`, `E005`, `E006`, `E007`, `W046`, `E318` widen their
  conditions; both catalogues (`prompts/spec/validation.md`, `docs/validation/rules.md`) gain the
  rows.
- `ElementType` is a closed enum. The implementation needs a `User(<interned name>)` variant (the
  `EdgeKind::Custom` interning in `link_types.rs` is the template), a registry installed by
  `ValidateConfig::with_model_root` before the walker classifies elements, and every
  `match` on `ElementType` deciding what a user type means (generic arm, no built-in handler).
- Custom fields become writable through `set`/`PUT`/MCP for declared fields only; undeclared
  custom fields stay read-only as today.
- The type vocabulary is project policy and not part of a baseline seal: changing `[types]` can
  change the findings on a frozen scope without changing its content (open question 7).
- A declared type does not count for any built-in coverage rule except through the
  `traceLinks` it holds (`satisfies` feeding `satisfiedBy`). Projects that need coverage
  semantics use a stereotyped built-in type.
- The discoverability checklist applies in full: template, help, search, tasks, explain,
  agent-guide and docs (`docs/model-guide/user-types.md`, spec §3.x and §12.10 cross-reference).

## Alternatives considered

- **A `TypeDef` model element (or `MetadataDef` with `isSemantic: true` and a `baseType`)**.
  Closer to SysML v2, carries a documentation body, is versioned and sealed with the model, and
  could be shared across repositories through `repoImports:`. Rejected for now for the reasons
  `ADR-SYS-LINKTYPE-001` rejected `LinkTypeDef`: the type vocabulary must be known before any
  element is classified (the walker, `W047`/`W771`, id resolution and `E005` all depend on it),
  so a model-file declaration needs its own pre-pass and bootstrap rules (a `TypeDef` that is
  itself malformed or variant-dependent); it is project policy like `[ids.prefixes]`, and an
  agent's `protected_paths` can guard one config file more simply than a set of elements. The
  config schema reuses the `MetadataDef` feature vocabulary (`unit`, `range`, enum values,
  `default`, list ⇔ multiplicity), so a later reader of both forms is a translation, not a
  redesign.
- **"Behaves as" inheritance (`basedOn: Requirement|TestCase|PartDef`)**. Would let a user type
  inherit a built-in's schema, rules and coverage role. Rejected: it duplicates stereotypes,
  which already specialise a built-in faithfully to SysML v2, and it makes every built-in rule
  answer "is this element a Requirement?" through a second, project-defined path — a large,
  safety-relevant surface (coverage, `E310`, `W002`/`W305`, suspect, baselines). Kept as open
  question 2.
- **Declared fields as top-level frontmatter keys** (Obsidian-style). Terser, but any field a
  later release adds to the built-in schema could silently change meaning in a user's model, and
  `W047` would need per-type exemptions. Rejected, as `ADR-SYS-LINKTYPE-001` rejected top-level
  link keys. Kept as open question 1.
- **Schema on `custom_fields:` for built-in types too** (`[types.Requirement.fields.costCenter]`).
  Rejected: typed tagged values on built-in types are what stereotypes are for, and `[types]` is
  kept to new kinds so a built-in name in it is always a mistake (`W770`).
- **Do nothing; use `type: Package` + `custom_fields:`**. No identity, lifecycle, typing or
  discovery; an agent cannot learn the vocabulary. Rejected.

## Open questions

1. **Where do declared field values live?**
   - (a) under `custom_fields:` — no collision with future built-in fields, existing query and
     shape machinery reused. **Recommended.**
   - (b) as top-level keys — terser, closer to Obsidian/Notion properties; needs a collision
     policy for future built-in fields and per-type `W047` exemptions.
   - (c) under a new `fields:` map — clean name, but a second home for author-defined data next
     to `custom_fields:`.
2. **May a declared type behave as a built-in for coverage and rules?**
   - (a) No; a declared type is standalone, and specialising a built-in is a stereotype on the
     built-in type plus `[ids.prefixes]`. Close the remaining gaps there (a per-stereotype
     template, `help` for a `MetadataDef`). **Recommended.**
   - (b) `basedOn: <built-in>` with full inheritance of schema, rules and coverage role.
   - (c) `basedOn:` limited to the SysML export kind (already covered by `sysmlKind`).
3. **Reference-valued fields.**
   - (a) None; relationships are `[linkTypes]` with `targetTypes` naming the user type.
     **Recommended.**
   - (b) A `type = "ref"`, `to = "<Type>"` field that desugars to an implicit link type (one
     table instead of two, at the cost of a second spelling of a relationship).
   - (c) Both, with (b) documented as sugar.
4. **Undeclared `custom_fields:` keys on a declared type.**
   - (a) `W771` by default, `openFields = true` to allow them. **Recommended** (typo detection is
     the main value for an agent author).
   - (b) Silent by default, `strictFields = true` to warn.
   - (c) An error.
5. **Default lifecycle when `statuses` is omitted.**
   - (a) `draft, active, retired`, giving draft suppression for free. **Recommended.**
   - (b) No lifecycle unless declared.
   - (c) The `Requirement` lifecycle.
6. **Sharing one type vocabulary across models and repositories.**
   - (a) Not in this ADR; each repository declares its own, peers validated against their own.
     **Recommended** for the first release.
   - (b) `[types] include = ["<path>.toml"]` now.
   - (c) Model-file `TypeDef` elements importable through `repoImports:` (reopens the
     declaration-location decision).
7. **Is the declaration part of a release baseline?**
   - (a) The baseline manifest records a digest of the `[types]` and `[linkTypes]` tables, and
     `baseline verify` warns when they changed. **Recommended.**
   - (b) No; the vocabulary is policy outside the seal.
8. **How the life profile ships.**
   - (a) `examples/life/` first, then `init --profile life` from an embedded TOML.
     **Recommended.**
   - (b) `init --profile life` only.
   - (c) A separate repository of profiles.
