# User-Defined Element Types

A project can declare element types the format does not name — `Supplier`, `ChangeRequest`,
`Risk`, or, for a household model, `Person`, `Habit` and `Possession` — and author, check, query
and discover their elements like built-in ones (`ADR-SYS-USERTYPE-001`, spec §12.10a, GH #637).

The feature is opt-in: a model without a `[types]` table in its `.syscribe.toml` is unaffected.

## When to use one

| You want | Use |
|---|---|
| A new kind of element with its own fields, lifecycle and links | a declared type (`[types.<Name>]`) |
| A stricter or annotated built-in type (a safety requirement, a supplier part) | a `MetadataDef` stereotype applied with `metadata:` — the built-in rules stay in force |
| One more data field on an existing element | `custom_fields:` |
| A new relationship | a link type (`[linkTypes.<name>]`, [guide](link-types.md)) |

A declared type is **standalone**: it inherits no built-in rule. Coverage, `W300`, `E310`,
suspect links of `verifies`/`derivedFrom` and every other rule written for `Requirement` or
`TestCase` never apply to it.

## Declaring a type

```toml
[types.Habit]
description = "A recurring practice, tracked over time."
idPrefix    = "HAB"
statuses    = ["active", "paused", "retired"]
links       = ["keptBy"]
traceLinks  = ["satisfies"]
home        = "Habits"
sysmlKind   = "occurrence"

[types.Habit.fields.cadence]
type     = "enum"
values   = ["daily", "weekly", "monthly"]
required = true

[types.Habit.fields.target]
type  = "number"
unit  = "min"
range = "1.."

[types.Habit.fields.streak]
type    = "integer"
default = 0

[linkTypes.keptBy]
sourceTypes = ["Habit"]
targetTypes = ["Person"]
cardinality = "1"
```

| Key | Default | Meaning |
|---|---|---|
| `description` | — | Shown by `types`, `help`, `template` and the agent instructions |
| `idPrefix` | — | Present: id-identified (`HAB-001`, file `HAB-001.md`, `next-id HAB-<AREA>`). Absent: name-identified (the file stem is the identity) |
| `statuses` | `draft`, `active`, `retired` | The lifecycle; the first is the initial one; `[]` means no status |
| `fields.<field>` | — | Typed fields (below) |
| `openFields` | `false` | Accept undeclared `custom_fields:` keys |
| `recurs` | `false` | Elements may carry `recurs:` and a `completions:` log — see [Recurring checks](recurrence.md) |
| `doneField` | absent | With `recurs = true`: a declared `date` field holding the done date instead of a log |
| `links` | `[]` | Declared link types an element may hold |
| `traceLinks` | `[]` | Built-in relationship fields an element may hold: `satisfies`, `refines`, `allocatedTo`, `dependsOn` |
| `sysmlKind` | `item` | SysML v2 base kind for `export-sysml` |
| `home` | — | Package new elements go under |
| `renamedFrom`, `renamed` | — | Former type, field and status names (see Renaming) |

A type name is UpperCamel and must not reuse a built-in type, a link type or another declared
name; a malformed declaration is `W770` and ignored as a whole. Extra id prefixes go in
`[ids.prefixes]` under the type name, as for built-in types.

### Field types

| `type` | Value | Extra keys |
|---|---|---|
| `string` | text | `pattern` |
| `integer` | whole number | `range` |
| `number` | number or `"<n> <unit>"` | `unit` (converted: `"0.5 h"` is 30 for `unit = "min"`), `range` |
| `boolean` | `true` / `false` | |
| `date` | `YYYY-MM-DD` | `expires = true` puts the date on the agenda as an expiry date, `lead = "P6M"` its soon window ([Recurring checks](recurrence.md)) |
| `datetime` | RFC 3339 | |
| `enum` | one of `values` | `values` |
| `user` | a username (checked against `[users]` when set) | |

Every field may set `list`, `required`, `default` and `description`. A `range` is `"lo..hi"`,
`"lo.."` or `"..hi"`.

## Authoring an element

```bash
syscribe -m model/ types                       # the declared vocabulary
syscribe -m model/ help Habit                  # one type: identity, lifecycle, fields, links
syscribe -m model/ next-id HAB-RUN             # a free id
syscribe -m model/ template Habit              # a skeleton from the declaration
```

<!-- syscribe-example: skip reason="needs the [types] and [linkTypes] of examples/life/model and its People/Goals elements; that model is validated by TC-TRS-USERTYPE-010" -->
```yaml
---
type: Habit
id: HAB-001
name: Morning run
status: active
custom_fields:
  cadence: daily
  target: 30
links:
  keptBy: People::Ana
satisfies: [REQ-LIFE-001]
---

Run before breakfast. A day counts when the run lasts at least {{HAB-001.target}}.
```

Change a field with `set`, which checks it against the declaration before writing:

```bash
syscribe -m model/ set HAB-001 custom.target="0.75 h"
syscribe -m model/ set HAB-001 custom.cadence=hourly     # refused: E770
syscribe -m model/ set HAB-001 status=paused
```

## Reading

- `list Habit`, `find`, `ls`, `show HAB-001` (a "Habit fields" table with units and defaults),
  `show --json` (`declaredFields`), `export-html` and the web UI detail panel.
- `list Habit --where 'custom.target>=20'` and `--where 'custom.startedOn<2026-01-01'` (quoted, so the shell does not read `>`/`<` as a redirection) compare numbers
  (in the field's unit) and dates by value.
- `{{HAB-001.target}}` in a body renders `30 min`; `refs HAB-001.target` lists its uses.
- MCP: `element_types`, `describe_type`, `get_element`; `create_element` (no location → the
  type's `home`) and `update_element` go through the guarded write, which refuses a write that
  introduces a new `E004`, `E770` or `E771` on an element of a declared type (as `set` does; a dry
  run reports it, a finding already present does not block). The web write routes use the same gate.

## Checks

| Code | Meaning |
|---|---|
| `W770` | malformed declaration (ignored) or unknown key |
| `E005` | unknown `type:` — lists the declared types |
| `E004` | missing `id`/`name` on an id-identified type, or a required field without a default |
| `E006`, `E101` | id grammar, duplicate id |
| `E007` | status not declared |
| `E770` | value not of the declared type |
| `E771` | link or relationship field not admitted |
| `W771` | undeclared field (replaces `W047` on these elements) |
| `W772` | former type, field or status name |

## Renaming

Rename a type, field or status in the declaration and keep the old name:

```toml
[types.Habit]
renamedFrom = ["Routine"]
[types.Habit.renamed]
fields   = { freq = "cadence" }
statuses = { ongoing = "active" }
```

Elements still using an old name validate with `W772`. Then rewrite them:

```bash
syscribe -m model/ types migrate --dry-run
syscribe -m model/ types migrate --by me --reason "rename Routine to Habit" --commit
syscribe -m model/ types migrate Habit --drop mood          # also remove an undeclared field
```

## SysML v2 and baselines

`export-sysml` writes each used type as `metadata def Habit :> SemanticMetadata` with `baseType`
bound to its `sysmlKind`, and each element as `#Habit occurrence 'HAB-001' { attribute target =
30 [min]; … }`. A baseline manifest records a digest of `[types]` and `[linkTypes]`;
`baseline verify` warns when the vocabulary changed since the seal.

## Stereotypes

For a specialised built-in type, a stereotype keeps the built-in rules:

```bash
syscribe -m model/ help DALAnnotation                           # what it annotates, its tagged values
syscribe -m model/ template PartDef --stereotype DALAnnotation  # a skeleton applying it
```

## Worked example

`examples/life/` is a household kept as a model: `Person`, `Habit`, `Possession`, `Paperwork` and
`JournalEntry`, the link types `keptBy` and `ownedBy`, and goals as native requirements with
planning items.

Model-format capability: `userTypes` (since 0.67.0) — list it in `[syscribe] requires` ([Model-Format Capabilities](../reference/capabilities.md)).
