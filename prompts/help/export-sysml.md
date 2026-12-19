# export-sysml — export the model as SysML v2 textual notation

## SYNOPSIS
    syscribe -m <root> export-sysml [<package-qname>] [--out <file|dir>]

## DESCRIPTION
One-way, lossy export of native Syscribe elements to SysML v2 textual notation
(ADR-SYS-SYSMLV2-002). Package directories become nested `package`s; part, port,
attribute, connection, interface, item and requirement definitions/usages are rendered
with `:>` (supertype or usage subsets), `:>>` (redefines), `:` (typedBy), `[n]`
(multiplicity), `doc /* */` (body), `satisfy` (satisfies; a package-level
`satisfy R by X;` for non-part elements), `verify` (verifies on requirements) and
`= 5 [kg]` (inline attribute value with unit). A string value is written unquoted only when it
parses as an expression and every bare name in it is a name in the model (`n * 2` beside a feature
`n`); any other string is a double-quoted, escaped string literal (`Cdd_Gateway.h` is
`"Cdd_Gateway.h"`), and an enumeration literal's metadata is written in its body. Constraint/calc elements carry their
parameters and expression text. ActionDef/Action and StateDef/State bodies (sub-actions, control nodes, successions, loops/if; entry/do/exit, substates, transitions) are written as the statements ingestion reads back; an entry it would not read back identically is a `// ... not exported (<reason>)` comment, never an approximation (a succession whose endpoint step was not exported is commented too). `if`/`while`/`loop`/`for`/`assign`/`terminate` entries with a hand-chosen name are written as `action <name> { <stmt> }`, and compound units as `[N*m]`. `via`/`to`, payload-less `trigger`, `referent` and `loopKind: until` are native `accept`/`send`/`assign`/`loop … until` syntax; an operation call (`operation:` on a SendAction/PerformAction) is the step typed by the operation with its arguments as `in` bindings (`action latch : Sup::enterFault { in reason = 7; }`), a payload-less `after:` is `action n accept after 2 [s]`, and a LoopAction with no `loopKind` is `while c { … }` (read back as `loopKind: while`). Fields with no SysML syntax travel in the `@SyscribeStep { … }` annotation inside the step: `valueKind` of an assign, a trigger or `after:` beside a payload, a call's `operation`/`timeout` (and a perform's `to`/`via`), and a loop's `isParallel`. A state-machine transition's `accept: {payload, via, as}` is `accept s : T via p`, `after:`/`when:` the native time and change triggers, a send `effect:` `do send new T(k = e) via p` (a send entry/do/exit action `entry send new T() via p;`), and `assign:` `do assign x := e` (with a send, `do action { send …; then assign …; }`); `internal: true` is a transition back to its source, and `internal` with the authored `after`/`when`/`assign` (and a guard whose units were bracketed) travels in `@SyscribeStep` in the transition's body. A feature-parameter placeholder in a guard or `after:` (`{{Features::P.x}}`) is the feature reference `Features::P.x`, the authored text in the annotation. A machine's `variables:` are attribute usages of the state def (`attribute x = 0 [SI::V] { @SyscribeStep { variable = 'true'; } }`, read back as `variables:` only when so marked) and its `initialEffect:` is `@SyscribeStep { initialEffect = '<JSON>'; }` beside the initial `then S;`, since SysML v2 gives the initial transition no effect. An ActionDef's or Action's `variables:` take the same marked-attribute form in the action body, before its steps; an unmarked attribute stays a child `Attribute` and a directed one a parameter. OccurrenceDef/IndividualDef/Occurrence/EventOccurrence and Dependency are written as `occurrence def`/`individual def`/`occurrence`/`event occurrence` (with `snapshot`/`timeslice` for `isPortion: true`)/`dependency … from … to …;`. Every `metadata:` application is written as a metadata annotation in the element's body (`@T { k = "v"; }`, `@n : T;`, `@T about Y;`) and MetadataDef as `metadata def` with its `features:` as attributes; `untilCondition`, control-node `parameters`, a succession's `typedBy` and a PartDef/Part's structural `successionConnections:` are native statements; an expression payload (`send new Cmd() via p;`) is written unquoted when it reads back identically. Enumerations, library packages, allocations, use/analysis/verification cases, views, viewpoints and concerns are exported too, as are package `imports:`/`aliases:`, `ends:`, port conjugation, `bindingConnections`/`flowConnections` (also of an `InterfaceDef`/`Interface`, and `kind: succession` as `succession flow`, whose implied step succession is then not written twice), `performs`/`exhibitsStates`, a sub-action's `subsets` (`action n :> S;`), `timeSlices`/`snapshots`, `dependsOn`, `isOrdered`/`isNonunique`/`isReference`/`isDerived`/`isConstant`, `isVariation` (`variation part`), parallel states and action `parameters`. A field with no SysML v2 text form is never dropped silently: it becomes a `// dropped: <field> on <qname>` comment and is counted in the summary. Element types with no mapping (TestCase, ADR, PlanningItem, ...) are written as
`// skipped: <qname> (<type>)` comments and counted. Names that are not basic SysML
identifiers (e.g. REQ-X-001) are single-quoted. Read-only on the model; ingestion of
`.sysml` files is unaffected.

## OPTIONS
    <package-qname>   export only this element's subtree (usage error if unknown)
    --out <file>      write one file instead of stdout
    --out <dir>       (existing directory or trailing /) one <TopLevel>.sysml per top-level element

A one-line exported/skipped/dropped summary (ending in a count of behaviour entries degraded to comments) is printed to stderr; the text itself ends in a
`// ---- export summary ----` comment block.

## EXAMPLES
    syscribe -m model/ export-sysml
    syscribe -m model/ export-sysml UAV --out uav.sysml
    syscribe -m model/ export-sysml --out build/sysml/

## SEE ALSO
    sysml, export-reqif, mcp
