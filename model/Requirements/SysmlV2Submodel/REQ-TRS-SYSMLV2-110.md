---
type: Requirement
id: REQ-TRS-SYSMLV2-110
name: "Body members sysml-v2-parser 0.62 parses are read into their Syscribe target or counted, never dropped"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-000]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - ingestion
---

Ingestion of a `sysmlSubmodel` package shall read each of the following members, which
`sysml-v2-parser` 0.62 parses, into the Syscribe construct named, such that `export-sysml` writes it
back as text that ingestion reads to the same elements and fields (GitHub #577):

1. **State bodies.** A part, attribute, item, port, occurrence, connection, interface, allocation,
   flow, view, rendering, action, constraint or requirement usage, or an `in`/`out` feature, in the
   body of a `state def` or `state` usage element is that element's child element, as in a part body.
2. **Packages in bodies.** A `package`/`library package` in an action, part, state, occurrence or
   requirement body is a `Package` owned by that element; its package-level `satisfy` statements are
   lifted as at the top level.
3. **Behavioural and case variants.** `variant action`, `variant requirement`, `variant state`,
   `variant calc`, `variant constraint` and a variant case, analysis, verification or use case usage are
   the usage its kind gives, with `isVariant: true` and `variantOf:` the variation. A bare
   `variant name;` naming a usage declared in the same variation body, before or after it, marks
   that usage `isVariant: true` with `variantOf:` the variation and creates no element (GitHub #613).
4. **Loop names.** `action n while …`, `action n loop …` and `action n for …` are a `LoopAction`
   named `n` (not `while_1`, `loop_1`, `for_1`).
5. **Case bodies.** An action, calc, attribute, part, requirement, flow or case usage, an `in`/`out`
   feature and an `attribute def` in a case, analysis, verification or use case body is the case's
   child element.
6. **Occurrence bodies.** A port, attribute, part, item, occurrence, state, connection or named flow
   usage, a keyword-less feature and a package in an `occurrence def`/`occurrence` body are its
   children, and a `perform` in an `OccurrenceDef`/`Occurrence` body is a `performs:` entry.
7. **Connection bodies.** The `end` features of a `connection def` are its `ends:`; a part or
   occurrence usage in a `connection def` or named `connection` body is its child.
8. **View bodies.** A view, rendering or viewpoint usage in a view body is the view's child.

Every other member of these bodies, and each of the following, shall be counted in the file's `W543`
under its own kind and not dropped silently: a usage in a sub-state (`sub-state member`); a
succession, `ref` usage or `assert constraint` in a state body (since GH #581 a named kindless `ref` is an
`isReference` attribute wherever it appears, `REQ-TRS-SYSMLV2-113`); `variant perform` (`variant perform`);
a bare `variant name;` naming no usage of the variation, or a qualified path (`variant reference`),
and the body of a bare `variant name { … }` (`variant reference body`); a `references`/`crosses` clause on a step, `perform`,
loop-node, guarded-succession, anonymous flow, subject, `end` or enumeration-literal declaration (`reference
subsetting`, `cross subsetting`); the end-feature names of `allocate x ::> a to y ::> b` (`allocation
end name`) and the ends of an n-ary `allocate` (`n-ary allocation end`); an action-body statement in a
case body (`case action member`; since GH #581 the case's `subActions:`/`controlNodes:`/
`successionConnections:`, `REQ-TRS-SYSMLV2-113`), a case's `return` member and result expression (`case return
member`, `case result expression`); a feature, nested constraint, `require`, return declaration or
alias in a constraint body (`constraint body member`; since GH #581 a feature and a named nested constraint
are the constraint's children, `REQ-TRS-SYSMLV2-112`) and an action-body statement there (`constraint
action member`); a member of a flow or allocation body (`occurrence body member`, `end feature`,
`flow`, …); a `ref`, `connect`, `succession` or `assert constraint` in a connection body; and a `ref`
or alias in a view body. On a usage that becomes an element, reference and cross subsetting are its
`references:`/`crosses:` fields since GH #580 (`REQ-TRS-SYSMLV2-111`); they stay counted where the
declaration becomes an entry.
