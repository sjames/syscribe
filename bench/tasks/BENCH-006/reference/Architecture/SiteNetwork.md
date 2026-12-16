---
type: PartDef
name: SiteNetwork
status: draft
features:
  - name: node
    type: Part
    typedBy: Architecture::SensorNode
  - name: sw
    type: Part
    typedBy: Architecture::Switch
  - name: gw
    type: Part
    typedBy: Architecture::Gateway
connections:
  - from: node.eth
    to: sw.downlink
  - from: sw.uplink
    to: gw.lan
---

The site network.
