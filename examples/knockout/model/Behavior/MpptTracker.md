---
type: StateDef
name: MpptTracker
subStates:
  - name: Tracking
    isInitial: true
    transitions:
      - {target: Scanning, accept: {after: "600 s"}}
  - name: Scanning
---

Tracks the maximum power point and starts a global scan periodically. The period is written as a number
here instead of being read from the scan-period parameter: a product that binds another period still
scans at this one.
