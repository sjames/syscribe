---
type: Requirement
id: REQ-TRS-REQLINT-008
name: "The req-lint and glossary commands and the read-only MCP req_lint and glossary tools report the lint and the glossary as text and JSON"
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

Syscribe shall provide `req-lint [<targets>] [--status] [--enable] [--only] [--show-waived] [--ears] [--json] [--deny]`, `glossary [list | show <term> | uses <term> | candidates] [--json]`, and the read-only MCP tools `req_lint` and `glossary` returning the same data (`ADR-SYS-REQLINT-001` D7).

## Behavior

1. {#targets} **Targets.** A target is a requirement id, qualified name or package; none means every native Requirement.
2. {#exit} **Exit.** `req-lint` exits 0 when it ran, 1 on a usage error or a malformed `[reqLint]` table, and 2 when a `--deny` code is found unwaived.
3. {#json} **JSON.** `req-lint --json` prints rows `{id, file, line, col, item, code, matched, sentence, message, waived, ears, status}`; with `--ears` an object `{findings, sentences, earsCounts}`.
4. {#glossary} **Glossary.** `list` prints every Term; `show` finds a term by name, synonym, acronym, id or avoided word; `uses` lists the requirements that use it with their locations; `candidates` lists the undefined acronyms and vague words the lint flags, counted by requirement.
5. {#mcp} **MCP.** `req_lint` and `glossary` are annotated read-only and write nothing.
