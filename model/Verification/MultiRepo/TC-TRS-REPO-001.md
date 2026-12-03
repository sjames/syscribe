---
id: TC-TRS-REPO-001
type: TestCase
testLevel: L3
status: active
name: "Verify the composed read-only peer view: no finding on a peer file, no clash with a same-named peer package, a peer-internal defect stays the peer's, writes refuse peer elements"
sourceFile: repo:qual/tests/tc/TC-TRS-REPO-001.sh
verifies:
  - REQ-TRS-REPO-001
---

Fixture `qual/fixtures/TC-TRS-REPO/`: peer `sensing` (with its own root package, a `Products`
package named like the local one, and a broken `Broken.md`) mounted into `clean`.

```gherkin
Feature: Composed read-only view of peer repositories

  Scenario: a composition with clashing peer package names is clean
    Given the clean hub mounting the sensing peer
    When the tool validates the model
    Then no error is reported
    And no finding names a peer file

  Scenario: a peer-internal defect is not reported by the composing model
    Given the peer element Broken with an unresolved typedBy
    When the tool validates the composing model
    Then no finding mentions NoSuchThing

  Scenario: a writing command refuses a peer element
    Given the peer requirement REQ-SEN-001
    When set REQ-SEN-001 status=draft is run on the composing model
    Then the command exits non-zero
    And the peer file is unchanged
```
