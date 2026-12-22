---
type: ADR
id: ADR-SYS-VARVAL-001
name: "A value that differs between products is stated in one entry: appliesWhen-gated alternatives with a clash check, and a value bound to a feature parameter"
status: accepted
tags:
  - variability
  - references
  - attributes
amendments:
  - date: 2026-12-20
    by: sjames
    reason: 'Machine references to gated values are checked at the first alternative; an entry unit is accepted when the bound parameter has none (owner decisions, GH #601).'
    kind: clarification
  - date: 2026-12-22
    by: sjames
    reason: 'Bound values are type-checked per stored Configuration in plain validate, naming the configuration (GH #625)'
    kind: clarification
---

## Context

GH #601 (reported against 0.66.0 by an agent in a configuration trial, not verified by hand): when
one value of a container differs between two products, the whole element has to be repeated, one
copy per variant, because "`appliesWhen` on a single feature is ignored" and "a feature's value
cannot come from a FeatureDef parameter". The issue asks for either `appliesWhen:` on a `features:`
entry with a finding when two applicable values clash, or a value bound to a parameter
(`value: "{{Features::F.p}}"`).

Checked on main at 14e4c4b1 with a scratch model (an `Inverter` PartDef holding
`{name: maxV, value: 253, unit: V, appliesWhen: Features::Grid::EU}` and
`{name: maxV, value: 132, unit: V, appliesWhen: Features::Grid::US}`, two Configurations):

**What already works (GH #448, 31543038, shipped in 0.58.1).** `projection::project_raw` drops an
inline `features:`/`connections:`/`flowConnections:`/`bindingConnections:`/`successionConnections:`
entry whose own `appliesWhen:` is false, keeping it while a staged Configuration leaves its feature
open. So every consumer that projects sees one `maxV`: `validate --config`, `--all-configs`,
`export --config` (and `--resolved` bodies, where `{{Inverter.maxV}}` renders `253 V` for EU and
`132 V` for US), the generator request (built from `export --resolved --config`), `refs --config`,
diagrams, and baselines with `frozenScope.config` (`baseline::in_scope` calls `project`). The
issue's first claim is therefore wrong for the projected views; the mechanism is documented only in
`docs/model-guide/variability.md` and `value-references.md`, not in spec §9.10, not in the authoring
prompt, and has no requirement.

**What is ignored or wrong.**

1. *No `E209` on an entry.* An entry's `appliesWhen: Features::Nope` or a malformed expression raises
   nothing; the projection treats it as always active.
2. *No clash finding.* Two same-name entries both applicable in a Configuration, or both ungated,
   raise nothing. Readers take the first one by name. `model_gti/System/Hardware/ControlBoard.md`
   has exactly this today: an ungated `comms` part and an ungated `comms` port.
3. *Base-model readers take the first entry silently.* Without `--config`, `{{Inverter.maxV}}`
   renders `253 V` in `show`, `export`, MCP `get_element` `docRendered` and `refs`, with no hint that
   the value is variant-dependent. `show`'s features table lists two `maxV` rows with neither
   value nor condition. MCP `get_element` has no `config` argument.
4. *`diff --config A --config B` misses value changes.* Entries are keyed `features:<name>`, so two
   same-name entries that differ only in `value:` compare equal: the EU/US `maxV` is not reported.
5. *`feature <F>` and `list --feature <F>`* list only elements whose own `appliesWhen:` names `F`;
   entries gated by `F` are not shown as gates.
6. *Knockout* addresses a design value by name (`knockout::feature_entry`, `feature_entry_mut`,
   `edited_text`) and deduplicates subjects by `(file, path)`. On the base lens only the first `maxV`
   is screened; the US entry is never a subject. Under `--config CONF-US` the subject is US's
   entry from the projected view, but the probe is also applied to the first `maxV` of the full
   model (EU's), and D5's file overlay edits that entry.

**What errors.** A feature placeholder in an entry's `value:` (`value: "{{Features::Grid::EU.maxV}}"`)
is not substituted anywhere: `placeholders::substitute` covers the body, `name`, six typed fields
(`REQ-TRS-PHOLDFIELD-001`), tagged values (`REQ-TRS-META-015`), machines and scenario steps, but no
`features:` entry or `Attribute` value. In prose `{{Inverter.boundV}}` renders the raw braces; in a
machine or step it is `E331` ("its value is itself a placeholder"); knockout reports it
`not-screened`. None of `E240`–`E243`/`W245`/`W246` checks it, so a placeholder there naming a
feature that a product does not select goes unreported.

**What exists to build on.** Whole-value placeholders in typed fields (`REQ-TRS-PHOLDFIELD-001`) and
typed tagged values (`REQ-TRS-META-015`) already resolve per Configuration, retype the result and
reuse the placeholder diagnostics. Symbolic base hashes with per-configuration baseline drift are
`REQ-TRS-PHOLD-002`. Redefinition by name (`ADR-SYS-FMT-001` rule 2) gives a same-name entry in a
*subtype* a meaning; a same-name entry in the *same* list has none in SysML v2, where a namespace's
member names must be distinguishable.

## Decision

1. **Two mechanisms, each for its own case.** A value that follows a feature *selection* (EU or US)
   is written as `appliesWhen:`-gated alternative entries. A value that is a product *parameter*
   (bound per Configuration, ranged, possibly derived) is written once, bound to the parameter:
   `value: "{{Features::Grid.maxV}}"`. Both keep the element single. Neither replaces the other;
   the guides show when to use which.
2. **Gated entries are specified.** An entry's `appliesWhen:` uses the language of an element's and
   is conjoined with the owning element's effective condition (it is not a second node on the
   path, so `E228` does not apply). A nested entry is gated by every gated ancestor entry. Its
   operands are checked as an element's are (`E209`). `feature <F>` lists gated entries under
   Gates; `list --feature <F>` lists their owners.
3. **Same-name alternatives must be exclusive.** Within one `features:` list (each nesting level
   separately; inherited features are redefinition, not clash), entries with the same `name:` form
   an *alternative group*. A group in which at least one entry carries `appliesWhen:` is a clash
   `E252` when a stored Configuration makes two of them active (the message names the
   Configuration and both entries). A group where none is gated (a plain duplicate) is `W252`
   (compatible: existing models such as `model_gti` keep validating). `feature-check --deep`
   adds `W253` for a valid product, found by the SAT engine, in which two are active or in which
   an element with the group is active and none of it is.
4. **A value may be bound to a feature parameter.** On a `features:` entry, `value:` and `default:`
   may hold a whole-value placeholder (quoted, exactly one, no `|unit`), as may an `Attribute`'s
   `value:` and an `AttributeDef`'s `default:`. The projection substitutes the binding, else the
   fixed value, else the derived value, else the default, and retypes the result (number, boolean,
   string) as tagged values do. The placeholder diagnostics apply (`E240`–`E243`, `W245`, `W246`),
   with the entry's effective condition (rule 2) for `E242`. The value is checked against the
   parameter's `range:`/`enumValues:` (`E247` widened from typed fields to these values). An
   entry `unit:` that differs from the parameter's `unit:` (after `SI::` normalisation) is `E254`;
   an entry with no `unit:` takes the parameter's.
5. **Every reader shows the variant-dependence.** Without `--config` an attribute held by a gated
   group or a bound value is *variant-dependent*: `show` gains `Value` and `When` columns in its
   features table and lists each alternative; `export` keeps the entries as written (no change);
   `export --config`, the generator request and baselines with `frozenScope.config` see the
   projected, substituted entry. `show` and MCP `get_element` accept a configuration (`--config`,
   `config`); without one, `docRendered` leaves a variant-dependent reference as written.
   `diff --config A --config B` compares entries of the same key by value, unit and type and lists
   changed ones under the usages section (additive `changed` list in `--json`).
6. **Value references follow the binding.** `{{Elem.attr}}` on a bound attribute reads as the
   placeholder it holds: under `--config` it takes the parameter's value in that product, in a
   machine or step it is substituted like the placeholder (replacing today's `E331` "is itself a
   placeholder"), and without `--config` it is left as written in prose and refused in execution
   with the `REQ-TRS-PHOLD-004` #base message. A reference to a gated group without `--config`
   behaves the same way. `refs Elem.attr` lists each alternative with its condition and the
   parameter it is bound to. `W095`/`W096` compare a literal with every alternative's value.
7. **Knockout addresses entries by position.** A design value's slot is the index path of the
   entry, not its name, so the probe, the view and D5's file overlay change the same entry. On the
   base lens each entry of an alternative group is its own subject, keyed
   `Elem.attr[when <condition>]`. A bound value is not a subject of its own: it is listed as
   `bound to <Feature>.<param>`, and the parameter's subject is probed instead, D1–D4 reading the
   substituted value.
8. **Hashes stay symbolic on the base model.** `suspect::projection_hash` and full-model baseline
   seals hash the entries as written: changing a `parameterBindings:` never raises `W090` and never
   changes the owner's base hash (as `REQ-TRS-PHOLD-002` for text). A `frozenScope.config` baseline,
   an evidence-transfer slice (`ADR-SYS-EVXFER-001`) and the machine hash read the projected,
   substituted entry, so a binding change drifts only the Configuration it changes. Editing one
   gated alternative changes the owner's base hash, as any edit does.
9. **Additive.** Nothing written today changes meaning, except that `E209` now covers entries, and
   that a value that was a literal string `"{{…}}"` now resolves.

## Consequences

- The case in GH #601 is one line per variant (rule 1), or one line in total (rule 4), and the
  common mistakes (two applicable values, a value for a product whose feature is off, a misspelt
  feature) are findings rather than a silent first-match.
- `model_gti` gets `W252` for `ControlBoard.comms` until the part or the port is renamed.
- The issue's first claim stems from a discoverability gap: spec §9.10, the authoring prompt,
  `syscribe help appliesWhen` and `syscribe explain E209` must describe entry-level gates, and spec
  §12.13's "`--config` does not project inline features" (the context boundary check, `W996`) is
  stale since GH #448 and must be corrected.
- `diff`, `show`, MCP and `knockout` change output additively; their JSON schemas get new optional
  properties.

## Alternatives considered

- **Only gated entries.** Already shipped; cannot express a value that is a parameter bound per
  Configuration, and repeats the value per alternative.
- **Only parameter binding.** Forces a parameter for every value that merely follows a selection,
  and cannot vary non-scalar parts of an entry (its `typedBy:`, its nested features).
- **A per-variant value map** (`value: {Features::Grid::EU: 253, Features::Grid::US: 132}`). A third
  syntax for what rules 1 and 4 already say; rejected unless question 1 shows otherwise.
- **Variant subtypes** (one `PartDef` per product, redefining `maxV` by name). Correct SysML v2, but it
  is the repetition the issue complains about.

## Owner decisions (2026-12-20)

1. **Scope:** both mechanisms — `appliesWhen:`-gated alternative entries for values that follow a
   feature selection, and a whole-value placeholder bound in `value:`/`default:` for values that are
   product parameters.
2. **Clash severity:** `E252` when a stored Configuration has two active same-name entries and at
   least one is gated; `W252` for an ungated duplicate (existing models keep passing); `W253` from
   `feature-check --deep` for any product.
3. **No active entry in a product:** reported only by `W253` under `feature-check --deep`.
4. **Where binding is allowed:** `value:` and `default:` of `features:` entries and of
   `Attribute`/`AttributeDef`. Budget fields are a later, separate issue.
5. **Rendering without `--config`:** bodies and executable text keep the reference as written;
   `show`, `refs` and the web panel list every alternative with its condition.
6. **Units of a bound value:** the entry's `unit:` must equal the parameter's (`E254`); a missing
   one takes the parameter's.
7. **`show --config` and an MCP `get_element` `config` argument:** both added; `contentHash` stays
   the base file's.
8. **Knockout key:** `Elem.attr[when <condition>]`, not an index.

## Addendum (2026-12-20): machine references and unit-less parameters

- A gated `{{Elem.attr}}` reference in a state machine or step is checked by `validate` at its first
  alternative, as a bound parameter is checked at its default; a run without `--config` is refused,
  naming every alternative and its condition.
- Decision 6 refined: when the bound feature parameter declares no unit, the entry's `unit:` is
  accepted and gives the value its meaning; `E254` applies only when both declare a unit and they
  differ.

## Addendum (2026-12-22): bound values checked per Configuration in plain `validate`

GH #625, owner decision 2026-12-22. Rule 4 is extended: in the base model a bound value still
counts as unset for every other rule, but `validate` checks it against the data type of its feature
at the value it takes in each stored Configuration (the binding, else the fixed value, else the
derived value, else the default), as a literal written in its place would be: `E682` for range
(converted to the type's unit) and pattern, `E684` for enumeration literals, `E681` for an
`AttributeDef` default. A Configuration checks nothing where the element or entry is inactive (its
own or an enclosing `appliesWhen:`, or a package condition), where the parameter's feature is not
selected, where the parameter has no value, or where it is staged and the parameter is still open at
its `bindingStage:` and not bound by that Configuration (ADR-SYS-BT-002); a value the staged
Configuration binds itself is checked. The finding names the placeholder, the value and every
Configuration that gives that value; `validate --config`/`--all-configs` name their Configuration in
the same form and report the violation once (REQ-TRS-VARVAL-009). The usage-conformance codes
(`E685`/`E686`/`W684`) on bound values stay per Configuration.
