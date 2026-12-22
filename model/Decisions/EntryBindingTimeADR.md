---
type: ADR
id: ADR-SYS-BT-002
name: "A features: entry has no binding time of its own: it is derived per Configuration from the parameter it is bound to and the features that gate it, and reported"
status: proposed
tags:
  - variability
  - binding-time
  - attributes
---

## Context

GH #612, split from GH #599 (claim 9; `ADR-SYS-USAGE-001` rule 9 and owner decision 8).
`bindingTime:`/`latestBindingTime:` exist on a `FeatureDef` and on each of its parameters
(`ADR-SYS-BT-001` rule 3). A `features:` entry, an `Attribute` and an `AttributeDef` can depend on
both kinds of item since `ADR-SYS-VARVAL-001`:

- its **value** can be bound to a parameter (`value: "{{Features::F.p}}"`, rule 4);
- its **presence** can be gated (`appliesWhen:` on the entry, conjoined with every enclosing entry's
  gate and the owner's effective condition, rule 2).

The issue asks whether an entry needs its own binding time, or whether the windows of what it
depends on are enough and should be reported for the entry. SysML v2 has no binding time.
Its nearest concept is the feature-value kind, which this format carries as `valueKind:`
(`=` bound, `:=` initial, `default =`, `default :=`; spec §3.6.1). That concept describes whether
a value can change during the feature's lifetime, not the lifecycle stage that decides it.

Checked on main at 746644a1 (binary 0.66.0) with a scratch copy of `examples/staged-configuration`
(`Propulsion.motorKV` `compile..load`, `Propulsion.maxCurrentA` `load..runtime`, `Telemetry`
`load..runtime` with `rateHz` `runtime`; Configurations BUILD `compile`, DEPLOY `load`, FLIGHT
`runtime`). The scratch model adds a `Drone` PartDef with `currentLimit` bound to `maxCurrentA`,
`kv` bound to `motorKV`, `telemRate` bound to `rateHz`, a `radio` port gated by `Telemetry`, and two
`txPower` alternatives gated by `Telemetry` / `not Telemetry`.

**What already derives the entry's window.** It is derived, but not reported.

1. *Projection.* `projection::project_raw` keeps a gated entry while a staged Configuration leaves
   its feature undecided (GH #448). At BUILD both `txPower` alternatives are kept; at DEPLOY and
   FLIGHT only the `Telemetry` one remains. A bound value is substituted with the binding, else the
   fixed, derived or default value. At BUILD `currentLimit` is `40 A`, the default of a parameter
   that is still open.
2. *Clash check.* `variant_values::clash_findings` evaluates gates three-valued against
   `staging::open_features`, so alternatives of an undecided feature are not `E252`.
3. *The contract.* `resolved_variability::resolve` computes `state`, `open`, `decision` (source and
   stage) and `window` for every feature and parameter (`ADR-SYS-GEN-002` rule 3). It also appends
   every element whose entry is bound to a parameter to that parameter's `consumedBy`. `params
   export` prints this as `# maxCurrentA is read by: Design::Drone`, and the generator request
   carries it.

**What is not visible.**

4. `show --config CONF-UAV-BUILD-001` prints `currentLimit | 40 A` and `telemRate | 10 Hz` as
   plain values. Neither says that the value is a default standing in for an open item, or which
   stage decides it. At FLIGHT, `telemRate | 20 Hz` is an initial value that the running system can
   change (open per `ADR-SYS-GEN-002` rule 3), and nothing says so. Both `txPower` rows at BUILD
   carry no `undecided` mark.
5. `show` without `--config` prints `{{Features::Propulsion.maxCurrentA}}` with no window.
   `feature <F>` already prints parameter windows (`rateHz [runtime]`) but lists consumers per
   element (`rateHz: Design::Drone`), while its Gates section lists entries (`Design::Drone.radio`).
   `refs Drone.currentLimit` names the parameter, not its window.
6. `consumedBy` names the element, not the entry. A gate is not a consumer: the contract's
   `features[]` has no list of the entries a feature gates, so a generator cannot see that
   `Telemetry` (open at runtime) decides whether a port exists.

**What is wrong.** The placeholder checks ignore the stage, unlike `W017` (`REQ-TRS-BT-020`).

7. `kv` is bound to `motorKV` (`compile..load`, required, no default). At BUILD (`compile`) `load`
   can still bind it, so the parameter is open. `placeholders.rs` nevertheless reports "has no
   binding, fixed value or default in configuration(s): CONF-UAV-BUILD-001": `W245` while `Drone`
   is draft, and **`E243`** once it is `approved`. With `--config CONF-UAV-BUILD-001` too. The same
   check serves body text and machine placeholders, so they have the same defect.
8. An ungated entry bound to `Telemetry.rateHz` is `E242` at BUILD: "active in configuration(s) that
   do not select 'Features::Telemetry'". The finding is right, because a later stage can deselect
   `Telemetry` and gating is needed. The message is imprecise: the feature is undecided there, not
   deselected.
9. `W246` reads only the parameter's earliest stage (`bindingTime: runtime`). It says "no value at
   projection time" even where a `runtime`-stage Configuration supplies an initial value.
10. `bindingTime:` written on an entry is already `W047`. Its hint ("move it to the top level of the
    owning element") is wrong: a PartDef takes no binding time either.

**Real cases.** There are few, and none needs an entry window of its own.

- `model/`, `model_auto/`: no `FeatureDef` declares a window, and no entry is gated or bound.
- `model_gti/`: one gated entry, `System/GridTieInverter.md` `rsdIn` (`appliesWhen:
  Features::Protection::RapidShutdown`), whose feature has no window. Thirteen `load` parameters of
  `GridProfile` are consumed only through placeholders in `Behavior/Machines/GridMonitor.md` and
  `Supervisor.md` guards, not through entries. No Configuration is staged.
- `examples/`: windows in `staged-configuration`, `ple-fixture`, `generators/aconfig` and
  `single-file-feature-model`, but no gated or bound entry. Only the test fixtures
  (`crates/syscribe/tests/varval/`) bind entries, and their one windowed parameter is `live`
  (`runtime`).

## Decision

1. **No binding-time field on an entry.** `bindingTime:`/`latestBindingTime:` stay on `FeatureDef`
   and its parameters only. A `features:` entry, an inline connection entry, an `Attribute` and an
   `AttributeDef` decide nothing themselves. Their value is decided by the parameter they are bound
   to, and their presence by the features that gate them. A window of their own would either
   restate those (and drift from them) or constrain them, and no model has a case for the latter
   (question 4). `W047` on such a key stays. Its hint is changed to say that the entry takes its
   binding time from its parameter and gates, and to point to `show --config` and `refs`.
2. **The entry's binding is derived per Configuration, not as a window.** An entry has two
   dependencies:
   - *value*: the parameter its `value:`/`default:` is bound to. Through `bindTo:`, its openness is
     that of the source (`ADR-SYS-GEN-002` addendum).
   - *presence*: the features named by its effective gate.

   In a Configuration at stage S, the resolved contract (`resolved_variability::resolve`) gives:
   - **presence**: `present`, `absent` or `undecided`, from three-valued evaluation of the gate with
     undecided features unknown, as `clash_findings` already does;
   - **value**: the substituted value and its source, as the contract records it for the parameter
     (`own`, `inherited`, `fixed`, `derived`, `bindTo`, `default`, `fallback`, or none);
   - **open**: true when the presence is undecided, or when an item it depends on is `open` (a later
     stage or the running system can change it).

   No combined window is computed. A gate can use `or` or `not`, and is then decided by different
   features in different products. The window of `A or B` is not a function of the windows of `A`
   and `B`; it depends on which one the product selects. Without a Configuration, readers list each
   dependency with its declared window.
3. **The placeholder checks follow the stage.** In a staged Configuration, a placeholder (in an
   entry, `Attribute` value, body, typed field, tagged value, machine or step) whose parameter is
   open at the Configuration's stage is open, not unbound. It raises no `E243`/`W245` there, which
   matches `REQ-TRS-BT-020` for `W017`. A required parameter whose window has closed without a value
   is still `E243`/`W245`, as the parameter itself is `E757` (`REQ-TRS-BT-015`). `E242` stays. Where the feature is
   undecided rather than deselected, its message says *undecided* and names the stage that can
   still deselect it. `W246` is unchanged; question 5 asks whether to make it window-aware.
4. **Every reader reports the derived binding.** All additions are additive.
   - `show` (no config): a bound value reads `bound to Features::P.maxCurrentA [load..runtime]`. A
     gate feature that declares a window is followed by it, as `feature <F>` already prints
     parameter windows (`Features::Telemetry [load..runtime]`).
   - `show --config C`: a value that is open is marked with its source and window, for example
     `40 A (default; open, load..runtime)` or `20 Hz (initial; open at runtime)`. An undecided gate
     is marked `(undecided)`. `--json` and MCP `get_element` with `config` gain an optional
     `binding` object per variant-dependent entry: `{open, presence, value: {source, stage},
     dependsOn: [{item, window, state, open}]}`.
   - `refs Elem.attr` prints the parameter's window and, with `--config`, the same mark.
   - `feature <F>` lists consumers per entry (`rateHz: Design::Drone.telemRate`), as its Gates
     section already does.
   - The contract (`params export`, generator request): see question 2.
5. **No new lint in this ADR.** The two candidate checks (question 4) wait for a model that needs
   them. If one does, the shape is a consumer bound on the entry, checked like `E229`, not a window
   of its own.
6. **Additive.** No field is added. A model without windows or staged Configurations reports
   exactly as before, except for the `W047` hint text. Decision 3 removes findings and never adds
   one, apart from rewording `E242`.

## Consequences

- An author reading `show --config` at an early stage sees which design values are still open and
  which stage decides them, instead of a default that looks final.
- An approved element bound to a parameter that a later stage binds no longer fails `validate`
  (`E243`). This is a bug fix and needs no compatibility switch.
- The `W047` hint, the `E242` wording and the `show`/`refs`/`feature` text change; JSON outputs gain
  optional properties only.
- If question 2 is answered (b), the generator request's `contractHash` changes for models with
  bound entries, because `consumedBy` is serialised into it. Generators with `--check` then report
  drift once. The `params export` `projection-hash` does not include `consumedBy` and is
  unaffected.
- A related gap stays out of scope: an ungated connection that names a gated entry. In
  `model_gti`, `GtiContext` connects `inverter.rsdIn`, and in a product without RapidShutdown this
  is `W056` "not a member". Such a connection depends on the entry's presence, but no gate is
  propagated to it. That is a presence question with no stage in it, and would be its own issue.
- No code is written under this ADR until it is accepted. Requirements `REQ-TRS-BT-042..044` are
  drafts.

## Alternatives considered

- **`bindingTime:`/`latestBindingTime:` on an entry, as on a parameter.** If it restates the
  parameter's or gate's window, it is redundant and drifts. If it disagrees, nothing defines which
  one wins. No model in the repository has an entry whose stage differs from what it depends on.
  Rejected.
- **An entry window as a consumer bound** (the latest stage at which the entry can accept a
  value, checked like `E229` against its dependencies). This is the only form with meaning of its
  own, for example a hardware attribute that has to be fixed at build. No current case; kept as
  question 4.
- **A computed window per entry** (the join of its dependencies' windows), shown as one value. It
  is wrong for `or`/`not` gates (decision 2), and a per-Configuration three-valued result already
  exists. Rejected.
- **Derive `valueKind: initial` (`:=`) for an entry whose value is open at runtime** in projected
  output. SysML v2's `=` to a feature that changes still holds as a binding. Only a substituted
  literal misstates it, and `valueKind:` is the author's statement about the design, not the
  product line. Rejected; the `show --config` mark carries the information.
- **Report nothing, and document the inheritance only.** This leaves the `E243` defect, and an
  early-stage `show --config` keeps presenting defaults as decided values. Rejected.

## Open questions

1. **Scope of `show --config` marking.**
   - (a) Mark only entries whose value or presence is open at the Configuration's stage.
   - (b) Mark every variant-dependent entry with its source and stage, open or closed.
   - (c) Add a separate `Decided` column instead of marking the value.

   *Recommended: (a).* The closed case reads correctly as it is, and marking every row makes the
   open ones harder to find. `--json` carries the full `binding` object either way.
2. **Entry granularity in the contract's `consumedBy`** (`params export`, generator request).
   - (a) Keep element qualified names. Entry paths appear only in `feature <F>` and `show`.
   - (b) Use entry paths (`Design::Drone.currentLimit`) for bound entries. The generator
     `contractHash` changes once.
   - (c) Keep `consumedBy` as is and add an optional `consumedByEntries` list.

   *Recommended: (c).* It is additive with no hash churn for readers that ignore it, and the
   element name stays usable as a join key.
3. **Gated entries in the contract.**
   - (a) Nothing. `feature <F>` already lists gates.
   - (b) An optional `gates: [<Elem.path>]` on each `features[]` item of the generator request.
   - (c) As (b), and a comment in `params export` (`# FEAT-X gates: …`).

   *Recommended: (b).* A runtime toggle that adds or removes a port or part matters to whoever
   integrates the late-bound file, and the generator request is where it is integrated. The YAML
   values file stays values-only.
4. **Consumer-side checks.**
   - (a) None now (decision 5).
   - (b) A warning when an entry of a `domain: hardware` element is bound to, or gated by, an item
     open after `compile`.
   - (c) An optional `latestBindingTime:` on an entry, checked like `E229` against its dependencies'
     windows.

   *Recommended: (a).* There is no model with the case. (b) guesses intent from `domain:`, and (c)
   adds the field this ADR declines without evidence that it is needed.
5. **`W246`.**
   - (a) Unchanged.
   - (b) Use the full window: warn when the parameter is open at runtime in a Configuration that
     activates the placeholder and gives no initial value. Silent where a `runtime`-stage
     Configuration supplies one.
   - (c) Retire it in favour of the `show --config` mark.

   *Recommended: (b).* Today it fires on a parameter that every product initialises, and misses one
   that is `load..runtime` and left unbound.
