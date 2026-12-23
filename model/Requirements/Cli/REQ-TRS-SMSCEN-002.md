---
type: Requirement
id: REQ-TRS-SMSCEN-002
name: "A state-machine scenario states which actions ran, how many times and in which order"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - execution
  - state-machine
---

The executable step vocabulary of a state-machine scenario (`REQ-TRS-SMSCEN-001`) shall include `Then` steps that state whether an action ran, how many times it ran and in which order a list of actions ran, so that a scenario can detect a missing effect, entry, exit or do action and `mutate` can kill a `remove-action` mutant (GH #635).

1. {#forms} **Forms.** `Then action <A> ran`, `Then action <A> did not run`, `Then action <A> ran <n> time[s]` (also `ran once`, `ran twice`), and `Then the actions <A>, <B>[, …] ran in this order`. Each form shall accept the suffix `since the start`. Each form shall be a `Then` step; a `Given` or `When` form, a count that is not a non-negative integer, an order list with fewer than two actions, and an empty action name shall be `E886`.
2. {#window} **Window.** Without `since the start`, a step shall count the actions run since the first `When` step of the latest group of consecutive `When` steps (`And`/`But` continue a `When`); before the first `When` of a scenario the window shall be the whole run, including the actions of the initial entry. With `since the start` the window shall be the whole run.
3. {#kinds} **What runs.** A run of an action shall be recorded each time the machine runs a behaviour reference: a transition `effect:`, an `entryAction:`, an `exitAction:`, a `doAction:` (recorded when its state is entered, because the interpreter runs a do activity to completion on entry), an `initialEffect:`, at any depth of nested states, and each `ActionDef` that an executable action performs, transitively, in the order the performing action starts them. `Given <machine> is in state <state>` sets the state without running actions and shall record none.
4. {#names} **Names.** `<A>` shall match a recorded action when it equals the reference as written in the machine, the qualified name it resolves to, or a trailing `::`-separated part of that qualified name. A name that matches no action the machine or its performed actions can run shall end the scenario in an `error` that lists the actions the machine can run. A name that matches two or more distinct qualified names shall end the scenario in an `error` that lists those qualified names.
5. {#order} **Order.** `the actions <A>, <B>, … ran in this order` shall hold when each listed action ran in the window and the listed actions occur in the window in the listed sequence; other actions may run between them.
6. {#verdict} **Verdict.** A step that does not hold shall make the scenario `fail` with a message that names the window and lists the actions run in it with their counts.
7. {#capability} **Capability.** The step forms shall be registered as the model-format capability `actionRanSteps`, detected in the scenarios of a `TestCase`.
