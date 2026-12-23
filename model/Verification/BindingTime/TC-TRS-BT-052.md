---
type: TestCase
id: TC-TRS-BT-052
name: "A guard carries its rule as a normalised expression tree over the open items only"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/runtime_guards.rs
verifies:
  - REQ-TRS-BT-051
tags:
  - variability
  - binding-time
  - generators
---

```gherkin
Feature: The guard expression

  Scenario: Feature rules and the aconfig constraint
    Then the requires guard is implies(feature FEAT-UAV-GEOFENCE, feature FEAT-UAV-TELEM)
    And the excludes guard is not(and(feature FEAT-UAV-LEGACY, feature FEAT-UAV-TELEM))
    And PC-UAV-GEOFENCE-RATE at CONF-UAV-DEPLOY-001 is implies(feature FEAT-UAV-GEOFENCE, cmp >= (param FEAT-UAV-TELEM.rateHz, lit 5))

  Scenario: Closed items are substituted and simplified
    Given A.x bound to 40 at compile and B.y open
    Then the guard of A.x + B.y <= 100 is cmp <= (param B.y, lit 60) and names no A.x
    And the or-group of a selected Sensors is count(Lidar, Radar) with min 1 and max null

  Scenario: Derived parameters, units, inexpressible
    Then B.total <= 150 with total derivedFrom y * 2 is cmp <= (arith * (param B.y, lit 2), lit 150)
    And B.d <= 2 km with d declared in m is cmp <= (param B.d, lit 2000)
    And max(B.y, 3) <= 50 has expr null and a reason naming max

  Scenario: Published schema
    Then every request validates against syscribe schema generator-request
    And a node outside the closed set does not validate
    And the schema version is no longer 2.0
```
