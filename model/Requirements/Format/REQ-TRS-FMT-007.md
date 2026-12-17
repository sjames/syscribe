---
type: Requirement
id: REQ-TRS-FMT-007
name: "A case, analysis, verification or use case may carry the ActionDef action-flow fields"
status: draft
reqDomain: software
reqClass: system
tags:
  - format
  - action-flow
---

`CaseDef`/`Case`, `AnalysisCaseDef`/`AnalysisCase`, `VerificationCaseDef`/`VerificationCase` and
`UseCaseDef`/`UseCase` shall accept the `ActionDef` action-flow fields `subActions:`, `controlNodes:`
and `successionConnections:` (spec §8.7, §8.12.1):

1. The fields raise no `W047` on any of these types.
2. They are checked as on an `ActionDef`: an unknown sub-action or control-node kind is `E117`, a
   sub-action key its kind does not define is `W938`, an unresolved step type is `E115`, and a
   succession endpoint that names no step, control node, parameter, `start`, `done` or child element
   of the case is `E116`.
3. A case is never executable: the executable-action checks (`E883`, `E884`, `E887`) do not apply to
   it, whatever steps it carries.
4. `start`, `done` and a child element are valid `E116` endpoints on an `ActionDef`/`Action` too.

## Rationale

Owner decision Q2 of GH #581: the action flow of a SysML v2 case body (`first start;`, `then action
a;`, `fork`/`join`, `then done;`) had no field to land in and was counted in `W543`. The spec's own
§8.12 case examples already showed `subActions:` on a case. Reusing the `ActionDef` schema gives the
flow a field without a second grammar, and keeps the flow out of the executor.
