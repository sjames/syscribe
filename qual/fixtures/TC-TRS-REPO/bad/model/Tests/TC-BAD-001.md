---
type: TestCase
id: TC-BAD-001
name: Verifies a peer part
status: draft
testLevel: L2
verifies: [Sensing::Board]
verifiesElement: [REQ-SEN-001]
---
```gherkin
Feature: Bad
  Scenario: bad
    Given a wrong target
    Then E104 and E129
```
