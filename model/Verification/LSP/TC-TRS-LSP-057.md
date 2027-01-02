---
type: TestCase
id: TC-TRS-LSP-057
name: "The VS Code extension serves .sysml and .kerml files and activates in a workspace that holds one"
status: active
testLevel: L2
sourceFile: repo:editors/vscode/src/test/unit/documents.test.ts
verifies:
  - REQ-TRS-LSP-054
tags:
  - vscode
  - sysmlv2
---

Run with `npm run pretest && npm run test:unit` in `editors/vscode/`.

```gherkin
Feature: The VS Code extension serves SysML text (TC-TRS-LSP-057)

  Scenario: The selector covers Markdown, .sysml and .kerml files
    Then the document selector has the markdown language and the patterns **/*.sysml and **/*.kerml, all on disk
    And it names no sysml language id

  Scenario: A change of any model file kind is watched
    Then the watched file pattern covers md, sysml and kerml

  Scenario: The extension activates in a workspace with SysML text
    Then package.json lists onLanguage:markdown and workspaceContains:**/*.sysml as activation events
```
