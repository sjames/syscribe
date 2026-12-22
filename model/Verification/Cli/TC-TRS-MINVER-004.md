---
id: TC-TRS-MINVER-004
type: TestCase
testLevel: L2
status: active
name: "Verify the crates share one version, a -dev build satisfies its release's minVersion, and the release workflow checks the tag."
verifies:
  - REQ-TRS-MINVER-003
sourceFile: repo:crates/syscribe/tests/release_version.rs
testFunctions:
  - every_crate_and_the_lockfile_carry_one_version
  - a_prerelease_build_satisfies_the_minimum_of_its_release
  - the_release_tag_check_accepts_only_the_exact_release_version
  - the_release_process_documents_the_dev_step_and_the_tag_check
---

```gherkin
Feature: Development versions and release tags (TC-TRS-MINVER-004)

  Scenario: One version
    Then the four crates and Cargo.lock carry the same version

  Scenario: A -dev build satisfies its release
    Given a model whose minVersion is the core version of the running binary
    Then it loads, and the next patch version is refused

  Scenario: The tag check
    Given the release tag check script
    Then tag v0.67.0 passes for crate version 0.67.0
    And it fails for 0.67.0-dev and for a different version
    And the release workflow runs it and sets SYSCRIBE_BUILD_COMMIT

  Scenario: Documented
    Then docs/releases/process.md describes the post-release -dev step and the tag check
```
