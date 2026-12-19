---
id: TC-ET-002
type: TestCase
name: "Camera frame rate"
status: active
testLevel: L4
appliesWhen: Features::Camera
verifies: [REQ-ET-002]
---

```gherkin
Feature: camera frame rate

  Scenario: Frames arrive at 30 per second
    Given the camera is streaming
    Then 30 frames arrive each second
```
