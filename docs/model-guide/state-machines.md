# State Machines

`GUIDE · STATE MACHINES`

Syscribe models state-based behaviour with `StateDef` / `State` elements, faithful to
SysMLv2 §7.18. A state machine is a composite state whose `subStates:` are connected by
**transitions**; the tool validates it for completeness (dead/trap states, missing or
duplicate initials, non-determinism, illegal cross-region transitions, and unresolved
references, incomplete transitions) with the `W070`–`W079` and `W929` checks. All of these are draft-suppressed and gateable
with `--deny W07x` (and `--deny W929`).

## A flat state machine

A `StateDef` lists its substates under `subStates:`. Exactly one substate is the initial
state (`isInitial: true`); final states are marked `isFinal: true`. Each substate's
`transitions:` carry it to a `target:`.

```yaml
---
type: StateDef
name: FlightStates
subStates:
  - name: disarmed
    isInitial: true
    transitions:
      - target: armed
        accept: { payload: Items::ControlCommand }
        guard: "armStatus == ArmStatus::disarmed and gps.fixQuality >= 1"
  - name: armed
    transitions:
      - target: takingOff
        accept: Items::ControlCommand
        guard: "armStatus == ArmStatus::armed"
        effect: { name: startTakeoff, typedBy: Behavior::TakeoffAction }
  - name: takingOff
    entryAction: Behavior::TakeoffAction
    transitions:
      - target: flying
        guard: "altitudeM >= targetAltitudeM"
  - name: flying
    doAction: Behavior::MissionExecution
    transitions:
      - target: disarmed
        guard: "altitudeM <= 0.1"
---
```

## The canonical transition schema (§8.8.3)

A transition is defined by one consistent vocabulary, taken from the SysMLv2 textual form
`transition first <source> accept <trigger> if <guard> do <effect> then <target>`:

| Field | Meaning |
|---|---|
| `source` | The source state. **Optional** when the transition is nested under a `subStates:` entry (that substate is the implicit source); **required** for a top-level `transitions:` entry. |
| `target` | **Required.** The target state. |
| `accept` | Trigger event — a string (`accept: Items::Cmd`) or `{ payload: <qn>, via: <port> }`. |
| `guard` | Boolean guard expression (opaque string). |
| `effect` | Effect action — a qualified-name string or `{ name, typedBy }`. |

Transitions may be authored **either** nested under a substate (source implicit) **or** at
the `StateDef` top level (with an explicit `source:`); both yield the same edge model.

An executable machine adds `assign:` and `internal:` (see [Executing a machine](#executing-a-machine)).
Any other key on a transition, and any key on a `subStates:` entry outside its schema (§8.8.2), is
warning **`W047`**: it would otherwise be dropped without a finding. A trigger written beside
`accept:` instead of inside it (`after: 5 min` on the transition) is told where it belongs.

### Behaviour that only some products have

A sub-state and a transition may carry their own `appliesWhen:`, as a `features:` or
`connections:` entry may (since 0.70.0). The entry is part of the products in which its condition
holds:

```yaml
subStates:
  - name: open
    isInitial: true
    transitions:
      - {target: closed, accept: Button}
      - {target: closing, accept: {after: 5 min}, appliesWhen: Features::AutoClose}
  - name: closing
    appliesWhen: Features::AutoClose
    transitions:
      - {target: closed, accept: Done}
  - name: closed
    transitions:
      - {target: open, accept: Button}
```

- A sub-state that is left out takes its nested sub-states and its own transitions with it.
- A transition is **never** removed because its source or target is left out. Write the condition
  on the transition too (as above); otherwise the product without the feature has a transition to
  a state it does not have, which is `W076` there. Gate it in CI with
  `syscribe validate --all-configs --deny W076`.
- `validate --config`, `simulate --config`, `compile --config` and the state diagram read the
  product's machine. Without `--config` the machine holds the entries of every product at once;
  `simulate` says so on stderr.
- In the model as written, initial sub-states that each carry a condition count as one (`W074`),
  and a transition with a condition takes no part in `W072`. Whether the alternatives are
  exclusive is checked where a product is validated: a product with two initial states is `W074`,
  one with none is `W073`.
- `feature <F>` lists the entries, and `diff --config A --config B` the ones that differ.
- In SysML text the condition is `@SyscribeFeature { featureId = '…'; }` in the body of the state
  or the transition.

A tool older than 0.70.0 keeps such an entry in every product; the model declares the capability
`stateEntryConditions`, so an older tool refuses it.

`isInitial: true` and `isFinal: true` are the shorthands for the SysMLv2 `entry; then …`
(initial) and `then done` (final) pseudostates.

!!! warning "Deprecated keys (`W075`)"
    The keys `from:` / `to:` / `trigger:` are **not** SysMLv2 vocabulary. They are still
    accepted as aliases (`from`≡`source`, `to`≡`target`, `trigger`≡`accept.payload`) so old
    models keep parsing, but any transition using them raises **`W075`**. Migrate to the
    canonical keys.

## Completeness checks (flat machines)

| Code | Catches |
|---|---|
| `W070` | **Dead state** — a substate that no transition anywhere in the machine enters (also those declared on an ancestor or inside another composite) and that is not `isInitial`. |
| `W071` | **Trap state** — a substate that neither it, nor any ancestor, nor any descendant has a transition leaving, and that is not `isFinal`. |
| `W072` | **Non-determinism** — two transitions from one source with the same `accept` payload and no guards to disambiguate. |
| `W073` | **Missing initial** — a region with substates but no `isInitial` substate. |
| `W074` | **Multiple initial** — more than one `isInitial` substate in a region. |
| `W076` | **Unresolved endpoint** — a transition `source`/`target` that names no state in the machine and resolves to no element. |
| `W079` | **Unresolved behaviour** — an `entryAction`/`doAction`/`exitAction` or transition `effect` that resolves to no element. |
| `W929` | **Incomplete transition** — a top-level transition with no `source:`, or any transition with no `target:`. It yields no edge, so every check above would otherwise ignore it. |

A **decision** transition (two or more *guarded* transitions from the same source) is a
legitimate branch and does **not** raise `W072` — guards are what disambiguate.

## Parallel (orthogonal) regions

Set `isParallel: true` to make a state's direct substates **concurrent regions**. Each
region is itself a composite with its own `subStates:` and its own initial state; the regions
run at the same time.

```yaml
---
type: StateDef
name: Vehicle
isParallel: true
subStates:
  - name: Motion          # region 1
    subStates:
      - { name: stopped, isInitial: true, transitions: [{ target: moving, accept: Go }] }
      - { name: moving,  transitions: [{ target: stopped, accept: Stop }] }
  - name: Lights          # region 2 — runs concurrently with Motion
    subStates:
      - { name: off, isInitial: true, transitions: [{ target: on, accept: Switch }] }
      - { name: on,  transitions: [{ target: off, accept: Switch }] }
---
```

`W073`/`W074` are then checked **per region** (each region needs exactly one initial). Two
further rules apply to the parallel parent:

- **`W077`** — a transition that connects substates in **two different regions** (SysMLv2
  forbids transitions between the substates of a parallel state).
- **`W078`** — an `isParallel: true` state with **fewer than two** regions.

## Composite (hierarchical) states

A substate is **composite** when it carries `typedBy:` (a reference to another `StateDef`)
or an inline `subStates:` list. The checks recurse: each level is validated, a composite
substate is treated as a single node in its parent's graph, and inline-`subStates:` interiors
are checked as their own region (findings name the enclosing region). A `typedBy:` substate
is a node only — the referenced `StateDef` is validated as its own element.

```yaml
subStates:
  - name: Active
    isInitial: true
    subStates:                      # inline nested machine (composite-by-containment)
      - { name: warmup,  isInitial: true, transitions: [{ target: running }] }
      - { name: running, isFinal: true }
    transitions:
      - target: Done                # Active's own (parent-level) transition
  - name: Done
    isFinal: true
```

## SysMLv2 conformance

Syscribe follows SysMLv2's streamlined state-machine model: composite + parallel states,
`entry`/`do`/`exit` actions, accept/guard/effect transitions, and **decision transitions**
for branching. It deliberately omits UML's pseudostate zoo (choice / junction / fork / join /
history) — those are not part of SysMLv2.

`syscribe export-sysml` writes a machine as SysML v2 text, including the executable fields below
(`as`, `after`, `when`, a send effect, `assign`, `internal`, `variables:` as attribute usages and
`initialEffect:`); a feature-parameter placeholder is written as the feature reference it names
(`Features::GridProfile.clearingMs`) ([SysML v2 submodels §41](sysmlv2-submodel.md)).

## See also

- [Element Types](../format/elements.md) · [Frontmatter](../format/frontmatter.md#state-machine-transitions-statedefstate)
- Full schema: `syscribe spec` (§8.8) · rule reference: [Validation Rules](../validation/rules.md#state-machine-warnings-w070w079-w929-221)

## Executing a machine

A machine that declares `variables:` or uses `after`, `when`, `done`, `internal`, `assign` or `initialEffect` is *executable*. `syscribe compile` lowers it to an IR and `syscribe simulate` runs it; the semantics and where each rule comes from are in `docs/design/state-machine-execution-semantics.md`. Type and unit errors in the expressions (a guard comparing metres with a plain number, a non-boolean guard, an assignment of the wrong dimension) are found without running anything and reported as `E935`; names that are not variables, such as event payload fields, are never errors (`docs/design/static-typing.md`).

```yaml
type: StateDef
name: Door
variables:
  - {name: obstructions, value: "0"}
subStates:
  - name: Closed
    isInitial: true
    transitions:
      - {target: Opening, accept: Cmd::Open}
  - name: Opening
    transitions:
      - {target: Open, accept: {after: "3 s"}, guard: "obstructions == 0"}
      - {target: Closed, accept: {when: "obstructions > 2"}}
  - name: Open
    transitions:
      - {internal: true, accept: Cmd::Obstruct, assign: "obstructions := obstructions + 1"}
      - {target: Closed, accept: Cmd::Close}
```

### A timer's duration from a variable

`after:` takes any expression of dimension time over the machine's variables, not only a literal: `after: deadline`, `after: "base + 2 * margin"`. It is read each time the timer is armed, on entry to the state and when an internal transition re-arms it, so a value assigned by an earlier event counts. An armed timer is never re-timed when its variable changes; leaving the state cancels it. A variable that holds a duration carries its unit (`{name: deadline, value: "2 s"}`); a plain number is `E935` ("not a duration"), a name that is not a variable `W933`, and a negative value found at run time stops the run. An event's payload fields are not in scope: store the deadline in a variable on the accepting transition and let the next state's timer read it. `mutate` scales the value by 0.5 and 2, coverage shows `after <expression>`, and the SCXML export writes `delayexpr`. An `AcceptAction` with `after:` in an `ActionDef` follows the same rule over the action's parameters and variables (ADR-SYS-AFTER-001).

### Feature parameters in a machine

A guard, an assignment, a variable's initial value or a duration can use a feature parameter, written as a placeholder (`{{Features::GridProfile.reconnectDelayS}}`, see [Variability](variability.md)). `simulate`, `compile`, `mutate` and `inject` take `--config <Configuration>` and run on that product, with the placeholder replaced by the Configuration's binding, else the parameter's fixed or default value. `validate` checks the symbolic base model at the parameters' defaults. A parameter with no `value:` or `default:` (the usual `isRequired: true` profile value) has nothing to check at, so its expressions are checked with a stand-in of the parameter's type (the lower bound of `range:` or `0`, `false`, the empty string, or the first `enumValues` entry, with the unit after a `|unit` placeholder) and the parameter is reported once as `W248`, naming the machines that use it (not for a `bindingTime: runtime` or a derived or driven (`drives:`, `bindTo:`) parameter). `validate --config <Configuration>` checks the machines at that product's bound values instead, and `--all-configs` does so for each Configuration at its own bindings; suspect links and baselines still read the symbolic text. A value, bound or stand-in, is substituted as written, so quote a string or enum placeholder yourself: `'{{Features::GridProfile.region}}' == 'US'`. Without `--config` a run sees the written placeholder and refuses the machine with its usual code (`E882`), the message reading `reads feature parameter Features::F.p: run with --config <CONF>` followed by the model's Configurations when there are at most five, else a pointer to `syscribe list Configuration` (GH #611); `validate` is unaffected.

```text
accept: {after: "{{Features::GridProfile.reconnectDelayS}} s"}
guard: "s.v > {{Features::GridProfile.overVoltagePu}}"
```

The steps of a scenario read a feature parameter the same way (GH #609, `REQ-TRS-PHOLD-004`): in a TestCase with a `subject:`, a placeholder in a step line or an `Examples:` row takes the same value as in the machine under `--config` (titles are never substituted, so a scenario keeps its title in every product), with the same unit rule: the value as written, a unit after it or `|unit`. Without `--config` the step keeps the placeholder and the scenario errors, quoting it and saying `reads feature parameter Features::F.p: run with --config <CONF>`, as the machine does (GH #611); `validate` checks the steps at the values it checks the machines at (defaults, or the bound values with `--config`, `W248` naming the TestCase for a parameter with no default), so no `E886` points at the braces.

```gherkin
Scenario: the scan starts at the period
  When {{Features::Mppt::GlobalScan.scanPeriodS}} s elapses
  Then MpptTracker is in state Scanning
```

A step that reads the same parameter as the machine does not check the value: both change together, so the scenario passes for any value and `knockout` cannot kill the parameter through it. Keep at least one scenario that states the expected value independently (a number, or a step that reads the parameter against a machine that does not).

### Design values in a machine

A design value, the attribute of an ordinary element, is written as a value reference (`{{Grid.clearingMs}}`, see [Value references](value-references.md#in-executable-machines-and-scenario-steps)) in the same places, and in the steps of a scenario. Unlike a placeholder it needs no `--config`: every run, `validate`, `requirement-coverage` and `knockout` read the attribute's current value (under `--config`, the projected one). A number with a unit the expression language knows is substituted as a quantity, so `after: "{{Grid.clearingMs}}"` with `unit: ms` is a 0.6 s timer; write no unit after the reference. In an `after:` the value must be a time: a constant of another dimension, written (`5 V`) or referenced (`{{Grid.maxV}}` with `unit: V`), or a plain number, is `E882`, and `simulate`, the coverage commands, `mutate`, `inject` and `knockout` refuse the machine rather than run it as seconds (GH #607). A reference that does not resolve is `E331` and the machine does not run (GH #590, REQ-TRS-ATTRREF-006).

```text
accept: {after: "{{Grid.clearingMs}}"}
guard: "s.pu > {{Grid.limitPu}}"
```

A timer belongs to one activation of its state. Leaving the state cancels it, even when it is already due and waiting in the queue behind another signal of the same instant. So of two timers due together, one of them a self-transition, only the self-transition fires, and re-entry arms both again from the entry time. An internal transition neither exits nor enters, so it leaves the timers alone. The SCXML export gets the same behaviour with a `gen_t<id>` counter that each entry increments, the delayed event carries and the transition checks, because `<cancel>` cannot recall an event that is already queued (GH #512, REQ-TRS-SMEXEC-002).

Virtual time is kept on a grid of one nanosecond, so a delay split into parts (`99 ms` then `1 ms`) reaches a timer exactly like the whole (`100 ms`) at any absolute time; durations finer than 1 ns are rounded.

### Asserting that an action ran

A scenario can say that the machine ran an action, which a state or a variable cannot show when the action has no
executable body (GH #635, REQ-TRS-SMSCEN-002):

```gherkin
Scenario: a timeout asks again
  Given Client is in state Waiting
  When 2 s elapses
  Then Client is in state Waiting
  And action SendRequest ran
  And action SendRequest ran 2 times since the start
  And the actions CancelTimer, SendRequest ran in this order
```

| Step | Holds when |
|---|---|
| `Then action <A> ran` | `<A>` ran at least once in the window |
| `Then action <A> did not run` | `<A>` did not run in the window |
| `Then action <A> ran <n> time[s]` (`once`, `twice`) | `<A>` ran exactly `n` times in the window |
| `Then the actions <A>, <B>[, …] ran in this order` | each ran in the window, in that sequence; other actions may run between them |

**The window** is the actions run since the first of the latest group of consecutive `When` steps: `When Open is
injected` followed by `And 2 s elapses` is one stimulus, and a `Then` after them sees what both ran. Before the first
`When` the window is the whole run, including the initial state's entry actions. `since the start` after any action step
widens it to the whole run, which is how a scenario counts calls across several stimuli.

**What counts** is every behaviour reference the machine runs: a transition `effect:`, an `entryAction:`, an
`exitAction:`, a `doAction:` and the `initialEffect:`, in nested states at any depth, and each `ActionDef` that an
executable action performs (`PerformAction`), transitively, in the order they start. A `doAction:` counts when its
state is entered, because the interpreter runs a do activity to completion on entry; an interrupted do activity is not
modelled. `Given … is in state …` sets the state without running actions, so it records none.

**Names.** `<A>` is the reference as written in the machine, the qualified name it resolves to, or its basic name. A name
the machine never runs is an `error` that lists the actions it runs, so a misspelt name never passes `did not run`; a
basic name two actions share is an `error` that names both qualified names. A failing step lists the actions run in the
window with their counts. These steps are what kills a `remove-action` mutant of a behaviour reference in `mutate`.

**In a composite scenario** (a `TestCase` whose `subject:` is a composite part) the step names the part whose machine
ran the action:

```gherkin
Scenario: the controller opens the front door
  When ctl receives Go
  Then front is in state Open
  And ctl ran action Beep
  And front ran the actions UnlockBolt, RingBell in this order
  And back did not run action RingBell
  And front ran action LockBolt 2 times since the start
```

| Step | Holds when |
|---|---|
| `Then <part> ran action <A>` (`once`, `twice`, `<n> time[s]`) | that part's machine ran `<A>` in the window (exactly `n` times) |
| `Then <part> did not run action <A>` | that part's machine did not run `<A>` in the window |
| `Then <part> ran the actions <A>, <B>[, …] in this order` | each ran in that part's machine, in that sequence |

The window, `since the start`, names and failure messages are those above, for that part's machine; the window opens at
the same `When` step for every part. `<A>` resolves within the part's machine, so an action only another part runs is
an `error` listing the actions this part runs. Without a part, `Then action <A> ran` is judged on the one part whose
machine runs `<A>` (every named action, for an order); when two parts run it, which is the case for two parts of the
same definition, or no one part runs every action of an order, the scenario is an `error` that names the parts: write
the part. The composite keeps no order between the actions of different parts, so an order is always within one part.

### Strict mode

`simulate --strict` turns silent tie-breaking into errors, so a run that depends on document order cannot pass unnoticed:

* an event no transition accepts;
* two enabled transitions out of one state, even when both go to the same target (their effects or assignments can differ, and only one runs);
* two transitions in different parallel regions whose exit sets overlap, for example one region leaving the parallel state while another reacts to the same event; a deeper source preempting an ancestor's is a defined priority and is not reported;
* two transitions taken together that assign the same variable, since the final value would depend on where the regions sit in the file. This is reported even for commutative updates such as `n := n + 1`; give each region its own variable.

Without `--strict` document order decides and nothing is reported.

Deviations from SCXML, deliberately: no history, fork/join, `invoke`, external `send` or multi-event transitions (none exist in the SysML v2 model); typed, unit-checked expressions instead of ECMAScript; a virtual clock instead of delayed sends; an expression error stops the run instead of raising `error.execution`; equal-priority conflicts (including two regions' transitions that exit the same states, which only document order would rank) and unhandled events are reported in strict mode; change triggers are SysML v2 one-shot observations, not SCXML level-triggered eventless transitions; behaviour references (`effect: Pkg::Action`, `entryAction: Pkg::Action`) are recorded in the trace but not executed.
