---
type: Requirement
id: REQ-TRS-SETGEN-002
name: "set adds to and removes from a TestPlan's configurations, testCases and runsOn, checking the entry's type"
status: approved
reqDomain: software
reqClass: system
tags:
  - cli
---

`set` shall change the lists of a `TestPlan` with the checks and attribution of any other `set` edit (GH #537).

1. {#fields} `configurations`, `testCases` and `runsOn` are list fields of `set`: `set <TP> configurations.add <CONF>`, `set <TP> testCases.add <TC>`, `set <TP|TC> runsOn.add <TestEnvironment>`.
2. {#type} `.add` refuses, with nothing written, an entry that does not resolve or resolves to an element of another type (`configurations` lists Configurations, `testCases` TestCases, `runsOn` TestEnvironments), and the field on an element of a type that does not have it. An entry already listed is a no-op.
3. {#remove} `<list>.remove <value>` removes an entry from any list field of `set`, keeping every other line; an emptied list becomes `[]`, and an entry that is not listed is a no-op.
4. {#attribution} `--by`, `--reason`, `--commit` and `--dry-run` apply as for every `set` edit.
