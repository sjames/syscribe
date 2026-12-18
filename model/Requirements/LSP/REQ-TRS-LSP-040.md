---
type: Requirement
id: REQ-TRS-LSP-040
name: "VS Code shows the selected configuration in the status bar and validates all configurations"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-LSP-000]
breakdownAdr: Decisions::LSPServerADR
tags:
  - vscode
  - variability
---

The VS Code extension shall show the selected `syscribe.configuration` (or "whole model") in a
status-bar item and offer the commands "Syscribe: Select configuration" and "Syscribe: Validate all
configurations".

## Behavior

- Clicking the item runs "Select configuration": a quick pick of "whole model" and every
  Configuration of the model with its validation result, read through the standard
  `workspace/executeCommand` `syscribe.validateAllConfigurations`; choosing one updates the setting.
- "Validate all configurations" runs the same command and shows its summary line, writing each row
  to the Syscribe output channel.
- No custom protocol is used.
