---
type: TestCase
id: TC-TRS-LSP-053
name: "A new author's session with a requirement, end to end over stdio: diagnostics before saving, completion, a quick fix, the hierarchies, a configuration switch and the explained hover"
status: active
testLevel: L4
sourceFile: repo:crates/syscribe/tests/lsp_session_e2e.rs
testFunctions:
  - a_new_author_s_session_with_a_requirement_end_to_end
verifies:
  - REQ-TRS-LSP-000
tags:
  - lsp
  - editor
---

The system-level test of the language server (GH #380). One `syscribe lsp` process is spawned over
stdio, as an editor spawns it, on a copy of the shared fixture model, and driven through one session
with the client capabilities VS Code declares. Each step uses only standard LSP methods
(`ADR-SYS-LSP-001`); the model's files are compared before and after, so the server writes nothing.

```gherkin
Feature: Editing a requirement in an LSP editor

  Scenario: a new author's session with a requirement, end to end
    Given a copy of the fixture model and syscribe lsp started over stdio
    When the client initializes with the capabilities VS Code declares
    Then the server advertises code action resolve, the type and call hierarchies, hover and completion
    When the author opens REQ-FX-003
    Then its W300 diagnostic is a warning linked to the rule reference anchor #w300
    When the author types a malformed id without saving
    Then an E006 error is published and the file on disk is unchanged
    When the author restores the id
    Then the E006 clears
    When the author asks for completion on a new frontmatter line
    Then the requirement's missing keys are offered as snippets and keys already set are not
    When the author mistypes the status and picks "Set status to draft"
    Then the action is listed without an edit, resolved with one, and applied to the buffer it clears E007
    When the type hierarchy is asked on REQ-FXCHILD-001 and on the PartDef Derived
    Then the supertypes are REQ-FXPARENT-001 and Base
    When the call hierarchy is asked on REQ-FX-001
    Then TC-FX-001 calls it through verifies, and TC-FX-001's outgoing call is REQ-FX-001
    When the configuration CONF-FX-001 is selected
    Then the satellite-only requirement shows only the "not active in CONF-FX-001" hint, tagged Unnecessary
    And selecting the whole model again removes the hint
    When the author hovers the requirement's id line
    Then the hover explains W300 with its rule link and the quick fixes offered for it
    When the client shuts the server down
    Then the server exits 0 and no file of the model was written
```
