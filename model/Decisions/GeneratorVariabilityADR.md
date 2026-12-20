---
type: ADR
id: ADR-SYS-GEN-002
name: "Generators receive the whole resolved variability contract, and the plugin interface is generated from its Rust types"
status: accepted
tags:
  - plugins
  - generators
  - variability
  - binding-time
amendments:
  - date: 2026-12-20
    by: sjames
    reason: 'Edges of the contract: window closing at the stage, mandatory and implied selections, bindTo openness (owner decisions, GH #606).'
    kind: clarification
---

## Context

A product whose features and parameters are bound at `load` or `runtime` needs a configuration file
in the form its platform reads: Android aconfig, OpenFeature flagd, a vendor format. Syscribe should
not hard-code any of them (owner decision, 2026-12-19; GH #592). `ADR-SYS-GEN-001` already provides generator
plugins, and `params export` (`ADR-SYS-BT-001`) already provides a neutral YAML values file.

Binding time is already declared independently on a feature and on each of its parameters. ISO/IEC
26557:2016 (3.4) describes it the same way: the "moment of variability resolution", chosen
independently of variability modelling, with variable binding times allowed.

A generator cannot yet produce such a file without re-implementing Syscribe's semantics:

- `generate --config` sends `elements` and `effectiveParameters`. It does not send the resolved state
  of each feature, whether an item is still open, the state of each constraint or the stage
  vocabulary. `effectiveParameters` omits `enumValues:`, `fallback:`, `default:` and `isRequired:`,
  which are only in the raw frontmatter.
- Target-specific settings (an aconfig `package`, `container`, `namespace`) have no place but `args`.
- The request and response are described only in prose. `syscribe schema` does not cover them.

The contract behind `params export` (`params.rs`) also has three gaps, reproduced on
`examples/staged-configuration`:

- **G1.** The parameters of an undecided feature are omitted, although the feature can still be
  selected at `runtime`. The system then has no values for it.
- **G2.** An undecided feature and a deselected one are both exported as `false`, with the same
  `projection-hash`.
- **G3.** Binding a parameter at `load` when its feature is decided at `runtime` is `E203`, so the two
  binding times can be declared independently but not used independently.

## Decision

1. **No target format in the core.** Platform configuration files come from generators. `params
   export` stays as the neutral format.
2. **The request carries the resolved contract.** With `--config`, the request gains a `variability`
   object, so a generator formats values and never resolves them:
   - `configuration`, `stage`, and `stages` (the ordered vocabulary with each binder);
   - `features[]`: id, qualified name, name, description, `extRef`, parent, group kind, `mandatory`,
     `isAbstract`, `requires`, `excludes`, window, `state` (`selected`, `deselected` or
     `undecided`), `open`, and the source and stage of the decision;
   - `parameters[]`: the owning feature, type, unit, range, `enumValues`, `default`, `fallback`,
     required, fixed, derived (with its expression), window, value, `open`, source and stage, and
     `consumedBy`;
   - `constraints[]`: expression, `appliesWhen`, severity, and state (`satisfied`, `violated` or
     `undetermined`);
   - `contractHash`.

   Every feature and parameter is sent, including compile-only ones and those of features that are
   off; the generator filters. `generate --stage <S>` overrides the Configuration's `bindingStage:`.
3. **`open` has one rule.** An item is open when its window includes `runtime` or a stage
   later than the contract's, and no Configuration of a stage before `runtime` has decided it. A value set by a `runtime`-stage
   Configuration is an initial value, so the item stays open. A value decided earlier is closed,
   consistent with `E754`. No new frontmatter field is needed.
4. **One contract, two consumers.** `params export`, `params check` and `variability` use the same
   computation, which fixes G1 and G2 for both. For G3, binding a parameter of an `undecided` feature
   is allowed when the feature can still be selected at a later stage; `E203` stays for a
   `deselected` feature.
5. **Generator options.** A `[plugins.<alias>.options]` table is passed through unread as `options`.
6. **The interface is generated.** The request and response types are the single definition. JSON
   Schemas are derived from them and published as `syscribe schema generator-request` and
   `generator-response`. Plugin authors derive typed bindings for their language from the schemas with
   standard tools. CI checks real traffic against the schemas. `generate <alias> --print-request`
   prints the request without running the plugin, for development and test fixtures.
7. **Additive.** New request keys keep `protocolVersion: 1`; existing generators ignore them.
8. **Reference generator.** `examples/generators/aconfig/` writes a `.aconfig` declarations file and a
   flag values textproto, and proves that the request is sufficient: it uses `variability` and
   `options` only. An open item maps to `READ_WRITE` and a closed one to `READ_ONLY`. A parameter
   that is not boolean has no aconfig form and is reported in `diagnostics`, never dropped silently.

## Consequences

- A new platform format needs a plugin and no Syscribe release, and gets the manifest, `--check` and
  `W554` from `ADR-SYS-GEN-001`.
- A flat flag format cannot express `requires`, `excludes` or ranges, so a runtime change can produce
  an invalid product. The contract carries the constraints, which lets a generator emit a guard, but
  Syscribe does not enforce them on the running system.
- The contract hash changes for models affected by G1 and G2, so their existing values files report
  `W751` once and need regenerating.
- G3 narrows `E203`, and G1 and G2 change what `ADR-SYS-BT-001`'s file contains. That ADR
  gets an amendment when the change is implemented.

## Alternatives considered

- **`params export --format aconfig`.** Easier to discover and needs no interpreter, but ties releases
  to formats other projects own. Rejected by the owner.
- **Send only the model and let each generator resolve it.** Every generator would re-implement
  inheritance, binding stages and derived values, and they would disagree. Rejected.
- **A separate plugin kind for configuration files.** It would duplicate the generator's path checks,
  manifest and drift detection. Rejected.
- **Hand-written schemas.** They drift from the code. Rejected.

## Owner decisions (2026-12-19)

The owner accepted the recommendation on each of the three questions this ADR raised.

1. **Openness:** rule 3 stands. A value decided before `runtime` closes the item; no new field.
2. **Generated interface:** the published schemas are enough for now. Scaffolding a starter plugin
   (`syscribe new generator`) is left until authors ask for it.
3. **Validity of late-bound combinations:** specified separately from the plugin work, as
   `REQ-TRS-BT-040` (checking a values file) and `REQ-TRS-BT-041` (reporting what open choices can
   break). Both are useful without plugins.

## Addendum (2026-12-20): edges of the contract (GH #606)

- A feature or parameter whose binding window closes exactly at the Configuration's stage (before
  `runtime`) and that is not selected or bound there is `deselected` and closed: no later stage can
  decide it. `configure --stage S` still offers it as a free choice at `S`, since it is `S`'s own
  decision.
- A mandatory feature that no Configuration names takes its parent's state (`selected` at a root or
  under a selected parent, `undecided` under an undecided one, never open), and a parent implied by
  a selected child is `selected`.
- Openness follows `bindTo:`: a binding of the source parameter decides the parameters it spreads
  to.
