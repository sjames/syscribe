# simulate — run a state machine's scenarios, or a script, and print the trace

## SYNOPSIS
    syscribe simulate <TestCase|StateDef> [--scenario <title>] [--trace] [--record [--run <id>] [--config <C>]] [--all] [--coverage [--min-states <pct>] [--min-transitions <pct>] [--min-guards <pct>] [--min-nodes <pct>] [--min-edges <pct>]] [--strict] [--json]
    syscribe simulate <StateDef> --do "<script>" [--crosscheck <engine>] [--strict] [--json]

## DESCRIPTION
Lowers the state machine (see `syscribe help compile`) and runs a script on the
interpreter, which follows SCXML run-to-completion with the SysML v2 / KerML
change and time triggers. The clock is virtual: it moves only on `advance`.

Script commands, separated by `;`:

    send <event> [k=v ...]    inject an external event with payload fields
    advance <duration>        move the virtual clock, firing due `after` timers
    set <var>=<value>         write a variable from outside (an environment input)

    syscribe simulate Door --do "send Cmd::Open; advance 3 s; set level=5"

The trace lists every microstep: virtual time, cause (event, timer, change, done,
eventless), transition, states exited and entered, actions run and variables
changed. `--strict` makes an unhandled event and equal-priority conflicts errors: two enabled transitions out of one state (even to the same target), two transitions of different parallel regions whose exit sets overlap so that only document order would choose (a deeper source preempting an ancestor's is a defined priority, not a tie), and two transitions taken together that assign the same variable (the result would depend on region order).
`--json` in `--do` script mode prints {active, error, machine, machineHash, terminated, time, trace,
variables}; in scenario mode it prints {machineHash, verdicts:[{machine, scenario, status, steps,
testCase}]}, plus `coverage` with `--coverage`.

## SCENARIOS
A `TestCase` whose `subject:` is a state machine (else the single `StateDef` that satisfies the
requirements it verifies) is run from its Gherkin block. A machine argument runs every scenario
TestCase whose subject it is. The step vocabulary is closed; a step outside it is `E886` and an
`error` verdict, never skipped:

    Given <machine> is in state <state>          (also <region>/<state>, a dotted path)
    Given <variable> is <expression>
    When  <event> is injected [with <field> = <expression>[, ...]]
    When  <variable> becomes <expression>        (an environment change; may arm `when` triggers)
    When  <duration> elapse[s]
    Then  <machine> is in state <state>
    Then  <boolean expression over the variables>
    Then  action <A> ran                         (at least once)
    Then  action <A> did not run
    Then  action <A> ran <n> time[s]             (also `ran once`, `ran twice`; exactly that many)
    Then  the actions <A>, <B>[, ...] ran in this order
                                                 (each ran, in that sequence; others may run between)

An action step judges the actions run since the latest `When`: since the first of the latest
group of consecutive `When` steps (`And`/`But` after a `When` belong to it), so `When Open is
injected / And 2 s elapses / Then action RingBell ran` sees both. Before the first `When` it sees
the whole run, including the initial entry. Add `since the start` to any action step to judge
the whole run instead (`Then action Request ran 2 times since the start`). An action runs each
time the machine runs a behaviour reference: a transition `effect:`, an `entryAction:`,
`exitAction:`, `doAction:` or `initialEffect:`, at any depth of nested states, and every
`ActionDef` an executable action performs (`PerformAction`, transitively). A `doAction:` counts
when its state is entered: the interpreter runs a do activity to completion on entry.
`Given ... is in state` runs no action. `<A>` is the reference as written, its qualified name or
its basic name; a name the machine never runs is an `error` listing the ones it runs (so a typo
never passes `did not run`), and a basic name two actions share is an `error` naming both. A
failure lists what ran in the window with counts (GH #635). These steps kill `mutate`'s
`remove-action` mutants of behaviour references.

A sub-state or a transition with its own `appliesWhen:` (GH #649) is in the machine of the
products in which the condition holds: run with `--config <CONF>` (also with `--do`) to get that
product's machine. Without `--config` every such entry is in the machine, which is the behaviour of
no single product; a note on stderr says so.

A design value `{{Elem.attr}}` in a step line or an `Examples:` row, and in the machine's guards,
`after:` timers, effects and initial values, is replaced by the attribute's current value before
the step is parsed or the machine is lowered (under `--config`, the projected value): a number with
a known `unit:` as a quantity (`(600 ms)`), so write no unit after it. Titles keep the reference. A
reference that does not resolve is `E331`; the machine does not run (GH #590).

A feature-parameter placeholder `{{Features::F.p}}` in a step line or an `Examples:` row is replaced
under `--config` by the product's value, as in the machine and with the machine's unit rule (as
written: put the unit after it, `When {{Features::Mppt::GlobalScan.scanPeriodS}} s elapses`, or use
`|unit`). Titles keep it. Without `--config` the step keeps the placeholder and errors quoting it
and saying `reads feature parameter Features::F.p: run with --config <CONF>` (with the model's
Configurations when there are at most five; GH #611), as the machine does; `validate` checks the step at the parameter's default (GH #609). A step that
reads the same parameter as the machine changes with it, so it cannot catch a wrong value: keep a
scenario with an independent expected value.

A `TestCase` whose `subject:` is a composite `Part`/`PartDef` (parts that exhibit executable state machines,
joined by `connections:` and `bindingConnections:`) runs all the parts on one virtual clock. Its steps name the
part; `--coverage` reports each part as `<composite>.<part>` plus an aggregate (gates apply to every part):

    Given <part> is in state <state>
    Given <part>.<variable> is <expression>
    When  <part> receives <event> [via <port>] [with <field> = <expression>[, ...]]
    When  <part>.<variable> becomes <expression>
    When  <duration> elapse[s]
    Then  <part> is in state <state>
    Then  <boolean expression over <part>.<variable> names>
    Then  <part> sent <event> [via <port>]
    Then  <part> did not send <event> [via <port>]
    Then  <part> ran action <A>                  (also `ran once`, `ran twice`, `ran <n> time[s]`)
    Then  <part> did not run action <A>
    Then  <part> ran the actions <A>, <B>[, ...] in this order
    Given|When fault <id> is injected      (an FMEAEntry or FaultTreeEvent with an `injection:`)
    When  fault <id> is cleared            (a part that failed silent cannot be cleared)
    Then  <name> holds                     (a property named with `Where <name> is <expression>`)
    Then  within <duration>: <property>    (reached by then and kept to the end; or `within <d> <name> holds`)
    Then  always <property>                (also `from now on`; at every settled instant to the end)
    Then  never <property>

`within` runs the clock forward to its deadline, so later steps start from there. `always` and `never` are
checked from the step to the end of the scenario.

A part's action step judges the actions that part's machine ran, with the window, `since the start`, names and
messages of the single-machine action steps above; `<A>` resolves within that part's machine, so an action only
another part runs is an `error` listing the ones this part runs. Without a part (`Then action <A> ran`, `Then the
actions <A>, <B> ran in this order`) the step is judged on the one part whose machine runs every named action; when
two parts run it (two parts of the same definition, say) or no one part runs them all, the scenario is an `error`
naming the parts: write the part (GH #635). These steps kill `mutate`'s `remove-action` mutants of a part's machine.

A composite scenario may name a property under `Feature:`/`Background:` (every scenario), under `Rule:` (the
scenarios of that rule) or in a scenario: `Where <name> is <expression>`, followed by `Except under <fault>
[and <fault>...]: <expression>` clauses that replace it while every listed fault is injected (a campaign set or a
`fault ... is injected` step). An `Except under` belongs to the nearest `Where` before it. A scenario's `Where`
replaces a feature's or rule's property of the same name; naming one twice in the same scope is E886, and so are
properties in a state-machine or action TestCase, where nothing would judge them. Of several applicable clauses
the one covering the others is used; if none does, the scenario is an error ("no applicable degraded clause").
A clause counts only when the full property fails and the clause holds: a passing scenario that needed one says
so ("held in a degraded clause"). `never` always judges the full property, since a weaker one would make it
stricter. In a Scenario Outline a property may use `<column>` placeholders; it is checked once each row fills
them in. A Gherkin description line that begins with `Where` is read as a property.

`And`/`But` continue the previous keyword. `Scenario Outline` with `Examples:` expands to one
scenario per row, named `<title> [row N]`. A scenario is `pass`, `fail` (a Then did not hold,
with expected and actual) or `error` (a run error, an unknown state, an unusable step).
`Given ... is in state` sets the state directly without running actions.

`--record` writes the verdicts into the results sidecar as session-log evidence (an outline's own
title carries the worst of its rows; verdicts of scenarios this run did not cover are kept) and the
traces under `.syscribe/traces/`; `--run` adds them to the run history, `--config` records them for
a Configuration. `--run` and `--config` are accepted without `--record` but then have no effect:
nothing is recorded, silently.

## COVERAGE
`--coverage` (with a machine and `--all`, or a TestCase) reports what the scenarios exercised, merged
per machine: states entered; transitions taken (the uncovered ones listed by trigger and guard);
transition pairs (consecutive transitions through a state); guard and `when` conditions (each atomic
condition seen both true and false, plus a unique-cause MC/DC demonstration for expressions with
several conditions); timers (each `after` both fired and cancelled); and requirements verified by a
TestCase all of whose scenarios passed. The report states its basis: scenarios run, machine hash,
Configuration, tool version. `--min-states`, `--min-transitions` and `--min-guards` (percent) exit 2
when missed.

## OPTIONS
    --scenario <title>   Run one scenario (or all rows of one outline).
    --all                Run every scenario TestCase of the machine (the default for a machine).
    --do "<script>"      Script mode: send / advance / set commands.
    --crosscheck <eng>   Script mode: compare an external SCXML engine (see `syscribe help export-scxml`).
    --trace, --record, --run, --config, --coverage, --min-states, --min-transitions,
    --min-guards, --min-nodes, --min-edges, --strict, --json   as described above.

## ACTIONS
An `ActionDef` is run the same way (see REQ-TRS-ACTEXEC-001). Script mode: `set <name>=<value>`
(an input parameter or variable), `run`, `send <event> [k=v ...]`, `advance <duration>`. Scenario
vocabulary for an action subject: `Given <name> is <expression>`, `When the action runs`,
`When <event> is injected [with ...]`, `When <name> becomes <expression>`, `When <duration> elapses`,
`Then <boolean expression>` over parameters, variables and outputs, `Then <node> ran`,
`Then <node> did not run`, `Then the action completed | is waiting | terminated`. Coverage reports
nodes fired, successions taken, decision branches, loops run zero and at least once, and guard and
condition coverage with MC/DC; gates `--min-nodes`, `--min-edges`, `--min-guards`.

## EXIT STATUS
0 ran, or every scenario passed · 1 usage or bad script · 2 lowering diagnostic, run error or a scenario that did not pass.
