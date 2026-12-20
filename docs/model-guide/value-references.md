# Value references

A design number is often repeated across elements: a size budget in a design element, the
same figure in a requirement, again in a TestCase scenario and in a planning item. When it
changes, every copy has to be found by hand. A **value reference** states the value once and
cites it everywhere else (GH #452, spec §5.8):

```markdown
The policy snapshot is {{PolicydBounds.snapshotFixedBytes}} long.
```

`show`, `export-html` and the web detail panel print the attribute's current value with its
unit — `The policy snapshot is 47244 B long.` — while the file keeps the reference. When the
budget changes, every rendering follows.

## Syntax

`{{Elem.attr}}`

- `Elem` names the element, resolved in this order: a stable id (`REQ-…`, `TC-…`), an exact
  qualified name (`Arch::PolicydBounds`), then its **basic name** — the last qualified-name
  segment (`PolicydBounds`) — when exactly one element in the model has it. If several elements
  share the basic name, the reference is `E331` and the message lists their qualified names;
  write the qualified name or the id instead. No display-name or fuzzy matching.
- `attr` names one attribute of it, as a dotted path where values nest
  (`{{PolicydBounds.snapshot.header}}`, `{{PolicydBounds.Budget.limitKb}}`).
- An optional `|unit` suffix is accepted; the unit is always rendered.

## What counts as an attribute

Every named slot of an element that holds a single scalar value:

| Form | Reference | Value rendered |
|---|---|---|
| `features:` entry with `value:` (else `default:`) | `{{Elem.name}}` | the value and its `unit:` |
| nested `features:` entry | `{{Elem.outer.inner}}` | the value and its `unit:` |
| `Attribute` child element (`Elem/maxClients.md`) | `{{Elem.maxClients}}` | its `value:` (an `AttributeDef`: `default:`) and `unit:` |
| stereotype tagged value (`metadata:`) | `{{Elem.Budget.limitKb}}`, or `{{Elem.limitKb}}` when one application has the key | the value, else the `MetadataDef` default, and the feature's `unit:` |
| budget / timing field | `{{Elem.ram}}`, `flash`, `nvm`, `stack`, `*Capacity`, `margin`, `period`, `deadline`, `priority`, `cpuMargin`, `wcet`, `failureRate`, `diagnosticCoverage` | the field as written |

```yaml
---
type: PartDef
name: PolicydBounds
features:
  - name: snapshotFixedBytes
    typedBy: ScalarValues::Integer
    value: 47244
    unit: B
---
```

A list, a map, or a feature with neither `value:` nor `default:` (a port) is an attribute
without a value; referencing it is `E331`.

## Where references are read

In the Markdown body, outside code. Inline code spans and fenced blocks keep the text literal,
so documentation can show the syntax — **except** fenced `gherkin` (also `feature`,
`cucumber`) blocks, which hold TestCase scenarios and are read:

````markdown
```gherkin
Scenario: the snapshot fits
  Given a snapshot of {{PolicydBounds.snapshotFixedBytes}}
  Then it is accepted
```
````

Inline code spans inside a scenario block stay literal. The frontmatter and the element's
`name` are not read, except the expressions of an executable state machine (next section).

## In executable machines and scenario steps

A state machine and an executable scenario read the current design value too (GH #590,
`REQ-TRS-ATTRREF-006`), so running the scenarios checks it and a knockout screen can kill it
([knockout](knockout.md)):

<!-- syscribe-example: skip reason="an excerpt: the Grid element it reads and the states it targets are not shown" -->
```yaml
---
type: StateDef
name: GridMonitor
subStates:
  - name: Excursion
    transitions:
      - {target: Tripped, accept: {after: "{{Grid.clearingMs}}"}}
      - {target: Normal, accept: {payload: Sample, as: s}, guard: "s.pu <= {{Grid.limitPu}}"}
---
```

```gherkin
Scenario: trips at the clearing time
  When Sample is injected with pu = {{Grid.limitPu}} + 0.05
  And {{Grid.clearingMs}} elapses
  Then GridMonitor is in state Tripped
```

- **Where.** Every string of a machine's `variables:`, `subStates:`, `transitions:`,
  `initialEffect:` and `entryAction:` — guards, `after:`, `when:`, `assign:`, `effect:`, `send:`
  payloads, initial values. In a TestCase, the step lines (`Given`, `When`, `Then`, `And`,
  `But`, `*`) and `Examples:` rows of its `gherkin` blocks. Titles are left as written, so a
  scenario keeps its title, and its recorded results, when the value changes.
- **Units.** A number whose `unit:` the expression language knows becomes a quantity:
  `{{Grid.clearingMs}}` with `value: 600, unit: ms` reads as `(600 ms)`, so the timer above fires
  after 0.6 s and a guard compares it with operands of the same dimension. To compare with a plain
  number, divide by the unit: `s.v <= {{Grid.maxV}} / (1 V)`. A number with no unit, or a unit the
  language does not know (`pu`, `count`), reads as the plain number; in an `after:` that is not a
  duration (`E882`), so give the attribute a time unit. A value of another dimension
  (`{{Grid.maxV}}` with `unit: V`, read as `(230 V)`) is `E882` in an `after:` too: every command
  that runs the machine refuses it, never arms it as seconds (GH #607). `true`/`false` and any other value read
  as written — quote a string or enumeration literal yourself (`mode == '{{Ctl.mode}}'`), as for
  a feature parameter. Do not write the unit after the reference (`{{Grid.clearingMs}} ms`): the
  value already carries it, and the doubled unit is `E331`.
- **Feature parameters first.** `{{Features::Grid.clearingMs}}` (an element part that is a
  `FeatureDef`, or a `::` path / `FEAT-` id that resolves to nothing) stays a
  [feature-parameter placeholder](variability.md): the projection fills it under `--config`, in
  the machine and in the same step lines and `Examples:` rows (GH #609, `REQ-TRS-PHOLD-004`;
  titles never), and on the base model the machine does not run and the step errors quoting it.
  A placeholder keeps its own unit rule: it reads as written (`{{Features::Grid.clearingMs}} ms`,
  or `{{Features::Grid.clearingMs|unit}}` to append the parameter's `unit:`), exactly as in the
  machine, so a step and the machine read the parameter alike.
- **Product lines.** Under `--config` the reference reads the projected model, so a
  `features:` entry or element gated by `appliesWhen:` gives the value of that product. An
  attribute bound to a parameter (`value: "{{Features::F.p}}"`, GH #601) reads as the placeholder
  it holds — `({{Features::F.p}} V)` with the entry's unit, else `({{Features::F.p|unit}})` — so
  it is substituted like the placeholder: the product's value under `--config`, the default in
  `validate`, and without `--config` a run asks for one. See
  [variant-dependent attributes](#variant-dependent-attributes).
- **Errors.** A reference that does not resolve, or cannot be read as an expression, is `E331`
  in `validate`, which then checks the machine with `0` (`0 s` in an `after:`) in its place, so
  no parse error points at the braces. `simulate`, `requirement-coverage` and `knockout` report
  the machine's `E331` and run nothing; a step with such a reference errors and quotes it.
- **Not yet.** Executable `ActionDef`s and the `injection:` of a fault model do not read value
  references.
- **Evidence.** The value is part of the lowered machine, so its `machineHash` changes with it and
  recorded evidence of the old machine goes stale, as for any other edit of the machine.

`{{Features::Display.sizeInch}}`-style references to a `FeatureDef` parameter are
[feature-parameter placeholders](variability.md) and keep their own rules: a reference whose
element is a `FeatureDef`, or a `::` path / `FEAT-` id that resolves to nothing, is a placeholder
(`E240`/`E241`), not a value reference. An unresolved bare name starting with a lowercase letter
(`{{ user.name }}`) is template text and is ignored.

## Checks

| Code | When |
|---|---|
| `E331` | A value reference does not resolve: the element is unknown, the attribute is unknown (the message lists the attributes that have a value), or the attribute has no single scalar value. In a state machine or a scenario step, also a reference that cannot be read as an expression (a unit written after it) |
| `W095` | Opt-in. A numeric literal in the body equals the **current** value of an attribute of an element the holder links to |
| `W096` | A non-draft element's body holds a numeric literal equal to a **previous** value of such an attribute — a stale copy, found in git history |

*Links* are every outgoing reference: `satisfies`, `verifies`, `verifiesElement`,
`derivedFrom`, `refines`, `allocatedTo`/`allocatedFrom`, `typedBy`, `supertype`, `achieves`,
`evidence` `ref:`, user-defined `links:`, and the elements of the body's own value references.

### Avoiding noise

A literal is compared only when it is a whole token — not part of an id (`TC-47244`), a version
(`v12.5.1`), a date (`2026-11-07`), a time (`12:30`) or a word; a unit directly after it
(`10ms`) is fine. Thousands separators are read, so `47 244`, `47,244`, `47_244` and `47'244`
all match `47244`. Values below **10** and integers from **1900 to 2100** (years) are never
compared. An attribute value is compared when it is a plain number, optionally followed by a
unit word (`12 KiB` compares as 12); magnitudes are compared as written, without unit
conversion. Code is skipped exactly as for references.

### Turning on copied-value checks

```toml
# .syscribe.toml
[references]
copied_values = true
```

`copied_values` must be `true` or `false`; anything else is reported as `W094` against
`.syscribe.toml` and ignored. `lint-docs` applies `W095` (advisory) to external Markdown, where
a document's links are the elements it cites with value references.

### Stale copies

`W096` needs no configuration. For each attribute an element links to, the tool reads the
committed versions of the file that holds it — one `git log --follow` and one
`git cat-file --batch` per file, at most `[agents] audit_limit` commits (default 200), cached
per file — and collects the values it held before. A literal equal to one of them, and to no
current value, is a stale copy: `46 852` left in a TestCase after the budget became `47 244`.
Draft elements are exempt; without git nothing is reported.

## Variant-dependent attributes

An attribute held by an **alternative group** (same-name `features:` entries gated by
`appliesWhen:`, see [variability](variability.md)) or **bound** to a feature parameter has a
value per product (GH #601, `REQ-TRS-VARVAL-006`):

- **With `--config`** every reader (`show --config`, MCP `get_element` with `config`, `export --config`,
  `export --resolved --config`, the generator request, `simulate`/`compile` under `--config`) reads the
  projected, substituted entry:
  `Trips at {{Inverter.maxV}}` renders `Trips at 132 V` for the US product.
- **Without `--config`** a reference in a body is left as written (`show`, `export`, the web
  panel, MCP `docRendered`) rather than rendering an arbitrary alternative. In a machine or a
  step, `validate` checks a gated one at its first alternative and a bound one at the
  parameter's default; a run is refused with
  ``… is variant-dependent — `maxV` is 253 V when Features::Grid::EU, 132 V when Features::Grid::US: run with --config <CONF>``
  (a bound one with the feature parameter's own `reads feature parameter …` message).
- **`refs Elem.attr`** lists every alternative with its condition, and the parameter a bound one
  reads (`alternatives` in `--json`), with one knockout grade per alternative (`knockoutAlternatives`).
  `show`'s features table and the web detail panel list every alternative with its value and
  condition (GH #601, `REQ-TRS-VARVAL-005`).
- **Copies.** `W095` and `W096` compare a literal with every alternative's value.

A plain duplicate (same-name entries, none gated, `W252`) is not variant-dependent: readers take
the first, as before.

## Finding every use: `refs Elem.attr`

```
syscribe -m <root> refs PolicydBounds.snapshotFixedBytes
syscribe -m <root> refs PolicydBounds.snapshotFixedBytes --json
```

prints the value and three sections — *Uses* (every `{{…}}`), *Literal copies of the current
value* and *Stale copies of previous values* (with the previous value and the commit that held
it) — over the elements that link to `PolicydBounds`. Replace each copy with the reference.

## In external documents

A document outside the model — a LaTeX report, a Typst or AsciiDoc file, an HTML page — uses
the same reference, and `render` writes the file with each one replaced:

```
syscribe -m <root> render doc/chapter.tex --out build/chapter.tex [--config <CONF>]
```

```latex
The heater shall not exceed <<Limits.maxTemp>> and settles within <<Rig.settle>>.
```

becomes `The heater shall not exceed 120\,\textdegree{}C and settles within 150\,ms.`

- **Delimiters.** `{{ }}` clashes with braces in LaTeX. Choose others per file type in
  `.syscribe.toml` (`[documents.delimiters]`, below) or for one call with
  `--open '<<' --close '>>'`. Delimiters are punctuation only.
- **Escaping and units.** The value is escaped for the target and the unit set as the target
  writes a quantity: `latex` (`150\,ms`, `120\,\textdegree{}C`, `50\%`), `typst` (`150~ms`),
  `html` (`150&#8239;ms`, `120&#8239;&deg;C`), `markdown` and `none` (`150 ms`). The target
  follows the file extension; `--escape` overrides it. `<<Elem.attr|value>>` writes the bare
  value, for a macro that formats the unit itself.
- **Feature parameters.** A reference may name a feature and one of its parameters
  (`<<Limits.maxTemp>>`, `<<FEAT-LIMITS.maxTemp>>`). It takes the value bound in the
  `--config` Configuration; without one, the fixed, derived or default value.
- **Strict.** A reference that does not resolve stops the render: `<file>:<line>: E331: …`
  for each, nothing written, exit 1. In Markdown a reference inside code is left as written;
  in other languages every delimited `X.y` is a reference.

```toml
[documents]
paths = ["../doc"]              # files or directories, relative to the model root
extensions = ["tex", "typ"]     # text types read beside .md (default: tex, typ, adoc, html, txt)

[documents.delimiters]
tex = ["<<", ">>"]
```

With the table in place the documents take part in the checks:

- `lint-docs doc/` reads the listed file types: stale ids (`W099`), item and question
  references (`W092`, `W094`), copied values (`W095`, with `[references] copied_values`), and
  `W098` for a value reference that does not resolve.
- `refs <Elem>.<attr>` adds *Uses in documents*: the file and line of every use under
  `paths`, so a changed value shows which document sections it touches. `refs
  <Feature>.<param>` does the same for a feature parameter.

A malformed entry of the table is reported as a warning by the command that reads it, and ignored.

Worked example: `examples/doc-render/`.
