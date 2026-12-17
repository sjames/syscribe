---
type: TestCase
id: TC-TRS-SUS-LINKS-102
name: "Baselines of plugin, annotated-source and SysML v2 elements are kept on the anchor and compared"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/suspect_element_baselines.rs
tags:
  - traceability
  - suspect-links
  - cli
verifies:
  - REQ-TRS-SUS-LINKS-009
---

For each kind of element without a file of its own — a stdio plugin's (the AIDL example,
skipped without `python3`), an annotated-source package's, a SysML v2 submodel's and a
`FeatureModel` sheet's `featureTree:` entry — a baseline is accepted, stored on the anchor
under `elementBaselines:` and compared by `validate`.

```gherkin
Feature: Baselines of elements without a file of their own

  Scenario: An accepted baseline goes to the anchor and drift raises W090
    Given an element emitted under a foreignFormat, annotationFormat or sysmlSubmodel package, or a featureTree entry
    When suspect accept is run for one of its links
    Then the anchor holds elementBaselines for the element's qualified name
    And validate reports no W090
    When the link target is edited
    Then validate reports W090 for the element

  Scenario: An edit elsewhere does not make the link suspect
    Given a baselined link of such an element
    When a part of the source outside the target is edited
    Then validate reports no W090

  Scenario: --all-unbaselined never overwrites an existing entry
    Given an elementBaselines entry with a stale hash
    When suspect accept --all-unbaselined is run
    Then the stale entry is unchanged and W090 is still reported

  Scenario: An entry for a qualified name that no longer exists warns
    Given elementBaselines keyed by a qualified name nothing is emitted under
    When validate is run
    Then W097 is reported on the anchor

  Scenario: elementBaselines elsewhere is unrecognized
    Given elementBaselines on an ordinary package
    When validate is run
    Then W047 is reported

  Scenario: The MCP tools follow the same path
    Given an MCP server on such a model
    When suspect_accept is committed for an element's link
    Then the anchor holds the entry and suspect_list no longer lists the link as unbaselined
```
