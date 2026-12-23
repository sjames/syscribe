---
type: ADR
id: ADR-SYS-GEN-003
name: "The generator contract carries each rule that late-bound choices can break as a guard: a normalised expression over the open items, so a generator can emit a runtime check without parsing Syscribe"
status: accepted
tags:
  - plugins
  - generators
  - variability
  - binding-time
---

## Context

GH #620 item 2, from the PLE standards review of 2026-12-22. `ADR-SYS-GEN-002` (Consequences)
states: "A flat flag format cannot express `requires`, `excludes` or ranges, so a runtime change can
produce an invalid product. The contract carries the constraints, which lets a generator emit a
guard, but Syscribe does not enforce them on the running system." The question here is whether a
generator really can emit that guard from what the contract carries, and what is missing.

### What exists today

Checked on main at c92b0fe7 (binary 0.67.0-dev) with `examples/generators/aconfig` (`Geofence`
`requires: Telemetry`, `LegacyLink` `excludes: Telemetry`, constraint `PC-UAV-GEOFENCE-RATE`
`Features::Telemetry.rateHz >= 5` when `Geofence`):

| Piece | Where | State |
|---|---|---|
| Per-item openness (`open`), window, `latestAccepted` (`ADR-SYS-BT-003`) | `variability.features[]`, `parameters[]` | Present |
| Ranges, `enumValues`, `required` | `parameters[]` | Present: a range guard needs nothing more |
| Feature rules (parent, group cardinality, `requires`, `excludes`) | `features[]` fields `parent`, `groupKind`, `mandatory`, `requires`, `excludes` | Present only as raw fields; a generator rebuilds the rules, including the legacy `groupKind: mandatory` shorthand and default cardinalities |
| `parameterConstraints:` | `constraints[]`: `expression` (text), `appliesWhen` (text), `state`, `open` | Present, but as Syscribe expression text with qualified names and units; `open` lists the open **parameters** only: for `PC-UAV-GEOFENCE-RATE` at `load` it lists `Telemetry.rateHz` and not the open `Geofence` its `appliesWhen` reads |
| Which rules the open choices can actually break | `residual --json` `breakable[]` (`REQ-TRS-BT-041`, GH #632): SAT for feature rules, interval evaluation for constraints, `status: breakable/unknown`, an example | **Not in the contract.** At `CONF-UAV-DEPLOY-001` (`load`, `Telemetry` closed on) `residual` lists one rule; a generator reading `features[]` sees two `requires`/`excludes` edges and cannot tell that both are already guaranteed |
| A checker that judges a set of late-bound values as a product | `params check` (`REQ-TRS-BT-040`): `E763` feature rules, `E764`/`W755` constraints, three-valued | Present: it is the reference guard. Its findings name the constraint, not a stable rule id for a feature rule |
| `W756` (opt-in): a staged Configuration that has a breakable rule | `validate` | Present |

So almost everything is present. Three things are missing for a generator to emit a guard
**without re-implementing Syscribe**: (1) the set of rules to guard is computed (`breakable[]`) but
not delivered to generators; (2) a rule is delivered as text in Syscribe's grammar, not in a form a
generator can translate mechanically; (3) there is no stable id that ties a generated guard to the
`params check` verdict, so a generator's output cannot be tested against the reference.

### Standards and tools

| Source | Runtime validity of a reconfigured product | Syscribe position |
|---|---|---|
| Hallsteinsen, Hinchey, Park, Schmid, *Dynamic Software Product Lines*, IEEE Computer 41(4), 2008 | A DSPL binds variation points at run time and needs the variability model at run time to keep reconfigurations valid | Adopted: the rules of the variability model are delivered to the running system's build, as data |
| Rosenmüller, Siegmund, Apel, Saake, *Flexible feature binding in software product lines*, Automated Software Engineering 18(2), 2011 | Features are bound statically or dynamically per feature; dynamically bound features need a runtime check of the feature model's constraints | Adopted: the guard covers exactly the rules over dynamically bound (open) items |
| Cetina, Giner, Fons, Pelechano, *Autonomic computing through reuse of variability models at runtime*, IEEE Computer 42(10), 2009 | The feature model is queried at run time to accept or reject a reconfiguration | Divergence: Syscribe ships no runtime; it hands the residual rules to a generator |
| ISO/IEC 26557:2016 | Binding time chosen independently of variability modelling; a mechanism realises variability in an asset | Adopted: the guard is part of the mechanism a generator emits |
| ISO/IEC 26580:2021 | Multistage configuration, the configurator actuates variation points | Kept: the stage of the contract defines what is still open |
| Kconfig / Kbuild | Dependencies are resolved at build time only; a run-time knob such as a sysctl declares its own bounds (`proc_dointvec_minmax` with `extra1`/`extra2`) and rejects a write outside them | Adopted for ranges (already in the contract); the cross-item rules are the part Kconfig does not cover |
| Android aconfig | Per-flag `READ_ONLY`/`READ_WRITE`; no constraint between flags | A generator for it emits the guard as code beside the flag declarations, or reports it in `diagnostics` (`ADR-SYS-GEN-002` decision 8) |
| OpenFeature / flagd | Per-flag evaluation; flagd targeting rules are JsonLogic (a JSON expression tree) | Adopted: a JSON expression tree is a form flag runtimes already read |
| LaunchDarkly flag prerequisites | A flag is served only when its prerequisite flags have given values | Corresponds to `requires:`; a generator for such a platform maps a guard of that shape to prerequisites |
| pure::variants, Gears, FeatureIDE | Configure at build or generation time; FeatureIDE's runtime-variability composer reads a properties file and does not check constraints | No runtime counterpart to adopt |

## Decision

1. **Syscribe emits no guard code.** Generators do (`ADR-SYS-GEN-001`/`-002`). Syscribe delivers
   the rules to guard and a reference checker.

2. **`guards[]` in the contract.** The `variability` object gains `guards[]`: one entry per rule
   that the items still open at the contract's stage can break, computed by the same code as
   `residual`'s `breakable[]` (`REQ-TRS-BT-041`) at the contract's stage (`--stage` or
   `bindingStage:`). Each entry:

   | Key | Content |
   |---|---|
   | `id` | The `parameterConstraints:` id, or for a feature rule a stable synthesized id `rule:<kind>:<FEAT-id>[:<FEAT-id>]` (`rule:requires:FEAT-UAV-GEOFENCE:FEAT-UAV-TELEM`) |
   | `kind` | `parent`, `group`, `requires`, `excludes`, `parameterConstraint` |
   | `severity` | `error` for a feature rule; the constraint's `severity` |
   | `status` | `breakable` (a breaking example exists) or `unknown` (neither proved safe nor broken); a rule proved safe is not listed |
   | `items` | Every open feature and parameter the rule reads, including the features of its `appliesWhen` |
   | `checkAt` | The stages after the contract's stage at which one of `items` can still be bound (from the windows), in vocabulary order |
   | `expr` | The rule as a normalised expression (decision 3), `null` when it cannot be normalised, with `reason` |
   | `example` | One breaking assignment, as `residual` gives it |

   A rule's `appliesWhen` is folded into `expr` as an implication. `guards` is omitted when empty, so
   the `contractHash` of a model with nothing open does not change. `residual --json` gains the same
   `expr` and `checkAt` on each `breakable[]` entry, so the two never disagree.

3. **The normalised expression.** A JSON tree with a closed node set, published in
   `syscribe schema generator-request`:
   - leaves: `{"feature": "<FEAT-id>"}` (boolean), `{"param": {"feature": "<FEAT-id>", "name": "<p>"}}`,
     `{"lit": <bool | number | string>}`;
   - boolean: `{"not": e}`, `{"and": [e…]}`, `{"or": [e…]}`, `{"implies": [a, b]}`;
   - cardinality: `{"count": [e…], "min": k, "max": m | null}` (group rules);
   - comparison: `{"cmp": "<" | "<=" | "==" | "!=" | ">=" | ">", "args": [a, b]}`;
   - arithmetic: `{"arith": "+" | "-" | "*" | "/", "args": [a, b]}`, `{"neg": e}`.

   Rules of normalisation: **closed items are substituted** by their decided values and the tree is
   simplified, so it reads open items only; a derived parameter is replaced by its expression; a
   numeric literal is expressed in the declared unit of the parameter it is compared with, so the
   guard compares the raw numbers the values file holds; a calculation call, a function or a unit the
   tree cannot express makes `expr` `null` with a `reason`, and the generator reports it in
   `diagnostics`.

4. **Runtime relevance.** "Open" is `ADR-SYS-GEN-002` rule 3 unchanged: the window reaches a later
   stage or contains `runtime`, and no Configuration before `runtime` decided it. A guard is listed
   when any of its items is open; `checkAt` tells the generator whether the check belongs to the
   loader (`load`), to every runtime change (`runtime`), or both. Items are not filtered by
   `latestAccepted` (`ADR-SYS-BT-003`): an item whose consumers cannot accept a late decision is
   `E766`/`W758`, a modelling defect, not a reason to drop its guard.

5. **The reference checker is `params check`.** Its JSON findings (`E763`, `E764`, `W755`) and its
   `undetermined`/`undeterminedRules` entries gain a `guard` key with the `id` of decision 2. For a
   values file of the contract's stage, a guard's `expr` evaluates to false exactly when
   `params check` reports a finding with that `guard` id. Generator authors test against it
   differentially; the repository's own tests check the equivalence on the examples.

6. **A reference evaluator, not a reference generator.** `examples/generators/` gains a small
   language-neutral reference: a Python evaluator of the `expr` tree with a test that compares it
   with `params check` on generated values files. The aconfig example adds each guard's `id` to the
   diagnostic it already writes for a constraint it cannot express.

7. **Additive.** New keys only; `protocolVersion` stays 1; the `generator-request` schema gains a
   minor version.

## Consequences

- A generator emits a guard by translating a small tree, with no Syscribe grammar, no qualified
  names and no unit handling, and it guards only what can actually break at the stage it serves.
- `residual`, `W756`, `params check` and `guards[]` share one computation, so a rule cannot be
  reported by one and missed by another.
- The contract becomes larger for staged Configurations with open rules. A model with nothing open
  (every model in the repository except the staged examples) keeps its `contractHash`; the staged
  examples get a new hash once, and `generate --check` reports that drift once.
- The SAT search for feature rules and the interval evaluation already run in `residual`; running
  them for `generate --config` adds that cost to generation (milliseconds for the examples).
- Out of scope: enforcing anything on the running system; proving the generated guard correct; a
  rule over items bound by a lower tier through `subConfigurations:` (a lower tier closes its own
  items; `ADR-SYS-HPLE-002`).
- No code is written under this ADR until it is accepted. Requirements `REQ-TRS-BT-050..053` are
  drafts. They derive from `REQ-TRS-BT-000` ("from declaration through to the running system"),
  as `REQ-TRS-BT-041` does under `ADR-SYS-GEN-002`.

### Relation to the other GH #620 decisions

- **`ADR-SYS-FEATLIFE-001` (feature lifecycle)**: a retired feature is deselected and closed, so it
  appears in no guard; a deprecated runtime flag keeps its guards and is marked by the contract's
  `lifecycle` key.
- **`ADR-SYS-SAMPLE-001` (t-wise sampling)**: sampling the residual space of a staged base
  (`--base`) gives test products for the combinations a guard admits; the guard rejects the
  combinations no sample needs to cover. Both read the same open set.

## Alternatives considered

- **Status quo: generators parse `expression` and rebuild feature rules.** Each generator
  re-implements the grammar, units, derived parameters, group defaults and the safe/breakable
  analysis, and they disagree. This is what `ADR-SYS-GEN-002` rejected for values. Rejected.
- **CNF over the open features.** Exact for feature rules and what the solver already holds, but it
  cannot carry arithmetic constraints, so a second form would be needed. Kept as question 1.
- **Syscribe emits guard code for a set of languages.** Ties releases to languages and frameworks
  the project does not own, the reason `ADR-SYS-GEN-002` decision 1 keeps formats out of the core.
  Rejected.
- **Use JsonLogic as the tree.** It is what flagd reads, but it has no cardinality operator and its
  variable names are strings without structure. A generator for flagd can translate the Syscribe
  tree to JsonLogic in a few lines. Kept as question 1(c).
- **A new `guards check` command.** It would duplicate `params check`. Rejected in favour of the
  `guard` key on its findings.

## Owner decisions (2026-12-23)

The owner chose the recommended option (marked in the list below) on every question on 2026-12-23.


1. **Form of `expr`.**
   - **(a) Recommended:** the JSON tree of decision 3, covering feature rules and parameter
     constraints in one form.
   - (b) CNF (lists of signed `FEAT-*` literals) for feature rules, the tree only for parameter
     constraints.
   - (c) JsonLogic.
2. **Closed items.**
   - **(a) Recommended:** substituted and simplified, so `expr` reads open items only.
   - (b) Left in the tree, with their decided values listed beside it.
3. **Which rules are listed.**
   - **(a) Recommended:** `breakable` and `unknown` rules over open items; a rule proved safe is
     left out.
   - (b) Every rule that reads an open item, proved safe or not.
   - (c) `breakable` only.
4. **`latestAccepted` and `checkAt`.**
   - **(a) Recommended:** no filtering by `latestAccepted`; each guard carries `checkAt` from the
     windows.
   - (b) Drop an item whose every consumer has a `latestAccepted` earlier than `runtime`, and the
     guard with it when nothing open is left.
5. **Reference checker.**
   - **(a) Recommended:** `params check`, its findings carrying the guard `id`.
   - (b) A new `guards check <values-file>` command.
6. **Reference artefact in `examples/generators/`.**
   - **(a) Recommended:** a Python evaluator of the tree with a differential test against
     `params check`; the aconfig example names guard ids in its diagnostics.
   - (b) A complete second generator that writes a guard module for one platform.
   - (c) Nothing beyond the schema.
