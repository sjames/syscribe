---
type: Part
name: flashlight
features:
  - name: onOffCmdPort
    type: Port
    typedBy: OnOffCmdPort
    isConjugated: true
  - name: lightPort
    type: Port
    typedBy: LightPort
performs:
  - illuminateRegion
---

The flashlight.
