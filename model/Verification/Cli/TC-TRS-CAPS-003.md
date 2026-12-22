---
type: TestCase
id: TC-TRS-CAPS-003
name: "Every version string names the build, and every recorded version is the same string"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/build_identity.rs
verifies:
  - REQ-TRS-CAPS-003
testFunctions:
  - version_prints_the_cargo_version_with_the_build
  - capabilities_reports_the_build
  - mcp_lsp_and_export_record_the_same_version_string
  - min_version_ignores_build_metadata
  - a_build_without_git_takes_the_commit_from_the_fallback_sources
tags:
  - cli
  - release
---

```gherkin
Feature: Build identity (TC-TRS-CAPS-003)

  Scenario: --version names the build
    When syscribe --version, -V and version run
    Then each prints "syscribe <cargo version>" followed by "+<8 hex>" and optionally ".dirty", or nothing when no commit is known

  Scenario: capabilities reports the build
    When syscribe capabilities --json runs
    Then build has commit (40 hex or null), dirty, release and source
    And release is true only for a version with no pre-release built from a clean tree

  Scenario: One string everywhere
    Then the MCP serverInfo, the LSP serverInfo and export --resolved meta carry the --version string

  Scenario: Comparisons ignore build metadata
    Given a model whose minVersion is the core version with build metadata
    Then it loads

  Scenario: No .git
    Given no git checkout
    Then the commit comes from SYSCRIBE_BUILD_COMMIT, then .cargo_vcs_info.json, then the export-subst file
    And an unexpanded export-subst file or a malformed value yields no commit
```
