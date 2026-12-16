---
type: Action
name: illuminateRegion
subActions:
  - name: sendOnOffCmd
    parameters:
      - name: onOffCmd
        typedBy: OnOffCmd
        direction: out
  - name: produceDirectedLight
    parameters:
      - name: onOffCmd
        direction: in
      - name: light
        typedBy: Light
        direction: out
  - name: reflectLight
    parameters:
      - name: light
        typedBy: Light
        direction: in
flowConnections:
  - name: onOffCmdFlow
    from: sendOnOffCmd.onOffCmd
    to: produceDirectedLight.onOffCmd
  - name: lightFlow
    from: produceDirectedLight.light
    to: reflectLight.light
successionConnections:
  - after: sendOnOffCmd
    before: produceDirectedLight
  - after: produceDirectedLight
    before: reflectLight
---

Illuminating a region: switch on, emit light, reflect it.
