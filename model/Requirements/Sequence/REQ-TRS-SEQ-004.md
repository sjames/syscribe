---
type: Requirement
id: REQ-TRS-SEQ-004
name: "Sequence fragments: opt, alt with else operands, break, par and decision alternatives"
status: draft
reqDomain: software
reqClass: system
tags:
  - diagram
  - sequence
---

A derived Sequence diagram shall draw the control structure of the behaviour as UML combined fragments, each operand after the first separated by a dashed divider labelled with its guard (GH #365, item 3).

## Behavior

- An `IfAction` with an `else:` branch is an `alt` fragment labelled `[condition]` whose `else` branch is a second operand labelled `[else]`, drawn as an `operand` node (a child of the fragment) whose top edge is the divider.
- An `IfAction` without `else:` is an `opt` fragment labelled `[condition]`.
- An `IfAction` without `else:` whose `then:` ends with a `TerminateAction` is a `break` fragment labelled `[condition]`.
- A `LoopAction` stays a `loop` fragment labelled with its guard. A `LoopAction` with `isParallel: true` is still a `loop` fragment, with no `par` around it, labelled `[parallel]` followed by its guard (`[parallel] [n < 4]`, or `[parallel]` alone); the text writers write it `loop [parallel] <guard>` (PI-SEQ-365#Q4). `isParallel` is a field of a `LoopAction` (no `W938`).
- A `ForkNode` (in `controlNodes:` or `subActions:`) with two or more successions to sub-actions is a `par` fragment named by the fork: one operand per branch, a branch being the sub-actions reached from its first step through `successionConnections:` up to a control node, and not reached from another branch. The fragment sits where its earliest step falls in execution order.
- A `DecisionNode` with two or more successions to sub-actions is an `alt` fragment with one operand per branch, labelled by the succession's `guard:` (`[else]` for `else`), built the same way.
- A succession through a control node orders the steps on either side of it (`a → fork → b` puts `a` before `b`).
- Fragments nest as their actions do. The PlantUML and Mermaid writers emit the fragments of a derived Sequence diagram (`alt`/`else`/`end`, `opt`, `loop`, `break`, `par` with `else` in PlantUML and `and` in Mermaid), ordered by the fragments' and messages' rows; a hand-listed diagram's output is unchanged.
- A diagram with no `IfAction` and no fork or decision with two branches is unchanged.
