---
type: InterfaceDef
testExempt: "worked example of the AIDL stub generator; the generated interfaces are tested in the service implementations"
name: INavigationService
operations:
  - name: startGuidance
    doc: Start guidance to dest; returns false when no route was found.
    parameters:
      - {name: dest, typedBy: Interfaces::com::example::car::nav::Waypoint, direction: in}
    returnType: ScalarValues::Boolean
  - name: stopGuidance
    parameters: []
  - name: notifyMediaState
    doc: Tell navigation what the media player is doing, so voice prompts can duck it.
    isAsync: true
    parameters:
      - {name: state, typedBy: Interfaces::com::example::car::media::PlaybackState, direction: in}
---

Turn-by-turn navigation service of the head unit.
