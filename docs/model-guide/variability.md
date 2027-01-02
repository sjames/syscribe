# Variability & Product Lines

`GUIDE · VARIABILITY`

Syscribe models a whole **product line** as one repository — the **150% model** — and projects it onto individual products (**100% models**) on demand. Everything in this guide is **opt-in**: a model with no `FeatureDef` behaves exactly as a single-product model, and none of these validation rules fire on it. The one visible difference is the `--config` lens: on such a model `--config <X>` is a usage error (exit 1) unless `<X>` names a stored `Configuration`.

The capability has four layers, each building on the last, plus an optional fifth for multi-repo product lines:

1. **Feature model** — what can vary (`FeatureDef`, `Configuration`).
2. **Conditioning** — which elements belong to which variants (`appliesWhen:`).
3. **Analysis** — is the variability sound? (`feature-check`, `feature-check --deep`).
4. **Projection** — view and validate one variant (`--config`).
5. **Hierarchical composition** — consolidate other, already-configured product lines (`subConfigurations:`; opt-in, §5 below).

The words this guide uses — and the names ISO/IEC 26580 and other PLE tools give the same things — are collected in [Terminology](#terminology) at the end. Note one collision up front: a **PLE feature** is a `FeatureDef`; the `features:` list on a `PartDef`, `Part` or other element holds SysML **usage entries** (attributes, ports, parts), which have nothing to do with product-line variability.

---

## 1. The feature model

A **`FeatureDef`** is one node of the feature tree — a selectable characteristic of a product (a *PLE feature*, not a `features:` usage entry). Nesting (directory or `parentFeature:`) forms the tree; `groupKind:` gives the variability type.

```yaml
# Features/Platform/_index.md        (a mandatory XOR group)
---
type: FeatureDef
id: FEAT-PLATFORM-001       # mandatory stable id (E201 if missing)
name: Platform
mandatory: true             # membership: every product has a platform...
groupKind: alternative      # ...and picks exactly one child (XOR)
---
# Features/Platform/CortexM.md
---
type: FeatureDef
id: FEAT-CORTEXM-001
name: CortexM
groupKind: optional
---
# Features/Platform/RiscV.md
---
type: FeatureDef
id: FEAT-RISCV-001
name: RiscV
groupKind: optional
---
# Features/Wdt.md               (an optional top-level feature)
---
type: FeatureDef
id: FEAT-WDT-001
name: Wdt
groupKind: optional
---
```

Two orthogonal axes ([`ADR-FM-003`](https://github.com/sjames/syscribe/tree/main/qual/ADRs), a decision of the tool-qualification model under `qual/`):

- **`groupKind`** describes how a feature's **children** are grouped: `optional` · `alternative` (XOR) · `or`.
- **`mandatory: true`** describes the feature's **membership** relative to its parent — selected whenever the parent is (or always, at top level). It is independent of `groupKind`, so a node can be a *mandatory XOR group* as above. (The legacy `groupKind: mandatory` is a shorthand for `mandatory: true` on a leaf.)

  Selecting a feature selects its group parents: a `Configuration` need not list `Platform: true` when it selects `Platform.Eco`. A `parameterBindings:` entry on `Platform` is then valid (no `E203`), `Platform` is not an orphan (`W024`), and the configuration-validity checks count it as selected. Listing the parent explicitly is still allowed; setting it to `false` while selecting a child is `E244`.

  A **mandatory group with optional children** (a `Protection` node that is in every product, whose `Afci` and `RapidShutdown` children are each optional) is spelled `mandatory: true` with `groupKind: optional`. Being selected in every `Configuration` is what `mandatory` means, so it does not raise `W012`; only an optional member that every `Configuration` happens to select does.

**Abstract features.** `isAbstract: true` marks a feature that only groups: it has no realisation of its own and exists to give its children a place in the tree (a `Platform` whose children are the real choices). It behaves as an abstract feature does in a proper feature model:

- it is a feature of the model like any other in the formula (it can be selected, and constraints can name it), but it **does not distinguish products**: a product is its set of *concrete* features, so the product count, `feature-check --enumerate` and the configurator count and list variants over concrete features only, and two models that differ only in abstract features are one product;
- a `Configuration` **must not name it**: an abstract feature is not a choice, so a `features:` entry for one, selected or not, is `E238`. The configurator can still select one to explore, but its **Save** leaves abstract features out;
- its **value in a configuration is derived**, not chosen: it is on exactly when the feature model forces it on given the configuration's concrete choices (a selected child, a mandatory abstract parent, a `requires:` that targets it), otherwise off. Everything that reads a configuration's selection sees that value: `appliesWhen:` conditions, `--config` projection, the matrix, `show`. So an element conditioned on an abstract feature is active exactly where the concrete selection entails it, and a `requires:` of an abstract feature is met by whatever entails it (`E219` only when nothing does). A configuration whose concrete choices contradict the model entails nothing; the value then falls back to "some feature below it is selected" and the contradiction is reported on its own (`E216`/`E217`/`E218`/`E244`, or `E225` where only the solver sees it);
- one that **groups nothing** is not abstract: `W239`.

The feature diagram draws it with a dashed outline and an italic name; the browser's Edit mode has an **abstract** checkbox and the MCP tool `edit_feature` has `setAbstract`.

Cross-tree constraints use `requires:` / `excludes:` (qualified names of other features). Quantitative variability uses typed `parameters:` (see below).

A **`Configuration`** (id `CONF-*`) is a complete named product: a `features:` **map** of `<FeatureDef qname>: true/false`.

```yaml
---
type: Configuration
id: CONF-MPS2-WDT-001
name: "MPS2 board with watchdog"
status: approved
featureModel: Features
features:
  Features::Platform::CortexM: true
  Features::Platform::RiscV: false
  Features::Wdt: true
---
```

> **Footgun guard (`W016`):** the selection block must be the `features:` **map**. A legacy `selections:` list is ignored and flagged — `syscribe show <CONF>` displays the parsed selections so you can see exactly what was read.

### Single-file authoring — `featureTree:` (REQ-TRS-FM-005)

A `FeatureDef`-per-file layout is heavyweight for a large or fast-iterating feature model. As an **additive, opt-in alternative**, a whole feature model can be authored in **one file** — `type: FeatureModel` — as a **flat** `featureTree:` list. The mandatory-XOR-group example above becomes:

```yaml
# Features/_index.md
---
type: FeatureModel
name: Features
featureTree:
  - name: Platform
    mandatory: true
    groupKind: alternative
  - name: Platform.CortexM      # dotted path relative to this sheet, not a single basic name
    groupKind: optional
  - name: Platform.RiscV
    groupKind: optional
  - name: Wdt
    id: FEAT-WDT-LEGACY         # explicit id: still honored, e.g. to keep a pre-existing one stable
    groupKind: optional
---
```

Each entry's `name:` is a **dot-separated path relative to the sheet**, not a single basic name: `Platform.CortexM` explodes to qname `Features::Platform::CortexM` — exactly what the two-file layout above produces — and the synthesized `FeatureDef`'s own `name:` is rewritten to just the last segment (`CortexM`), same as a real file's leaf label. There's no nesting/`children:` in the YAML shape itself and no recursion: the list is flat, and an ancestor path prefix needs no entry of its own (`Platform.CortexM` works even without a standalone `Platform` entry — it just means no parent membership/grouping is enforced on it, exactly as an ancestor directory that isn't itself a `FeatureDef` implies no parent today). Every other `FeatureDef` field — `mandatory`, `groupKind`, `cardinality`, `parentFeature`, `contributesTo`, `parameters`, `buildExports`, inline `requires`/`excludes` — is carried through unchanged, and an optional `doc:` string on an entry becomes that `FeatureDef`'s Markdown body. Once exploded, these are ordinary `FeatureDef` elements — every consumer (`validate`, `feature-check`, `matrix`, `configure`, the web UI) sees the same thing either way, and the two forms can be mixed across a model (some packages per-file, others single-sheet).

**`id:` is optional here** (REQ-TRS-FM-006) — unlike a plain per-file `FeatureDef`, where it stays mandatory (`E201`). Retyping a `FEAT-*` id on every entry of what can be a long flat list is exactly the friction this form should remove. When an entry omits `id:` (absent, `null`, or `""`), one is derived from its own dotted `name:`: segments uppercased, non-`[A-Z0-9]` characters stripped, joined with `-`, prefixed `FEAT-` — `Platform.CortexM` → `FEAT-PLATFORM-CORTEXM`. An explicit `id:` always wins. The derived id is assigned exactly as if hand-typed, so nothing new is checked for it: a segment that strips to fewer than 2 or more than 12 characters still fails the ordinary `FEAT-*` pattern check (`E006`), and a collision with another id anywhere in the model — hand-authored or itself derived — is still the ordinary duplicate-id check (`E101`). One trade-off worth having eyes open about: a derived id changes if the entry's `name:` is later renamed, so an `appliesWhen:`/`Configuration.features:`/`crossTreeConstraints:` reference that names the feature *by id* would need updating too — the same cost a rename already has on every qname-based reference to that feature. Give a feature an explicit `id:` if you need it to survive a rename.

**Cross-tree constraints** can live inline (`requires:`/`excludes:` on a `featureTree:` entry, as always) or be pulled into a separate, more reviewable `crossTreeConstraints:` list on the same sheet:

```yaml
crossTreeConstraints:
  - feature: Wdt
    requires: [Platform.CortexM]
  - feature: Platform.RiscV
    excludes: [Wdt]
```

`feature`/`requires`/`excludes` values resolve the same way everywhere in this section: a value containing `::` is already an absolute qname; one starting with `FEAT` is a stable id; anything else is a dotted path relative to the sheet, resolved exactly like a `featureTree:` entry's `name:`. A `feature:` that doesn't resolve to a `FeatureDef` synthesized from *this sheet's own* `featureTree:` is `E233` — there's nothing local to attach the constraint to. Inline `requires:`/`excludes:` on a `featureTree:` entry also accept a path relative to the sheet when it names another entry of the same sheet, so `requires: [Protection.Afci]` works next to `requires: [FEAT-GTI-AFCI]` and `requires: [Features::Protection::Afci]`. A value that names no entry of the sheet is left as written and resolved as a qname or id.

**Which form each field takes.** The dotted tree path is a name *inside the sheet* only. Everywhere else a feature is its qualified name or its `FEAT-` id, and a parameter is `<qualified name>.<parameter>`:

| Field | Accepted forms |
|---|---|
| `featureTree:` entry `requires:`/`excludes:`, `crossTreeConstraints:` | `Group.Leaf` (relative to the sheet), `Features::Group::Leaf`, `FEAT-…` |
| `appliesWhen:`, `Configuration.features:` keys | `Features::Group::Leaf`, `FEAT-…` |
| `parameterBindings:` keys, `parameterConstraints` | `Features::Group::Leaf.param` |
| placeholders | `{{Features::Group::Leaf.param}}`, `{{FEAT-….param}}` |

An unresolved reference (`E212`, `E209`, `E239`, `E222`, `E241`) says which form its field accepts and, when one is close, which feature it most likely meant: `appliesWhen: Features::Protection.Afci` reports *did you mean 'Features::Protection::Afci'?*.

**`parameterConstraints:`** (§9.7's cross-feature numeric constraints, normally on a `Package`/`LibraryPackage`/`Namespace` `_index.md`) can also be declared directly on the `FeatureModel` sheet — the natural single home for everything about this feature model:

```yaml
parameterConstraints:
  - id: PC-AMP-MIN
    expression: "Features::Topology.maxCpus >= 2"
    appliesWhen: "Features::Cpu::CortexA and Features::Topology::Amp"
    severity: error
```

New findings specific to this form: `E231` (an entry has no `name:`, isn't a mapping, or its dotted path has an empty segment — the entry is dropped), `E232` (two entries resolve to the same qname), `E233` (a `crossTreeConstraints:` entry is malformed or its `feature:` doesn't resolve within the sheet), `W048` (`featureTree:`/`crossTreeConstraints:` declared on anything other than `type: FeatureModel`, or `parameterConstraints:` on anything other than a `Package`/`LibraryPackage`/`Namespace`/`FeatureModel` — inert, ignored). `Configuration` needs no equivalent — it's already exactly one file, and addresses features purely by qname/id with no dependency on how the `FeatureDef` was authored.

### Seeing and changing the feature model in the browser

`syscribe-server` serves the feature model at **Features** (`/features`): a feature diagram in FODA notation with the `feature-check --deep` analysis laid over it (core, dead, false-optional and void, each with its reason), a **configurator** that propagates choices, counts the products left and saves a `Configuration`, an **editor** that previews what a change does to the model's validity before it is written, an **impact** view of what a feature gates, and a **matrix** and **comparison** of the stored configurations. See the browser guide, [Feature model viewer](../browser/index.md#feature-model-viewer). A `Diagram` with `diagramKind: FeatureModel` puts the same diagram in the model (spec §8.16.8.9).

---

## 2. Conditioning elements — `appliesWhen:`

`appliesWhen:` conditions **any** element (including a `TestCase`) on a boolean expression over `FeatureDef` qualified names:

An inline usage entry (an entry of an element's `features:` list) or a `connections:`/`flowConnections:`/`bindingConnections:`/`successionConnections:` entry may carry its own `appliesWhen:` too; it is in a `--config` projection (and its diagram, `diff`, `validate --config`) only where the condition holds, exactly as a child element would be. `diff` lists such entries under "Inline usages and connections that differ" (`usages` in `--json`). Gate a connection together with the usage it joins. A `subStates:` or `transitions:` entry of a state machine takes a condition the same way (since 0.70.0): a sub-state that is left out takes its nested entries with it, and a transition that still names it is `W076` in that product, so gate the transition too ([State machines](state-machines.md#behaviour-that-only-some-products-have)). A child `Part` element cannot carry `role:`, so a variant-specific actor is an inline entry with `role: external` and `appliesWhen:`.

The entry's condition is **conjoined** with the element's effective condition and with the condition of every `features:` entry it is nested in (a nested entry is dropped with its holder), so it is not a second `appliesWhen:` on the root-to-leaf path and `E228` does not apply. Its operands are checked as an element's are: a malformed expression or an operand that is not a `FeatureDef` is `E209`, naming the entry by its path (`outer.inner`, `connections[0]`). `feature <F>` lists such entries under *Gates* (`Elem.entry`, also for a feature beneath `F`), and `list --feature <F>` their owners.

### A value that differs between products (GH #601)

Keep one element and state the value inside it, in one of two ways (`ADR-SYS-VARVAL-001`):

- **It follows a selection** (EU or US): write same-name `features:` usage entries, one per alternative, gated by exclusive `appliesWhen:` conditions — an *alternative group*.
- **It is a parameter of the product** (bound per Configuration, ranged, possibly derived): bind it once with a whole-value placeholder — see [bound values](#bound-values) below.

```yaml
features:
  - {name: maxV, value: 253, unit: V, appliesWhen: Features::Grid::EU}
  - {name: maxV, value: 132, unit: V, appliesWhen: Features::Grid::US}
  - {name: limit, value: "{{Features::Inverter.limitV}}"}     # bound: one line in total
```

`export --config CONF-US` (and `validate --config`, diagrams, the generator request, baselines with `frozenScope.config`) sees one `maxV`, 132 V. Same-name entries of one list (each nesting level on its own; a usage entry inherited through `supertype:`/`typedBy:` is a redefinition, not part of the group) are checked:

| Code | When |
|---|---|
| `E252` | A stored Configuration makes two entries of a group active and at least one carries `appliesWhen:`. The message names the Configuration, the attribute and both conditions. An entry a staged Configuration leaves undecided is not a clash |
| `W252` | A group none of whose entries is gated: a plain duplicate (readers take the first). Existing models keep validating; rename one entry, or gate both |
| `W253` | `feature-check --deep`: some valid product (found by the SAT engine, with a witness) has two active entries, or none while the element is active |

A value reference `{{Inverter.maxV}}` reads the projected entry under `--config` and stays as written without it ([value references](value-references.md#variant-dependent-attributes)); `refs Inverter.maxV` lists every alternative with its condition.

**Reading the values** (`REQ-TRS-VARVAL-005`). Without `--config`, `show Arch::Inverter` lists every alternative in its features table, with a `Value` and a `When` column (a bound value shows its placeholder), and the web detail panel lists them under *Variant values*. One product's view:

| Reader | With a Configuration |
|---|---|
| `show <elem> --config <C>` | the projected entries, bound values substituted, value references rendered; `contentHash` stays the base file's |
| MCP `get_element` `config: <C>` | the projected `frontmatter` and `docRendered` (`doc` and `contentHash` stay the base file's; `config` echoed) |
| `export --config <C>`, the generator request | projected and substituted (as before) |
| `diff --config A --config B` | an entry in both whose value, unit, `type` or `typedBy` differs: `~ Arch::Inverter features:maxV: 253 V -> 132 V` (`usages[].changed` in `--json`) |

**Hashes** (`REQ-TRS-VARVAL-008`). The base model hashes the entries as written: a `parameterBindings:` change raises no `W090` and leaves the owner's hash unchanged, in suspect links and in a full-model baseline (only the Configuration's own hash changes). A `frozenScope.config` baseline, an evidence-transfer slice and a machine hash read the projected, substituted entries, so rebinding a parameter in one Configuration drifts that Configuration's baselines and slices and no other's. Editing one alternative changes the owner's base hash and the products where that alternative is active. (A whole-model `frozenScope.config` baseline also contains the Configuration elements themselves, so any Configuration edit drifts it; scope it to a package to freeze only the design.)

**Knockout** screens each alternative on the base model, keyed `Elem.attr[when <condition>]`, and a bound value through its parameter ([knockout](knockout.md#values-that-differ-between-products)).

```yaml
appliesWhen: Features::Wdt                                  # bare
appliesWhen: [Features::Wdt, Features::CortexM]             # list = AND
appliesWhen: "Features::CortexM and Features::Mpu"          # expression
appliesWhen: "(Features::A or Features::B) and not Features::C"
```

An element with no `appliesWhen:` is **always active**. Every operand must resolve to a `FeatureDef` (else `E209`). There is **no `runsIn` field** — a `TestCase` runs in a configuration iff its `appliesWhen:` is satisfied by that configuration's selections.

### Gating a whole subtree — package-level `appliesWhen:`

Put `appliesWhen:` on a **`Package`** (`_index.md`) to condition its entire subtree at once — ideal for enabling/disabling a cohesive variant of requirements + architecture + tests together:

```yaml
# Delivery/_index.md
type: Package
appliesWhen: Features::Payload::Delivery
```

Every element under `Delivery/` inherits that condition. An element's **effective condition** is its own `appliesWhen:` if it has one, else the nearest ancestor package's, else always-active — never a combination. To keep that unambiguous, **at most one** node per path may declare `appliesWhen:`:

- a nested declaration (element or sub-package under a gated package) → **`E228`**;
- `appliesWhen:` on a `FeatureDef`/`Configuration`, on a package whose subtree contains one, or on the model root → **`E228`**;
- a gated package with an empty subtree → **`W026`**.

Because the subtree moves together, references *inside* it never escape; only references from outside into the gated subtree are flagged when the condition is off. Use package-level gating for all-or-nothing subtrees; keep element-level `appliesWhen:` (with the enclosing package **not** gated) when you need a strict subset. `why-active <el> --config <C>` shows when a condition is inherited from a package.

### Quantitative variability — feature parameters

A `FeatureDef` may declare typed `parameters:`; a `Configuration` binds them under `parameterBindings:`:

```yaml
# FeatureDef
parameters:
  - { name: motorKV, type: ScalarValues::Real, range: "900..=1200", isRequired: true }
# Configuration
parameterBindings:
  Features::Motor.motorKV: 1050.0      # canonical reference: <Feature qname>.<param>
```

A **parameter reference** is always the dotted form `Features::Path::Feature.param` — `::` between feature segments, a single `.` before the parameter member. The same form is used in `parameterBindings:` keys, `parameterConstraints` expressions, and `bindTo:` targets. `range:` accepts `"min..max"` and the inclusive `"min..=max"`.

Binding rules (run by `validate`): bind a parameter of an unselected feature (`E203` — a staged Configuration may bind one of a feature a later stage can still select, see "Binding a parameter before its feature" below), bind a fixed parameter (`E204`), out of `range:` (`E205`), not in `enumValues:` (`E206`), unresolved/legacy-`::` path (`E222`); a required, unbound parameter warns (`W017`).

### Parameter placeholders in element text

Instead of restating a parameter value in prose, reference it: `{{Features::Display.sizeInch}}` (the dotted parameter reference; `{{...|unit}}` appends the parameter's `unit:`; the feature may be named by qname or `FEAT-*` id). The base model keeps the placeholder; a projection for a stored `Configuration` (`--config`, `validate --config`, `validate --all-configs`, every report) replaces it with that configuration's `parameterBindings:` value, else the parameter's fixed `value:`, else its `default:`. A placeholder that cannot be resolved is left as written. Values print as written in YAML (`8.0` stays `8.0`). Only feature-shaped references (`::` in the path, or a `FEAT-*` id) count, so template text such as `{{ user.name }}` is untouched, and placeholders inside Markdown code spans and fences (backtick or `~~~`) are literal. Validation and suspect-link checks read the symbolic text, never the substituted one, so changing a binding never makes a link suspect. A baseline frozen with `frozenScope.config` hashes that configuration's substituted text: changing a binding changes the requirement's hash only in the baseline frozen for that configuration (`baseline diff <BL> --current` shows it). `feature <qname>` lists, per parameter, the elements that reference it and the value it takes in each configuration that selects the feature; `links` shows an element's placeholder references and `refs <feature>` its consumers. In the card a parameter with no value in a configuration reads `(unbound)` (`null` in JSON) and one computed from another parameter (`derivedFrom:`/`bindTo:`) reads `(derived)`.

A typed numeric or enumerated frontmatter field can take its value from a parameter as a **whole-value** placeholder (quoted in YAML): `asilLevel: "{{Features::Safety.level}}"`. Capable fields: `failureRate`, `diagnosticCoverage`, `latentDiagnosticCoverage`, `silLevel` (numeric) and `asilLevel`, `calLevel` (enumerated); the value must be exactly one placeholder (no `|unit`, no surrounding text). The base model parses and validates with that field **unset** (so a rule that requires the field sees it missing, and `list`/`show` without `--config` do not show it); a projection onto a stored `Configuration` stores the resolved value, checked against the field (`failureRate` a finite number ≥ 0, the two coverages 0–1, `silLevel` an integer 0–4, `asilLevel` `QM`/`A`–`D`, `calLevel` `CAL1`–`CAL4`; enumerated values are stored upper-case). A value the field does not accept leaves it unset and is `E247` for that configuration; the text rules below (`E240`–`E243`, `W245`, `W246`) apply unchanged, and a field placeholder counts as a consumer of its parameter. Any other field keeps treating the string as an ordinary value.

**Executable scenario steps** (GH #609, `REQ-TRS-PHOLD-004`). In a TestCase with a `subject:`, a placeholder in a step line (`Given`/`When`/`Then`/`And`/`But`/`*`) or an `Examples:` row of a `gherkin` block is read too, although it is inside a fence: under `--config` it takes the value the same placeholder takes in the machine (binding, fixed value, derived value, default), with the machine's unit rule (as written; a unit after it, `When {{Features::Mppt::GlobalScan.scanPeriodS}} s elapses`, or `|unit`). Feature, Scenario and Examples titles are never substituted, so a scenario keeps its title, and its recorded results, in every product. Without `--config` the step keeps the placeholder and errors quoting it, as a machine does; `validate` checks the steps at the values it checks the machines at (defaults, or the bound values with `validate --config`; `W248` names a TestCase whose step reads a parameter with no default), so no `E886` points at the braces. The rules below apply to these placeholders, and `feature <qname>` lists the TestCase as a consumer. A gherkin block of a TestCase with no `subject:` is documentation and stays literal. A step that reads the same parameter as the machine changes with it, so it cannot catch a wrong value ([knockout](knockout.md)): keep a scenario with an independent expected value.

<a id="bound-values"></a>**Bound values** (GH #601, `REQ-TRS-VARVAL-004`). The `value:` and `default:` of a `features:` usage entry, an `Attribute`'s `value:` and an `AttributeDef`'s `default:` may be a whole-value placeholder too (`value: "{{Features::Inverter.limitV}}"`; exactly one placeholder, quoted, no `|unit`; other text stays a string). The base model keeps it; a projection substitutes the binding, else the fixed, derived or default value, typed as a number, Boolean or string, and an entry with no `unit:` takes the parameter's. An entry `unit:` that differs from the parameter's (`SI::` ignored) is `E254`; when the parameter declares no unit, the entry's `unit:` is accepted and gives the value its meaning. The rules below apply with the entry's own `appliesWhen:` (and its enclosing entries') counting for `E242`, and a bound value outside the parameter's `range:`/`enumValues:` is `E247`. A data-type range (`E681`/`E682`), an enumeration literal (`E684`), a reference (`E685`/`W684`) and the number of values (`E686`) are checked on the substituted value, under `--config` ([Definitions and Usages](definitions-and-usages.md)). Plain `validate` checks the data type too (`E681`, `E682`, `E684`, GH #625): at the value the entry takes in each stored Configuration, naming the placeholder, the value and the Configurations that give it — `feature 'channel' of 'Parts::MainRadio' is bound to {{Features::Radio.channel}}, which is 150 in CONF-DEMO-002, outside the range [1, 100] of Types::Channel`. A Configuration where the entry is inactive, the feature is not selected or the parameter has no value checks nothing, nor does a staged one at whose `bindingStage:` the parameter is still open and that does not bind it. `validate --config` names its Configuration the same way, once. The owner is a consumer of the parameter in `feature <F>`, `links` and `refs <F>`.

v1 covers an element's Markdown body and `name`, the typed fields above, bound values and executable scenario steps. Rules: `E240` (placeholder used but no feature model or no configuration), `E241` (unknown feature or parameter), `E242` (the element is active in a configuration that does not select the feature — gate it with `appliesWhen`), `E243`/`W245` (no binding, value or default in a configuration where the element is active; error for approved elements, warning for drafts), `W246` (a parameter bound by the running system gets no initial value from a Configuration that activates the placeholder; see [binding time](#binding-time-and-staged-configuration)). Note: configurations that select the same features but bind different parameters are told apart by the configuration the command resolved last (the lens), not by the selection alone.

**Binding time.** A parameter may declare an optional `bindingTime:` — *when* its value is resolved, from the PLE triad ordered earliest→latest: `compile` (build / codegen) · `load` (deployment / startup) · `runtime` (live). It is orthogonal to `isFixed:`/`value:` (a value fixed in the model, i.e. no variability). Absent = unspecified (opts out of the checks below).

```yaml
parameters:
  - { name: motorKV, type: ScalarValues::Real, range: "900..=1200", bindingTime: load }
```

A `parameterConstraints` expression is evaluated by the same language, so `max(…)`, `ceil(…)` and `if … then … else …` work; an expression that has no truth value although every parameter has one is `E250`, never a silent pass.

Rules: an unrecognised value is `E230` (`validate`); a parameter that binds **earlier** than a `derivedFrom` source or driver (`drives:`, `bindTo:`) it depends on is `E229` (`feature-check`, checked only when both ends declare a `bindingTime:`); binding a `runtime` parameter in a `Configuration` warns `W027` (`validate`), and `W017` is suppressed for an unbound `runtime` parameter.

**Cross-feature constraints.** A package `_index.md` may declare `parameterConstraints:` — numeric couplings evaluated by `feature-check` against every applicable `Configuration`:

```yaml
parameterConstraints:
  - id: PC-AMP-MIN
    expression: "Features::Topology.maxCpus >= 2"        # comparison over dotted refs
    appliesWhen: "Features::Cpu::CortexA and Features::Topology::Amp"   # boolean predicate
    severity: error        # violation -> E221 (or W025 when severity: warning)
```

A violation in a configuration whose `appliesWhen:` holds is `E221` (or `W025` for `severity: warning`), reported by `validate` as well as `feature-check` so `bind` refuses a value that causes it (a constraint still undetermined because parameters are open is allowed); an unresolved parameter path is `E213`; an `appliesWhen:` feature selected in no configuration is `W014`.

### Derived parameters — `derivedFrom: <expression>`

A parameter declared `derivedFrom: "<expression>"` is computed, never bound. The expression is written in the language of `syscribe eval` (`+ - * /`, `ceil`, `floor`, `max`, `min`, `if … then … else …`, and calculations — see `docs/cli/index.md`, *Constraint checking*) and reads other parameters by their dotted reference, so a partition table is stated once:

```yaml
parameters:
  - { name: slotMiB,  type: ScalarValues::Integer, default: 1000, buildVar: SLOT_MIB }
  - { name: superMiB, type: ScalarValues::Integer, derivedFrom: "Features::Disk.slotMiB * 2", range: "0..4096", buildVar: SUPER_MIB }
  - { name: halfMiB,  type: ScalarValues::Integer, derivedFrom: "slotMiB / 2" }
```

A bare name (`slotMiB` above) is a parameter of the same feature (§9.7). It is computed per Configuration exactly like the dotted form, by every command that reads a derived value, and `residual` follows it to the open parameter it depends on. A bare name that is not a parameter of the feature is read as a calculation or an enumeration literal.

The value is computed from the Configuration's effective values (its binding, else the fixed `value:`, else a derived value, else the `default:`) and then used wherever a bound value is: `show` and `configure` print it with source `derived`, `build-config` exports it through its `buildVar` (a derived value that cannot be computed is an error, not an omission), `parameterConstraints` and `{{Features::Disk.superMiB}}` placeholders read it, and `range:` checks it. Binding a derived parameter in a Configuration is `E204`. `E207` is a cycle among the parameters of one feature, `E248` an expression that does not parse or fails for a Configuration whose inputs all have values (a circular reference across features, a dimension or domain error), and `E249` a derived value outside `range:` or not a whole number for an `Integer` parameter. A parameter whose inputs are still open is simply not derivable yet and raises nothing.

### Levels of variability — `drives:` { #levels-of-variability }

A catalogue often has levels: system features (a vehicle `Range`) above component features (a
battery `Pack`). Every link between the levels points **from the user to the used**
(`ADR-SYS-HPLE-002`): the system feature names the component feature it needs, and the system
parameter names the component parameters that take its value. A component package names nothing
above it, so it can be reused under another system unchanged.

<!-- syscribe-example: path="Features/Range/Long.md" -->
```yaml
# Features/Range/Long.md — the system level
type: FeatureDef
id: FEAT-RANGE-LONG
name: Long
requires: [FEAT-PACK]                          # the component feature this one needs
parameters:
  - name: capacityKwh
    type: ScalarValues::Real
    range: "40..=120"
    drives: [Features::Battery::Pack.capacityKwh]  # the parameters that take this value
```

<!-- syscribe-example: path="Features/Battery/Pack.md" -->
```yaml
# Features/Battery/Pack.md — the component level, unaware of Range
type: FeatureDef
id: FEAT-PACK
name: Pack
parameters:
  - { name: capacityKwh, type: ScalarValues::Real, range: "40..=100" }
```

A driven parameter takes the driver's value after its own binding and fixed `value:`, before its
`default:`. Its own `range:` narrows the value: a driver value outside it is `E202`
(`feature-check`), and `E229` checks that the driven parameter is not bound earlier than its
driver. `show`, `configure` and `params export` give the source as `drives <driver>`. An entry is the
dotted `<FeatureDef>.<param>` of the same model (qualified name or `FEAT-*` id): `E256` is a
malformed or unresolved one — a lower tier consolidated through `subConfigurations:` is bound with
`parameterBindings:`, not driven — and `E257` a parameter with two drivers, a fixed or derived
driven parameter, a parameter that drives itself, or a cycle.

The older `bindTo:` on the driven parameter states the same edge pointing upwards. It still works
and is `W256`, which names the `drives:` entry to write; a `bindTo:` and a `drives:` stating the same
edge count once. `contributesTo:` (a component feature naming its system feature) and `satisfies:` on a
Configuration are retired: both are `W047`, and E210/E211/E214/W013 are never raised. One
Configuration selects the features of every level; `featureModel:` stays required and names the
catalogue root, but does not scope validity.

### Configuration inheritance — `derivedFrom:`

A `Configuration` may extend **one** base `Configuration` of the same model (by `CONF-*` id or qname) and declare only what it adds or changes: it **inherits** the base's decisions. Two forms, named after *staged configuration by specialization* (Czarnecki, Helsen and Eisenecker 2005) and the configuration-file practice of Kconfig fragments (`ADR-SYS-CFGVAL-003`, GH #626):

- **Specialization** — a staged chain (`bindingStage:`, below). Every decision a staged ancestor takes is closed for every descendant, staged or not: changing it is `E754`, and a later stage may only narrow (`E755`, `E756`). Each step only removes choices, so the chain narrows the product step by step.
- **Inheritance with override** — an unstaged base. A child may change an inherited decision (switch a feature the base selected to `false`, rebind a parameter), which a specialization never does. Such an *override* is allowed only where the child declares it in `overrides:`.

It is **not** *multilevel configuration*, where each level configures a different feature model; the nearest syscribe construct to that is `subConfigurations:` (§5), where each tier selects from its own feature model. See [Terminology](#terminology).

```yaml
# Configurations/CONF-UAV-HVY-LR-001.md
type: Configuration
id: CONF-UAV-HVY-LR-001
name: "Heavy-lift UAV — extended-range variant"
status: draft
featureModel: Features
derivedFrom: CONF-UAV-HVY-001          # the base must be approved or released (E215)
features:
  Features::Payload::Multispectral: true          # the base selected it false: an override
parameterBindings:
  Features::Communication::LongRange.frequencyBandGHz: 2.4   # the base bound 5.8: an override
overrides:                             # the inherited decisions this Configuration changes
  - Features::Payload::Multispectral
  - Features::Communication::LongRange.frequencyBandGHz
```

The child's **effective** selection is the base's effective selection overlaid by its own `features:` entries (chains compose); it keeps every binding it declares plus the base's other bindings — except those of a feature its effective selection deselects, directly or through the feature tree (switching off the only selected child of a parent takes the parent's mandatory members, and the base's bindings of them, along; no `E203`). A binding the child writes itself for a deselected feature stays `E203`. Nothing else (`status`, `overrides:`, `subConfigurations:`, `buildOverrides:` …) is inherited. Every command — `--config` projection, `matrix`, `configure`, `validate --config`/`--all-configs`, `feature-check`, `build-config`, and `subConfigurations:` consolidation — uses the effective selection; `show` marks inherited entries `(inherited)` and overrides `(overrides CONF-X: <was>)` (`configure --json`: `source.kind` `override` with `from` and `was`), and the language server's rename check sees it too (renaming a base's id is not refused over an inheriting child). The file itself is never rewritten.

**Overrides.** An own entry is an override when the nearest ancestor that *authors* the same key gave it a different value (numbers compared by value). Restating the inherited value is silent. Setting a feature the base only implied (an unnamed parent of a selected feature, a mandatory member) or left undecided is not an override: implied entries are re-derived per Configuration, never inherited, so contradicting one is the child's own `E244`/`E216`. An undeclared override is `W234` for every status — gate it with `--deny W234` to forbid overrides altogether, as pure::variants and Gears do for selections; `W235` is an `overrides:` entry that overrides nothing (no own entry, the same value, no ancestor naming the key, or no `derivedFrom:`); `E245` a malformed list or an entry naming no feature or parameter. A grandchild that changes what its parent overrode overrides the parent (the nearest author). `overrides:` never reopens a staged ancestor's decision (`E754`), and nothing of this crosses `subConfigurations:`. To change an inherited value and declare it in one step, use `syscribe -m <root> bind <child> <feature | feature.param> <value> --override` (without `--override`, `bind` writes the value and lists the new `W234`), or `set <child> overrides.add <key>` after the edit. A generator sees an override as `source: override` with `overrides: {from, was}` (`generator-request` 2.0); the browser configurator (`/features`, *Start from* a derived Configuration) lists the inherited and overridden entries, and `export-html` marks them in a Configuration's *Configuration entries* table.

Checks (`validate`): unresolved base `E234`, base not a `Configuration` `E235`, inheritance cycle `E236`, more than one base `E237` (a child with any of these inherits nothing), base not `approved`/`released` `E215`; overrides `W234`, `W235`, `E245`. A Configuration's `derivedFrom:` is not a requirement derivation, so it never raises `E105`. A lower-tier product line in a peer repo is consolidated with `subConfigurations:` (§5), not inherited.

---

## 3. Analysis

### The coverage matrix

```bash
syscribe -m model/ matrix            # Requirement × Configuration grid
syscribe -m model/ matrix --json --tag safety
```

Rows are requirements, columns are `Configuration` elements; cells are **covered** (`✓`), **gap** (`✗`), or **N/A** (`—`, requirement not active in that variant). `W015` turns a per-configuration gap into a gateable finding.

### Configuration validity — every product against the feature model

`validate` checks every `Configuration` (a bill-of-features) against the constraints of the feature model, on its effective selection (inherited, own and derived abstract values, closed under the feature tree — *Effective selection* below), by direct evaluation with no solver (`ADR-SYS-CFGVAL-001`, `ADR-SYS-CFGVAL-002`). `feature-check` reports the same findings.

| Code | The Configuration… |
|---|---|
| `E216` | sets a mandatory feature to `false` (own or inherited) while selecting its parent, or sets a mandatory top-level feature to `false`; an unnamed mandatory feature follows its parent and is not reported |
| `E217` | selects an `alternative` group with a number of selected children outside its cardinality (default exactly one) |
| `E218` | selects an `or` group with a number of selected children outside its cardinality (default `1..*`) |
| `E244` | selects a feature but sets its parent to `false` (a parent it does not name is implied by the selected child) |
| `E219` / `E220` | selects a feature whose `requires:` target it does not select / whose `excludes:` target it also selects |

`cardinality:` is a multiplicity: `"2..*"`, `"1..2"`, or an exact `"2"` meaning exactly two.

#### Effective selection — name your choices, the tree does the rest

A Configuration names only its choices (`ADR-SYS-CFGVAL-002`, spec §9.8 *Effective selection*). Every command — projection (`--config`, `why-active`, `list`, …), `matrix`, `build-config`, `show`, `configure`, `params export`, the parameter rules and these validity checks — reads one **effective selection**: the explicit entries (own, inherited through `derivedFrom:`, derived abstract values) closed under the feature tree:

- an unnamed **ancestor** of a selected feature is selected (`Nav::Gps: true` selects `Nav`);
- an unnamed **mandatory** member takes its parent's state (selected, deselected, or open with an open parent), and an unnamed mandatory top-level feature is selected;
- an explicit `true`/`false` is never changed; naming what the tree implies anyway is allowed and silent.

`show <C>` marks those features `(implied by <child>)` or `(mandatory)` (`featureSelections` in `--json`), `configure` lists each selection's source, and `matrix --features` shows them as `(✓)`. There is no `defaultValue:` on a feature (`W047`): use `mandatory: true`, an entry in each Configuration, or a shared `derivedFrom:` base. Making a feature mandatory changes every product that selects its parent — review it as a feature-model change.

A feature the effective selection does not name is **not selected** — except where the Configuration leaves it **open**:

- a `draft` Configuration leaves open every feature it does not name, so a half-written product is reported only for what is already wrong (an explicit `false` on a mandatory feature, two alternatives selected, too many children of a group);
- a staged Configuration (`bindingStage:`, see *Binding time and staged configuration*) leaves open the features a later stage may still decide.

An inherited violation is reported on every Configuration that inherits it, naming the ancestor: `(inherited from CONF-BASE)`. `validate --config <C>` reports `C`'s findings and `validate --all-configs` counts them in `C`'s row — and only `C`'s: the findings of another Configuration, even one that selects the same features, are never reported in `C`'s lens or row (GH #630). A Configuration `C` consolidates through `subConfigurations:` is judged over the whole model, not the lens: an error on it is `C`'s `E518`, counted once in `C`'s row, and it is never a dangling `E516` (GH #633). `build-config --config <C>` likewise refuses only on an error of the feature model, of `C` or of a Configuration `C` consolidates (GH #631). A `Configuration` with no selection (`W016`) gets none of them. They do not block a guarded write (switching an alternative takes two edits); the write's delta lists them.

```bash
syscribe -m model/ validate --all-configs     # every product: a row each, exit 1 on any finding
syscribe -m model/ configure CONF-X           # what the selection forces, forbids and leaves free
```

### `feature-check` — holistic feature-model validation

Run separately from `validate` (it does not run on every `validate`):

```bash
syscribe -m model/ feature-check
```

| Rule | Meaning |
|---|---|
| `E212` | `requires`/`excludes` target is not a `FeatureDef` |
| `E216`–`E220`, `E244` | configuration validity, as `validate` reports it (above) |
| `W011` / `W012` | `groupKind: optional` feature selected in no `Configuration` / `groupKind: optional` feature (not `mandatory: true`) selected in every `Configuration` |
| `E207` | circular `derivedFrom:` among a feature's parameters |
| `E202` | a driven value (`drives:`, or a deprecated `bindTo:`) is outside the driven parameter's `range:` |
| `E229` | a parameter's `bindingTime:` is earlier than a `derivedFrom` source or driver it depends on |
| `E213` / `W014` | `parameterConstraints` unresolved path / `appliesWhen` feature used in no config |
| `E221` / `W025` | `parameterConstraints` expression evaluates false for an applicable `Configuration` (`W025` when `severity: warning`) |
| `W024` | **orphan feature** — referenced by no `appliesWhen:` and selected by no `Configuration` (gates nothing, ships in nothing); gate with `--deny W024` |

### `feature-check --deep` — SAT-backed whole-space analysis

Encodes the Boolean feature layer and reasons over **all** valid configurations (deterministic, pure-Rust [batsat], comfortably ~500 features; see [`ADR-FM-002`](https://github.com/sjames/syscribe/tree/main/qual/ADRs) in the tool-qualification model under `qual/`):

| Result | Code |
|---|---|
| **void** model (no valid configuration) | `E223` (with a minimal conflict explanation + diagnoses) |
| **dead feature** (selectable in no configuration) | `E224` |
| **core feature** (in every configuration) | reported |
| **false-optional** (forced whenever its parent is) | `W018` |
| **invalid `Configuration`** (full group/cardinality semantics; the finding only where `E216`/`E217`/`E218`/`E244` do not already report it, the list in `--json` complete) | `E225` |
| **dead element** (`appliesWhen` unsatisfiable) | `W021` |
| **aggregate coverage** (active in some config, covered in none) | `W022` |

Companion commands:

```bash
syscribe -m model/ feature-check --count        # number of valid configurations
syscribe -m model/ feature-check --enumerate    # list them
syscribe -m model/ feature-check --deep --prove <dir>   # DIMACS CNF of each UNSAT finding
syscribe -m model/ configure <Configuration>    # partial selection → forced/free features
```

### `sample` — which feature interactions no product contains

Most defects in a product line come from a few features interacting, and the authored Configurations usually contain only some of the valid combinations. `sample` measures it and closes the gap (`ADR-SYS-SAMPLE-001`):

```bash
syscribe -m model/ sample                     # pairs (t = 2): covered by the authored Configurations, uncovered, and proposals
syscribe -m model/ sample --t 3 --json        # triples, machine-readable
syscribe -m model/ sample --write Configurations/Sampled   # write the proposals as draft CONF-SAMPLE-* Configurations
syscribe -m model/ sample --base CONF-X       # decide only what CONF-X (staged or consolidating) leaves open
```

- **Universe** — the concrete features that are selected in some valid product and not in another; core, dead, abstract and `retired` features are left out. A tuple counts only when some valid product contains it.
- **Authored coverage** — every complete, non-`retired` Configuration that is a valid product counts, drafts included; each one skipped is listed with the reason.
- **Proposals** — valid products, generated one at a time, each covering tuples nothing else covers; together they complete the coverage. The same seed (`--seed`, default 0) gives the same output. A proposal binds a required parameter with no default to a bound of its range, or a value that satisfies `parameterConstraints:`; one that no value fixes is dropped and listed.
- **`newSlices`** — per proposal, how many TestCases its product would actually verify differently from every authored one. `0` means the new interactions are observed by no test.
- **Writing** — `--write` goes through the guarded write: draft files, tagged `sampled`, the command and seed in the body. Review them and approve the ones to keep. A second run proposes nothing.

To make CI report the gap, set `interaction_coverage = 2` under `[variability]` in `.syscribe.toml`: `validate` then warns `W255` while the non-draft Configurations leave valid pairs uncovered (`--deny W255` to fail the build). Drafts written by `sample --write` do not satisfy it until they are approved.

### Discoverability

Four read-only commands answer "what can vary, what does each feature gate, and why is this element in this product?"

```bash
syscribe -m model/ features                              # the feature model as a tree
syscribe -m model/ feature Features::Payload::Delivery   # one feature's card
syscribe -m model/ matrix --features                     # Feature × Configuration grid (the product map)
syscribe -m model/ list PartDef --feature Features::DualFlightController   # elements a feature gates
syscribe -m model/ why-active <element> --config CONF-X  # is this element active here, and why?
```

- **`features`** — the feature tree: each node's `groupKind`, `requires`/`excludes`, parameters, and a *selected in N/M configs* rollup.
- **`feature <qname>`** — one feature's card: its doc, group, constraints, parameters, the configurations that select it, and every element it **gates** (whose `appliesWhen:` names it).
- **`matrix --features`** — which feature ships in which product.
- **`list <type> --feature <F>`** — the elements gated by `F` (orthogonal to `--tag` and `--config`).
- **`why-active <element> --config <C>`** — prints the element's `appliesWhen:`, the config's relevant selections, and a `Verdict:` of `active` / `inactive` / `always active`.

---

### Binding time and staged configuration

Not every choice is made at the same moment in a product's life. A feature's selection or a parameter's value can be fixed at build time (`compile`), at deployment (`load`), or by the running system (`runtime`) — or anywhere in a range of those. Declare when with a **binding window**, and configure in **stages** (`ADR-SYS-BT-001`, spec §9.7–§9.8). Everything here is opt-in: a model that declares no windows and no `bindingStage:` behaves exactly as it did.

```yaml
# FeatureDef — the window: earliest and latest stage the value may be bound
parameters:
  - { name: motorKV, type: ScalarValues::Real, range: "900..1200", isRequired: true,
      bindingTime: compile, latestBindingTime: load }
  - { name: rateHz, type: ScalarValues::Real, range: "1..50", default: 10, fallback: 5,
      bindingTime: runtime, consumedBy: src/telemetry.c }
# Configuration — the stage it binds at; derive later stages from earlier ones
bindingStage: load
derivedFrom: CONF-UAV-BUILD-001
parameterNarrowing: { Features::Propulsion.motorKV: "950..1100" }   # shrink what is still open
```

- **Stages** are `compile < load < runtime`, refinable per project (`[bindingTimes]` in `.syscribe.toml`; list them with `binding-times`). A window is checked (`E230`, `E750`), a dependent may not close before what it depends on opens (`E229`), and a staged Configuration may bind only what its stage can (`E752`), not earlier than its base (`E753`), and only narrow (`E755`, `E756`); no descendant, staged or not, may rebind what a staged ancestor closed (`E754`).
- **What is left.** `residual --config CONF-X` lists the features and parameters still open, grouped by the stage each can next be bound at and that stage's binder, with the three-valued state of each `parameterConstraints:` entry (a constraint the bound values already break is `E221`/`W025` now, whatever the open parameters become). `configure CONF-X --stage load` restricts the forced/free report to what that stage can decide. `feature-check --deep` reports the Configuration that closed the last valid completion (`E758`). `validate` checks a staged Configuration's selection three-valued: a feature still open at its stage is unknown, so only what no later stage can repair is reported (`E216`–`E220`, `E244`; *Configuration validity* above).
- **Where a value came from.** `show` and `configure` give every effective value its source (own, inherited from a named ancestor, `drives <driver>`, derived, fixed, default) and the stage it was bound at.
- **Entries take their binding time from what they depend on** (GH #612, `ADR-SYS-BT-002`). A `features:` usage entry, an inline connection, an `Attribute` or an `AttributeDef` has no `bindingTime:` of its own (one written on an entry is `W047`). Its value is decided when the feature parameter it is bound to is, its presence when the PLE features in its `appliesWhen:` gate are. `show <Elem>` follows a bound value with its parameter's window and a gating PLE feature with its window (`{{Features::Propulsion.maxCurrentA}} A [load..runtime]`, `Features::Telemetry [load..runtime]`); `show <Elem> --config CONF-X` marks only what is still open at that stage — `40 A (default; open, load..runtime)` at the `compile` Configuration, `20 Hz (initial; open at runtime)` at the `runtime` one, `(undecided)` for a gate whose feature no stage has decided yet. `show --json --config` and MCP `get_element` with `config` carry each entry's derived `binding` (`open`, `presence`, the value's `source`/`stage`, `dependsOn` with windows); `refs Elem.attr` prints the window and, with `--config`, the mark; `feature <F>` lists consumers per entry; the generator request adds `consumedByEntries` per parameter and `gates` per feature.
- **Placeholders at a stage.** A placeholder (in an entry, a body, a field, a machine or a step) whose parameter is still open at a staged Configuration's stage is open, not unbound: no `E243`/`W245` there (as `W017`). A parameter whose window closed without a value still is. `E242` says *undecided* when a later stage can still deselect the feature, naming the stage and window. `W246` warns only where only the running system can still give the value and the Configuration gives no initial value (a `runtime`-stage Configuration that binds it silences it).
- **Projecting at a stage.** `appliesWhen:` is evaluated three-valued: an element whose condition depends on a feature still open at the Configuration's stage is **retained** and marked variant-retained (`I750`, listed by `validate --config` and `residual`), not dropped; a test that applies only where a retained requirement is absent is `W752`. `matrix --stage S` shows the grid as it can be known at stage `S` (`?` where a feature is still undecided).
- **Safety.** Late-bound (`load`/`runtime`) variability that reaches an ASIL/SIL/CAL requirement through its `appliesWhen:` or a `{{…}}` placeholder is `W753` unless a verifying `TestCase` lists it in `coversVariability:` (gate with `--deny W753`).
- **The file the system reads.** `params export --config CONF-X` generates a deterministic YAML values file (and, with `--schema`, a JSON Schema) for the late-bound parameters; `params check` validates one. A feature no stage has decided yet is written `false  # undecided` and its parameters are in the file, because the system can still select it. See `examples/staged-configuration`.
- **A values file is a product.** `params check` also judges the file's toggles and values together with what the Configuration has closed (`REQ-TRS-BT-040`), with the same evaluation `validate` uses and the one effective selection: a broken parent, mandatory, group-cardinality, `requires:` or `excludes:` rule is `E763` (the message names the features and the code `validate` would give, `E216`–`E220`/`E244`); a broken `parameterConstraints:` entry is `E764`, or `W755` for `severity: warning` (gate with `--deny W755`), with derived parameters computed from the file's values. The file is the only source of the parameters it carries, so an entry that reads one the file leaves unset or `null` is *undetermined* and listed, not failed. A toggle written `false  # undecided` is unknown, not a decision: a feature rule over it is `E763` only when it is broken whatever the undecided toggles become, and one some of their values break is listed as undetermined (`--json`: `undeterminedRules[]`), as is a `parameterConstraints:` entry that applies only with an undecided feature — so a staged export of a valid Configuration passes. A plain `false` (or `true`) is a decision, and so is every toggle of a JSON or flow-style file, which cannot carry the comment.
- **What the running system must enforce.** A flat flag file cannot say `requires`, `excludes` or a range. For a staged Configuration, `residual` lists each constraint its open choices can break (`REQ-TRS-BT-041`): a feature rule (parent, group cardinality, `requires:`, `excludes:`; a mandatory member follows its parent, so the mandatory rule cannot break and is not listed) that some values of the open features break — found by the SAT solver, with one example combination — and a `parameterConstraints:` entry that values inside the effective ranges of its open parameters break (interval evaluation proves the safe ones; the first range corner that breaks it is the example). An entry neither proved safe nor broken at a corner is `unknown`, never safe. A rule the closed choices already guarantee is not listed. `residual --json` carries the list as `breakable[]`. With `[variability] residual_constraints = true` in `.syscribe.toml`, `validate` warns `W756` for each staged, non-draft Configuration that has one (gate with `--deny W756`; a malformed `[variability]` entry is `W757`).
- **Binding a parameter before its feature.** A feature is `undecided` when no Configuration of the chain names it, it is a real choice and its window reaches a later stage (or `runtime` at `runtime`). A staged Configuration may bind a parameter of an undecided feature inside the parameter's own window — the binding time of a parameter is independent of its feature's — and the value is checked, inherited and closed like any other; a later Configuration that deselects the feature drops it without an error. Binding one of a deselected feature stays `E203` (GH #592, `REQ-TRS-GENVAR-005`).
- **The stage a realisation accepts a decision** (GH #616, `ADR-SYS-BT-003`, spec §9.10a *Realisation stage*). A window says when the product line allows a decision; the code that uses it says when it can still take one. State that on the design element as `realisedAt: <stage>` — `compile` for an `#ifdef`, `load` for a value read from a parameter file at boot, `runtime` for one read while running (never a conflict). A `Part` takes the stage of its `typedBy:` definition, then of its `supertype:` chain. A build variable (`buildExports:`, `buildVar:`) is realised at the **build stage**, `[variability] build_stage` (default `compile`). What it consumes: the features of its gate and its entries' gates, the parameters of its `{{…}}` placeholders (through `drives:`/`bindTo:` to the driver, through `derivedFrom:` to the inputs), and the parameters whose `consumedBy:` names it or a path its `implementedBy:` covers. A consumer realised earlier than the window of something it needs in every product opens is `E765`; a window that reaches past it is `W758` (draft-suppressed, `--deny W758`); a staged Configuration that leaves such an item undecided at the consumer's stage is `E766`, on the earliest Configuration of the chain, not waivable. `show <Elem>` lists the stage and what it consumes (`--config CONF-X` marks a `late` item), `feature <F>` lists the consumers with their stage, and the generator request carries `latestAccepted` per feature and parameter.
- **Build variables at a stage.** `build-config --config CONF-X` on a staged Configuration writes only what is decided at its stage: an undecided feature is not written as deselected and an open parameter's default is not written as its value. Those variables are named on standard error and left out (exit 0); `--allow-open` writes each after a comment marked `open`, with the default as a provisional value when there is one (JSON: an `"open"` list). A build variable on an item the build cannot have decided is refused (`E765`/`E766`). `examples/staged-configuration` sets `build_stage = "load"`: `MOTOR_KV` is open at the `compile` Configuration and written by the `load` one.
- **Platform configuration files.** A generator plugin receives the same resolved contract — every feature's `state` and `open` flag, every parameter's value — as `variability`, and writes the file in the platform's own format: see [Generators §9](generators.md#9-configuration-files-for-late-bound-variability) and `examples/generators/aconfig/` (Android aconfig).

## 4. Projection — the `--config` lens

A `PlanningItem` describes the project, not one product: under `--config` its `parent:`, `achieves:` and `blockedBy:` references to an element that exists but is gated out of the Configuration are not `E710`/`E714`/`E720` (a reference that exists nowhere still is). One planning item can therefore span requirements gated on different features.

The repository is the 150% superset; `--config` projects it onto one variant and runs the command over only the **active** elements. The argument is a stored `Configuration` (id/qname) or an ad-hoc feature set (`'Features::A,Features::B'`).

```bash
syscribe -m model/ list Requirement --config CONF-UAV-MAPPING-001
syscribe -m model/ export --config 'Features::Propulsion::Hex,Features::Payload::Delivery' --json
syscribe -m model/ validate --config CONF-UAV-DELIVERY-001    # certify THIS product
syscribe -m model/ validate --all-configs                     # CI gate over every product
syscribe -m model/ diff --config CONF-UAV-SURVEY-001 \
                        --config CONF-UAV-DELIVERY-001         # what differs between products
syscribe -m model/ trace REQ-UAV-NAV-001 --config CONF-UAV-SURVEY-001  # this product's trace slice
```

The single-element queries `trace`, `why`, `who-verifies`, `refs` and `links` honour the lens too: satisfiers, verifiers and inbound references inactive in the variant are omitted. If the element you ask about is itself inactive in the configuration, the command exits `1` with `'<key>' is not active in configuration '<C>'` instead of answering — use `why-active <key> --config <C>` to see why.

> The bundled `model/` is a runnable UAV product line — every command on this page works against it. See the [worked example](index.md#worked-example-the-uav-product-line) for its shape.

`validate --config` re-runs the full validation in the lens (coverage, §12 traceability, safety) **and** flags **escaping references** — an active element pointing at one inactive in the variant:

- **structural** escape (`typedBy`/`supertype`/`subsets`/connection/allocation) → `E226` (error — the variant is broken);
- **traceability** escape (`verifies`/`satisfies`/`derivedFrom`/`breakdownAdr`) → `W019` (warning).

`feature-check --deep` proves the same can't happen in **any** valid configuration: for each reference edge it checks `appliesWhen(X) ⇒ appliesWhen(Y)` via SAT and reports a violable structural edge as `E227` (with a witness selection), a traceability edge as `W020`.

### In the editor — `syscribe.configuration`

The language server (`syscribe lsp`, GH #383) applies the same lens while you edit. Set `syscribe.configuration` to a Configuration id (in VS Code, the setting of that name; for another editor, the `configuration` initialization option or a `workspace/didChangeConfiguration` with `{"syscribe": {"configuration": "CONF-…"}}`); empty is the 150% model. Changing it takes effect at once, without restarting the server:

- diagnostics are the findings of `validate --config`, escaping references included, also for unsaved edits;
- a file whose element is not active in that product is greyed, with a single hint, `not active in CONF-X: appliesWhen: …`, instead of findings;
- hover says whether the element is active and why (`why-active`); the lens reads `active in N of M configurations · not active in CONF-X`;
- the command `syscribe.validateAllConfigurations` runs `validate --all-configs` and returns its rows and summary line.

See `syscribe help lsp`.

---

## 5. Hierarchical composition — `subConfigurations:` { #hierarchical-composition }

`ADR-SYS-HPLE-001`. A `Configuration` can consolidate one or more other, already-configured `Configuration`s into its own — a product-line-of-product-lines: an OEM vehicle line built by picking one already-configured variant from each of several independently-developed, independently-versioned lower-tier lines (a battery-pack line, an infotainment line), each maintained by a different team or supplier, typically in its own repo (see the [Multi-Repository guide](multi-repo.md) for `[repos]`). "Tier" isn't a declared schema concept — it falls out structurally from whether a repo happens to import others.

```yaml
# vehicle/model/Configurations/CONF-VEHICLE-001.md
type: Configuration
id: CONF-VEHICLE-001
name: "Vehicle line — US assembly"
status: draft
featureModel: Features
features: { Features: true }
subConfigurations: CONF-BATTERY-PACK-001   # a Configuration in [repos.battery_pack], or local
parameterBindings:
  Features::Cell.manufacturingSiteCode: US  # reaches two tiers down, straight past battery-pack
```

Each `subConfigurations:` entry resolves like any other cross-reference — local first, then each loaded repo in declaration order, by peer-native qname, global stable id, or `repoImports:` mount path — and must name a real `Configuration` (`E517` otherwise) that is itself internally valid: SAT-satisfiable and error-free (`E516` dangling, `E518` not internally valid; for a peer entry this genuinely loads and validates that repo's model, not just an existence check).

**`parameterBindings:` reaches transitively.** The same field used within one model (§2 above) resolves against any `FeatureDef` reachable through `subConfigurations:`, at any depth, using the parameter's ordinary, already-mounted qname — the peer-native qname or a `repoImports:` mount path (`<package>::<as>::X`, see the [Multi-Repository guide §7](multi-repo.md)) — no new addressing syntax. Its usual checks (`E204`/`E205`/`E206`/`E222`/`W027`) apply unchanged whether the target is local or transitively resolved.

**Cross-tier binding legality.** A transitively-resolved binding must target a parameter that's genuinely open: selected by the tier that owns it (`E519` — the cross-tier form of `E203`, which stays scoped to a `Configuration`'s own local selection) and not already closed by a nearer tier on the path (`E523` — a parameter may be closed by exactly one tier along the chain, never twice).

**Open-parameter completeness.** A selected, required, no-`default:` parameter left unbound anywhere in the consolidated subtree is `W513` — opt-in, silent by default, `--deny`-gateable, following the same posture as `W510`/`W023`/`W090`. It's **never** a hard error just because one tier's own isolated `validate` run still finds it open: an intermediate tier can't know whether it's the actual top of the hierarchy or will itself be consolidated further by something it's never seen. Only whichever repo is actually the point of final assembly can decide, via its own CI's `--deny W513`.

**Zero upward awareness.** A lower tier requires no authoring change, field, or foreknowledge to be consolidated — a descendant parameter that needs an external value just declares `isRequired: true`, no `default:`, exactly as it would in an ordinary single-model `Configuration`. `drives:` stays within one model and never crosses a `subConfigurations:` boundary.

**Cross-tier constraints** (`ADR-SYS-HPLE-002`, `REQ-TRS-HPLE-006`). The upper tier may constrain the lower one, never the reverse. An upper `FeatureDef`'s `requires:`/`excludes:` — or a `crossTreeConstraints:` entry — may name a `FeatureDef` of a lower tier consolidated through `subConfigurations:`, by its peer qualified name, `FEAT-*` id, or `repoImports:` mount path:

<!-- syscribe-example: skip reason="names a FeatureDef of a [repos] peer, which a scratch model does not have" -->
```yaml
# vehicle: Features/Range/Long.md
type: FeatureDef
id: FEAT-RANGE-LONG
name: Long
requires: [FEAT-PACK-NMC]      # a FeatureDef of [repos.battery]
```

It is not `E212`, and it is judged against the effective selections of the consolidated subtree, every tier reached through `subConfigurations:` from the Configuration: `requires:` is met when **any** consolidated Configuration selects the target, else `E219` (naming the Configurations judged, or saying it consolidates none); `excludes:` is violated when **any** selects it, `E220`. `feature-check --deep` takes the consolidated selections as fixed facts, so its `E225` also reports a cross-tier violation; the lower feature trees are not explored. Only the consolidating repository reports: the lower tier's own `validate` is unchanged.

**The lower tier's interface — `exports:`.** A lower tier may declare what an upper tier may name, on its catalogue `Package` (or `LibraryPackage`) `_index.md`:

<!-- syscribe-example: skip reason="a lower-tier package fragment: its entries name features of the battery repo" -->
```yaml
# battery: Features/_index.md
type: Package
name: Features
exports: [FEAT-PACK-NMC, FEAT-PACK-LFP, Features::Pack.capacityKwh]
```

Features (qualified name or `FEAT-*` id) and parameters (dotted `<FeatureDef>.<param>`) are exported separately; the nearest enclosing package that declares `exports:` governs. An upper tier's constraint naming an unexported feature, or a `parameterBindings:` key binding an unexported parameter, is `E524`, whose message lists the exports. A malformed entry, one that resolves to nothing, or one outside the package's subtree is `E525`, raised in the lower tier itself; `exports:` on any other type is `W048`. With no `exports:` everything is visible. `exports:` does not apply to `drives:`, to references within one model, or to `subConfigurations:` entries.

See `examples/hple-multitier/` for a complete 3-tier worked example (vehicle ← battery-pack ← battery-cell), including the fully-closed and deliberately-incomplete (`W513`-demonstrating) cases.

### Feature lifecycle — deprecating and retiring a feature (ADR-SYS-FEATLIFE-001)

A feature is withdrawn in steps, never by deleting it while products still select it. A `FeatureDef` (or a `featureTree:` entry) takes an optional `status:`:

| `status:` | Meaning | What `validate` says |
|---|---|---|
| `proposed` | under review, not yet for released products | `W237` when an `approved` or `released` Configuration selects it |
| `active` (default, also when absent) | in use | — |
| `deprecated` | still valid, being phased out; name its successor in `replacedBy:` | `W236` when a `review`, `approved` or `released` Configuration selects it, naming the replacement |
| `retired` | in no product | `E246` when any Configuration that is not itself `retired` selects it; `W241` for what it makes dead |

```yaml
# Features/_index.md
type: FeatureModel
name: Features
featureTree:
  - name: Sensors
    groupKind: or
  - name: Sensors.Lidar
    status: deprecated
    replacedBy: [Sensors.Radar]   # a FeatureDef, not retired, not itself (E258); only on deprecated/retired
  - name: Sensors.Radar
```

The status is the feature's own: children do not inherit it, so retiring a group leaves its members `active` and `validate` raises `W241` on each (a member below a retired feature is in no product) until they are retired too or moved. The checks read each Configuration's **effective** selection, so a Configuration that selects a child of a retired feature selects the retired feature by implication and gets `E246` saying so. Every analysis — `feature-check --deep`, `--count`, `--enumerate`, `configure` and the browser configurator — treats a retired feature as deselected: it is never `E224` (it is dead by decision), a feature or element dead only because of it is `W241` instead of `E224`/`W021`, and `W011`/`W024` skip it. `features` marks it (`[deprecated → Radar]`), `feature`/`show` list the products that still select it grouped by their status, and the generator request carries `lifecycle` for a feature that is not active (absent for an active one, so the `contractHash` of a model without lifecycle is unchanged). Change it with `set FEAT-X status=deprecated`, `set FEAT-X replacedBy.add FEAT-Y`, or the browser editor's **Status** control. A lifecycle change is not a change to the feature: `status:` and `replacedBy:` are outside a feature's suspect-link projection for every value, so deprecating or retiring it raises no `W090` on the links to it (a changed `requires:`, parameter or body still does).

ISO/IEC 26580 and 26550 define no lifecycle for a feature; pure::variants and FeatureIDE leave it to user attributes, which the tool does not check against the products. Syscribe makes it a checked field so the migration of the products is visible and gateable (`--deny W236`).

## Terminology { #terminology }

Syscribe's product-line words, and what ISO/IEC 26580:2021 (*feature-based product line engineering*) and the common PLE tools call the same thing. A term in the ISO column is a defined term of that standard, with its clause; a dash means the standard defines no term for it. Tool terms are marked with the tool; *(academic)* marks a term from the research literature that no standard defines. The FeatureIDE, pure::variants and Kconfig entries follow the term map in `ADR-SYS-CFGVAL-001` where it has one.

### "Feature": two unrelated meanings

| Write | Means | Where |
|---|---|---|
| **PLE feature** | A `FeatureDef`: a characteristic that distinguishes one product of the line from another (ISO/IEC 26580 3.4 *feature*). Selected in a `Configuration`, named in `appliesWhen:`. | This guide, spec §9.5–§9.12 |
| **usage entry** | One entry of an element's `features:` list: a SysML v2 *feature* (attribute, port, part, reference usage) owned by a `PartDef`, `Part`, `PortDef`, … It is part of the design, in every product, unless its own `appliesWhen:` gates it. | Spec §8, [Definitions and Usages](definitions-and-usages.md) |

The two meet only where a usage entry is gated by a PLE feature (`appliesWhen:` on the entry) or bound to a feature parameter (`value: "{{Features::F.p}}"`). Command output keeps its historical labels (`show`'s `## Features` table lists usage entries; `feature <F>` and `features` show PLE features).

### Mapping

| syscribe | ISO/IEC 26580:2021 | Tools |
|---|---|---|
| feature model (`FeatureDef` tree, `type: FeatureModel` sheet) | **feature catalogue** (3.5) | feature model (FeatureIDE, pure::variants); feature catalog (Gears); Kconfig tree (Kconfig) |
| PLE feature (`FeatureDef`) | **feature** (3.4) | feature (FeatureIDE, pure::variants, Gears); config symbol (Kconfig) |
| `requires:`/`excludes:`, `parameterConstraints:` | **feature constraint** (3.6) | cross-tree constraint (FeatureIDE); relations, constraints (pure::variants); `depends on`, `select` (Kconfig) |
| `groupKind: alternative` / `or` | **mutually exclusive** (3.9) / **mutually inclusive** (3.10) alternatives | alternative, or group (FeatureIDE, pure::variants); `choice` (Kconfig) |
| `Configuration` | **bill-of-features** (3.1) | configuration (FeatureIDE); variant description model, VDM (pure::variants); feature profile (Gears); `.config` (Kconfig) |
| all `Configuration`s of the model | **bill-of-features portfolio** (3.2) | set of VDMs (pure::variants); defconfigs (Kconfig) |
| the 150% model (requirements, architecture, tests, code links under `appliesWhen:`) | **shared asset supersets** (3.18); with the feature catalogue, the **domain supersets** (3.3) | 150% model *(academic)* |
| `appliesWhen:` on an element, package or usage entry | **variation point** (3.20) — the identified content plus its mapping from feature selections | presence condition *(academic: Czarnecki and Antkiewicz 2005)*; restriction (pure::variants) |
| projection (`--config`, `export --config`, `build-config`, generators) | **PLE factory configurator** (3.12) | configurator (Gears); transformation (pure::variants) |
| the projected model / generated files of one Configuration (the 100% model) | **product asset instance** (3.14) | 100% model *(academic)* |
| `status: deprecated`/`retired`, `replacedBy:` on a `FeatureDef` | — | user attributes (pure::variants, FeatureIDE) |
| feature `parameters:` | — (no term; 3.5 says *feature options*) | feature attributes (pure::variants, FeatureIDE extended feature models) |
| `derivedFrom:` between Configurations — a staged chain | — | staged configuration by specialization *(academic: Czarnecki, Helsen and Eisenecker 2005)*; multistage configuration tree (Gears) |
| `derivedFrom:` between Configurations — unstaged, with `overrides:` | — | VDM inheritance (pure::variants; an inherited selection cannot be changed there); defconfig fragments, "redefined by fragment" (Kconfig `merge_config.sh`) |
| `subConfigurations:` across tiers | — (3.13 mentions "a hierarchy of a product line of product lines" without defining it) | multilevel configuration *(academic: Czarnecki et al. 2005)*; multi product lines *(academic)* |
| `validate` configuration-validity checks (`E216`–`E220`, `E244`) | the task "check the selections in a bill-of-features for consistency with all of the constraints" (8.4.5.2) | configuration validity (FeatureIDE); model evaluation (pure::variants) |
| `feature-check --deep` | — | void / dead / false-optional analysis (FeatureIDE; *academic:* Benavides et al. 2010); auto resolver (pure::variants) |

ISO/IEC 26580 deliberately does not call a feature a variation point (3.20, note 1). Spec §9.1–§9.4 also uses *variation* and *variant* in the SysML v2 sense (`isVariation:`/`isVariant:` usages, structural alternatives inside one model); ISO/IEC 26580 *variant* (3.19, from ISO/IEC 26550) is closer to that SysML sense than to "a product". In this guide a *variant* is one product, i.e. one projected Configuration.

### Specialization and multilevel configuration

Czarnecki, Helsen and Eisenecker (2005) name two ways to configure in stages:

- **Specialization** — each stage takes the previous stage's result and removes choices from the *same* feature model, so every stage is a specialised (more decided) version of the one before. A staged `derivedFrom:` chain (`bindingStage:`) is this: a staged ancestor's decisions are closed for every descendant (`E754`). An unstaged `derivedFrom:` child may also change an inherited decision — *inheritance with override*, declared in `overrides:` (`W234` otherwise) — which a specialization never does.
- **Multilevel configuration** — each level configures a *different* feature model, and a choice at one level constrains the next. Syscribe's construct is `subConfigurations:` (§5): each tier selects from its own feature model; the consolidating tier may bind the lower tiers' open parameters and constrain their selections with cross-tier `requires:`/`excludes:` (checked against what they selected, not propagated into their feature models), but a lower tier knows nothing of the tier above. Within one model, levels of a catalogue are linked by `requires:` and `drives:` (§2).

### What a Configuration leaves undecided

| Term | Definition | Where |
|---|---|---|
| **partial configuration** | A Configuration judged with some features neither selected nor deselected. In syscribe: a `draft` Configuration (every feature it does not name is open), and a staged Configuration with open features. `configure` uses the same open set (so `satisfiable` means valid for a complete Configuration); `configure --open` treats any Configuration as partial. Every other Configuration is *complete*: a feature it does not name is deselected (closed world). The term is FeatureIDE's and the literature's (Benavides et al. 2010, "valid partial configuration"); pure::variants calls the mode *partial evaluation*. | `ADR-SYS-CFGVAL-001`, spec §9.8 *Validity against the feature model* |
| **open** | A feature or parameter whose value the Configuration does not decide and a later decision may still fix. For a `draft` Configuration: every feature it does not name. For a staged Configuration: a feature whose binding window reaches a later stage and that no Configuration of its `derivedFrom:` chain has decided by its stage; a parameter whose window is still open and that nothing binds. Validity checks treat an open feature as *unknown* and report only what no value of it can repair. | spec §9.8 |
| **undecided** | The projection's name for an open PLE feature of a staged Configuration: a real choice (not abstract or mandatory) that no Configuration of the chain names, whose window reaches a later stage. `params export` writes it `false  # undecided`; `show --config` marks an entry gated by it `(undecided)`. | spec §9.8, §12.8.3 |
| **residual variability** | Everything a staged Configuration leaves open: its open features and its open parameters, grouped by the stage that can next bind them. Listed by `residual --config <C>`. A syscribe term (`ADR-SYS-BT-001`), not one of ISO/IEC 26580. | spec §9.8 |
| **variant-retained** (`I750`) | An element whose `appliesWhen:` depends on an open feature, so a staged projection keeps it instead of dropping it, marked as possibly absent from the final product. `validate --config` lists it as the informational `I750`, `residual` lists the same set, and `W752` flags an element that relies on its absence. | spec §9.8 item 9 |
| **implied ancestor** | A parent (or further ancestor) of a selected PLE feature that the Configuration does not name. It is part of the effective selection, selected for every command that reads a Configuration — projection, `matrix`, `build-config`, the configuration-validity checks (`E216`–`E220`, `E225`) and `parameterBindings:` (GH #228; `ADR-SYS-CFGVAL-001` addendum, `ADR-SYS-CFGVAL-002`). Only an ancestor set explicitly to `false` while a descendant is selected is an error (`E244`). Shown `(implied by <child>)` by `show`, source `implied` in JSON, `(✓)` in `matrix --features`. | spec §9.8 *Effective selection*, [§1](#1-the-feature-model) |
| **implied mandatory member** | A `mandatory: true` feature that the Configuration does not name: it takes its parent's state — selected under a selected parent, deselected under a deselected one, open under an open one — and a mandatory top-level feature is selected. Part of the effective selection like an implied ancestor; `E216` is raised only for a mandatory feature written `false` (`ADR-SYS-CFGVAL-002`). Shown `(mandatory)` by `show`, source `mandatory` in JSON, `(✓)` in `matrix --features`. | spec §9.8 *Effective selection* |
| **effective selection** | A Configuration's own `features:` overlaid on its base's effective selection (through `derivedFrom:`), with the derived values of abstract features, closed under the feature tree (implied ancestors, implied mandatory members). Every command reads it; a feature it does not name is open (for a partial configuration) or not selected. There is no per-feature default (`defaultValue:` is `W047`). | spec §9.8 *Effective selection*, `ADR-SYS-CFGVAL-002` |

**Sources.** ISO/IEC 26580:2021, clause 3 and 8.4.5.2 (terms from the published preview, <https://www.iso.org/standard/43139.html>); the FeatureIDE, pure::variants and Kconfig sources and the Batory, Benavides and Czarnecki papers listed in `ADR-SYS-CFGVAL-001`; Gears terms from BigLever's published material (e.g. the *3-Tiered Methodology* whitepaper, <https://biglever.com/wp-content/uploads/2018/11/3_Tiered_Methodology_Adoption_whitepaper.pdf>); K. Czarnecki, M. Antkiewicz, "Mapping features to models: a template approach based on superimposed variants", GPCE 2005 (presence conditions).

## Model-format capabilities

A model that uses these needs a syscribe that reads them; list the names in `[syscribe] requires`
([Model-Format Capabilities](../reference/capabilities.md)): `effectiveSelection` (implied ancestors and
mandatory members), `configurationOverrides` (`overrides:`), `parameterDrives` (`drives:`), `featureExports`
(package `exports:`), `crossTierConstraints` (`requires:`/`excludes:` naming a lower-tier feature),
`parameterDerivedFrom`, `residualConstraints` and `entryValuePlaceholders`.

## Qualification angle

Safety standards certify a **product**, not a superset. The 150% model is the reusable asset; `validate --config <C>` is the per-variant evidence — *this product's* requirements are covered by *this product's* tests and satisfied by *this product's* architecture. `validate --all-configs` makes that a CI gate across the family.

## Further reading

- [CLI Reference](../cli/index.md) — all flags and examples
- [Rule Reference](../validation/rules.md) — every code (E2xx PLE, projection, deep)
- Format spec §9 (`syscribe spec validation`, `syscribe spec fields`), §14.7 for `subConfigurations:`
- [Multi-Repository guide](multi-repo.md) — the `[repos]`/`repoImports:` mechanism `subConfigurations:` builds on
- `examples/hple-multitier/` — 3-tier hierarchical composition worked example
