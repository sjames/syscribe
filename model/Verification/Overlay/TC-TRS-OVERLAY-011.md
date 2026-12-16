---
type: TestCase
id: TC-TRS-OVERLAY-011
name: "import-reqif writes read-only base files, seeds overlays, rewrites on update, and prunes without touching overlays"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/reqif_import.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-010
---

```gherkin
Feature: import-reqif into an imported package

  Scenario: A first import creates an imported package with seeded overlays
    When I run "import-reqif oem.reqif --into Imported --class system --domain software"
    Then Imported/_index.md has importedFrom: reqif
    And every base file holds only source-owned fields, including origin {document, importedAt}
    And each new requirement has an overlay with status: draft, reqClass: system, reqDomain: software and a baseHash
    And validate exits 0

  Scenario: Re-import of a changed text rewrites the base only
    Given "set REQ-IMP-001 status=approved" was run
    When the object's text changes in oem.reqif and I run "import-reqif oem.reqif --into Imported --update"
    Then the base of REQ-IMP-001 is rewritten from the source in full
    And its overlay is byte-identical apart from the status set before
    And validate raises W570 on that overlay
    And REQ-IMP-001 keeps its id

  Scenario: A base edited locally is fully rewritten
    Given the base body of REQ-IMP-002 was extended with a heading by hand
    When I run "import-reqif oem.reqif --into Imported --update"
    Then the base body equals the source text

  Scenario: An object removed from the source
    Given object 4522 (REQ-IMP-002, the highest id) is removed from oem.reqif
    When I run "import-reqif oem.reqif --into Imported --update"
    Then REQ-IMP-002 is reported as missing in source and its base is kept
    When I run it again with --prune
    Then the base of REQ-IMP-002 is deleted
    And its overlay remains and validate raises E570 on it
    When a new object 4530 is added and I run the import again
    Then it is not given the id REQ-IMP-002
    And "next-id REQ-IMP" does not return REQ-IMP-002

  Scenario: The extRef join is scoped to the imported package
    Given packages ImportedA and ImportedB, both imported, each from a document with foreign id 100
    When both documents are re-imported with --update into their own package
    Then each package keeps its own base file for foreign id 100

  Scenario: Importing into a non-imported package is unchanged
    Given an existing package Legacy without importedFrom
    When I run "import-reqif oem.reqif --into Legacy"
    Then the files written equal golden output recorded before the feature
```
