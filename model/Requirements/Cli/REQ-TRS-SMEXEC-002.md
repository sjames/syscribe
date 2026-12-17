---
type: Requirement
id: REQ-TRS-SMEXEC-002
name: "Leaving a state cancels every timer of that activation, including one already due and still queued"
status: draft
reqDomain: software
reqClass: system
tags:
  - execution
  - state-machine
---

The state-machine interpreter shall treat an `after` timer as belonging to one activation of its source state (GH #512). This sharpens the time rule of REQ-TRS-SMEXEC-001 for timers that come due at the same instant.

- **Cancel on exit.** When a microstep exits a state, every `after` timer of that state is cancelled. This includes a timer that is already due and whose signal is waiting in the internal queue for its own microstep. Exits of the state's descendants, and of its ancestors when the transition leaves them, cancel their timers the same way. A queued `when` signal of an exited state is dropped too.
- **Re-entry arms afresh.** An external self-transition, or any transition that exits and re-enters the state, arms each timer again from the entry time. Two timers due at the same instant, one of which leaves the state, fire only that one. A signal from the earlier activation never fires after the re-entry, so no transition is taken twice at one instant and no timer is armed twice.
- **Internal transitions.** An internal transition neither exits nor enters, so it does not cancel or restart the state's timers. Its own `after` timer, if it has one, is re-armed when it fires. A state that is not exited, such as the parent of a state taking a self-transition, keeps its timers.
- **Coverage.** A timer counts as fired when its signal is dispatched, not when it comes due. A timer cancelled while its signal is queued counts as cancelled.
- **SCXML export.** `<cancel>` cannot recall a delayed event that is already in the external queue. So each entry increments a `gen_t<id>` datamodel counter, the `<send>` carries it as a `gen` parameter, and the timer transition is taken only when `_event.data.gen === gen_t<id>`.
