---
type: Requirement
id: REQ-TRS-REQLINT-010
name: "The requirement lint and the glossary are discoverable from templates, help, explain, the agent guide, the documentation and a worked example"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-REQLINT-001]
breakdownAdr: ADR-SYS-REQLINT-001
tags:
  - requirements
  - requirement-lint
---

The requirement lint and the glossary shall ship with `template Term` and `template Glossary`, `help Term`, `help Glossary`, `help req-lint` and `help glossary`, hits for `help --search` on glossary, vague and EARS, a `help tasks` entry, an `explain` text and catalogue row for every code `W110`–`W119` and `E130`–`E132`, agent-guide text when `[reqLint]` is present, a format-specification section, a model-guide page and a worked example under `examples/requirement-lint/`.
