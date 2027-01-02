# tasks — common jobs and the command for each

Run `syscribe help <command>` for any of these, `syscribe help <Type>` for an element type,
or `syscribe help --search <keyword>` to find a command by what it does.

## Start a new model
    Start a new model                syscribe init [<dir>] [--name <Name>]    (model/_index.md + model/.syscribe.toml; no model needed, never overwrites)
    ... with agent rules and guide   syscribe init --agent-policy --agent-guide AGENTS.md   (then: claude mcp add …, printed by init)
    ... with harness configuration   syscribe init --agent-policy --harness claude-code [--harness cursor]   (CLAUDE.md + .claude/settings.json hooks; see `help agent-guide`)
    Serve the model to an LLM (MCP)  syscribe -m model/ mcp [--read-only]   (see `help mcp`)
    ... fewer tools for Cursor etc.  syscribe -m model/ mcp --tools standard   (or [mcp] tools in .syscribe.toml; core | standard | all | groups | tools; `tool_help` lists the rest)

## Create and edit safely
    Find the next free id            syscribe -m model/ next-id REQ-FX
    Reserve ids (concurrent agents)  syscribe -m <root> next-id REQ-FX --reserve [--count 3] --by <agent>   (--release <id>, --list-reserved)
    Start from a skeleton            syscribe template Requirement          (no model needed)
    The project's own element types syscribe -m <root> types [--json]       (declared in [types] of .syscribe.toml; then help <Type>, template <Type>)
    Set a field of a project type    syscribe -m <root> set <id> custom.<field>=<value>   (checked against the declaration; E770 refused)
    Rewrite renamed type/field names syscribe -m <root> types migrate [--dry-run]
    Apply a stereotype               syscribe -m <root> template <Type> --stereotype <MetadataDef>   (help <MetadataDef> describes it)
    Check a reference resolves       syscribe -m model/ check-ref <ref>
    Change status / one field        syscribe -m model/ set <id> status=approved [--dry-run]
    Add evidence to a planning item  syscribe -m model/ set <PI-id> evidence.add ref=<TC-id>
    Record the delivering commit     syscribe -m model/ set <PI-id> evidence.add commit=<sha>
    ... in another git repository    syscribe -m model/ set <PI-id> evidence.add commit=<sha> repo=<dir>   (a submodule or sibling dir under repo_root)
    Commits that delivered an item   syscribe -m model/ log --item <PI-id>
    Rename or move, fixing refs      syscribe -m model/ move <src> <dest> [--dry-run]
    What to work on next             syscribe -m model/ next                 (unclaimed, unblocked items, with the reason for each skip)
    Pick the most pressing work      syscribe -m model/ set PI-X priority=urgent   (urgent|high|medium|low; next orders by it, and the work PI-X waits on inherits it)
    State what a work item must deliver  syscribe -m model/ set <PI-id> acceptance.add text="Each service has an L1 TestCase"   (allocates A1, A2, …; a done item must meet each, E737)
    Prove one acceptance criterion   syscribe -m model/ set <PI-id> evidence.add ref=TC-X-001 criterion=A1   (also path=/commit=; an existing entry gains the criterion)
    May I call this item done        syscribe -m model/ done <PI-id>         (steps, questions, blockers, evidence, acceptance, validate, gates, trace-code; exit 2 = something missing)
    Claim / release shared work      syscribe -m model/ claim <PI-id> --by <agent>  /  release <PI-id>
    Let abandoned claims expire      [agents] claim_ttl = "8h"   (default 24h; an expired claim is offered by next and taken over by claim)
    What does this code serve        syscribe -m model/ owners crates/x/src/lib.rs   (design elements, requirements, tests to run; also a dir or path#symbol)
    May an agent write this file     syscribe -m model/ guard <path>...      ([agents] protected_paths; exit 1 = protected)
    Block protected edits in Claude  PreToolUse hook: syscribe -m model/ guard --hook claude-code   (see `help guard`)
    Configure Claude Code            syscribe -m model/ agent-guide --harness claude-code --write   (CLAUDE.md + merged .claude/settings.json: guard hook, drift check)
    Configure Codex / AGENTS.md      syscribe -m model/ agent-guide --harness agents-md --write
    Configure Cursor                 syscribe -m model/ agent-guide --harness cursor --write   (.cursor/rules/syscribe.mdc, alwaysApply)
    Gate generated config in CI      syscribe -m model/ agent-guide --check .claude/settings.json   (one line per file: CLAUDE.md, AGENTS.md, .cursor/rules/syscribe.mdc)
    Stop agent commits of protected  syscribe -m model/ check-staged --install-hook   (commit-msg hook: check-staged --commit-msg refuses an agent's commit of a protected path)
    Brief a PlanningItem             syscribe -m model/ context <PI-id>      (requirement text + ancestors + breakdownAdr, why: goals + hazards/threats + decision text, design + implementedBy, hazards: suspect links, protected paths, claim lease)
    Record a decision you need       syscribe -m model/ set <PI-id> question.add text="Which UART?" [recommended=UART2]
    Reserve a decision to a person   answerBy: human on the question (or [agents] human_only_answers = true); see `help policy`
    Protect results, let CI ingest   [agents] protected_paths = [".syscribe/**"] + sidecar_writers = ["ingest-results"]; see `help policy`
    Catch hand-edited results too    add sidecar_audit = "command" and commit ingests with `ingest-results --commit`; see `help policy`
    Who may answer / who answered    syscribe -m model/ questions --json     (answerBy, answerProvenance)
    Anchor a requirement item        write `1. {#grant-keys} ...` in the REQ body (syscribe help Requirement)
    Cite a requirement item          write REQ-X#grant-keys in prose; check: check-ref REQ-X#grant-keys
    Cite a planning question         write PI-X#Q3 in prose; check: check-ref PI-X#Q3
    Cite an acceptance criterion     write PI-X#A1 in prose; check: check-ref PI-X#A1   (prints its text and met/waived/unmet)
    Use a design value, not a copy   write {{Elem.attr}} in prose or a gherkin scenario (e.g. {{PolicydBounds.snapshotFixedBytes}}); show renders "47244 B"
    Find every use of a value        syscribe -m model/ refs UAV::Avionics::FlightController.flightMode   (uses, literal copies, stale copies; --json)
    Use a value in a LaTeX/Typst doc write <<Elem.attr>> in the .tex file ([documents.delimiters] tex = ["<<", ">>"]) and build with: syscribe -m model/ render ch.tex --out build/ch.tex
    Check an external document       syscribe -m model/ lint-docs doc/      (.md .svg .tex .typ .adoc .html .txt: stale ids, item refs, value references W098)
    Find copied values               [references] copied_values = true  ->  validate raises W095 for a literal equal to a linked attribute's value
    Find values nothing checks       syscribe -m model/ knockout [--config C | --all-configs] [--record]   (killed/loose/unnoticed per value; W333 with [references] knockout)
    Find stale copies of a value     validate raises W096 for a literal equal to a previous value (git history); refs <Elem>.<attr> lists them
    Check requirement wording        syscribe -m model/ req-lint [REQ-X] [--status review,approved] [--deny W110]   (vague terms, escape clauses, TBD, must/should, unitless bounds)
    Define a project word            syscribe template Term  (or a Glossary sheet); syscribe -m model/ glossary candidates lists what to define
    Waive a judged lint finding      syscribe -m model/ set <REQ-id> lintWaiver.add code=W110 match=<word> reason="…" --by <you>
    Lint requirements in validate    [reqLint] validate = true   (W110–W118 past draft; enable = ["W114", "W116"] for the opt-in rules)
    Amend an accepted decision       edit the ADR text, then: syscribe -m model/ set <ADR-id> amendment.add kind=clarification|scope-change reason="…" [ref=<PI-id>#Q2] --by <you>
    Amend a confirmed requirement    same, on the REQ: set <REQ-id> amendment.add …  (a scope-change needs ref= to the owner's decision, W325)
    Flag edits made without one      [traceability] require_amendments = true  ->  validate raises W324
    Record how a link was asserted   syscribe -m model/ link-review record <src> <tgt> --method agent --by <you>   (written to linkProvenance:)
    List links nobody reviewed       syscribe -m model/ link-review list   (agent or inferred links, and rejected ones)
    Review a trace link              syscribe -m model/ link-review accept <src> <tgt> --by <name> --as-human   (a person only)
    Ignore unreviewed links          [traceability] require_reviewed_links = true  ->  they give no coverage credit (W002, W300, W305 …)
    Check links with a language model  link-review export --out c.json, run your validator, then: link-review ingest verdicts.json
    Replace a decision instead       new ADR with supersedes: <old ADR>; set the old one status=superseded
    Type a feature                   features: entry {name: mass, typedBy: ISQ::MassValue}  (type: is the kind — Part, Port, Attribute; type: <a type> is W066)
    Set an inherited value           in the specialization: {name: capacity, value: 100, unit: Ah}  (same name redefines; W069 on a conflicting type)
    See a feature's effective type   syscribe -m model/ show <elem>   (typedBy shows "(inferred)" or "(inherited from …)")
    Declare a project unit           [units] kWhr = "kilowatt-hour" in .syscribe.toml  (a near miss of a known unit is W057)

## Imported requirements (importedFrom:, overlays)
    Import a ReqIF document          syscribe -m model/ import-reqif oem.reqif --into Imported   (read-only base files + seeded overlays)
    Annotate an imported requirement syscribe -m model/ set REQ-IMP-001 status=approved  /  applies-when REQ-IMP-001 --set FEAT-X   (writes the overlay, never the base; never edit a file under importedFrom:)
    Change its text or name          change it in the source tool and re-import: import-reqif <file> --into Imported --update   (set name= is refused)
    Review a source change (W570)    syscribe -m model/ overlay show REQ-IMP-001   (diff since baseHash), then: overlay accept REQ-IMP-001
    List overlays and their state    syscribe -m model/ overlay list   (current, stale, unbaselined, dangling)
    Fail CI on unreviewed changes    syscribe -m model/ validate --deny W570
    Adopt an existing import         syscribe -m model/ import-reqif --adopt Requirements [--label reqif] --dry-run   (then without --dry-run: local fields move to overlays)
    Drop requirements gone upstream  syscribe -m model/ import-reqif <file> --into Imported --update --prune   (their overlays raise E570: decide, then delete them)
    Import AIDL service interfaces   foreignFormat: aidl on a package + [plugins.aidl] running examples/stdio-plugins/aidl/aidl_plugin.py; check: plugins run aidl --dry-run
    Generate code from the model     [plugins.<alias>] kind = "generator" + syscribe -m model/ generate <alias> [--config C] [--dry-run]   (e.g. AIDL stubs: examples/generators/aidl-stub/)

## Check
    Validate the model               syscribe -m model/ validate
    Only what a change introduced    syscribe -m model/ validate --new-since <rev>
    Explain a finding code           syscribe explain E106
    Is everything traced and tested  syscribe -m model/ audit
    Code no design/test names        syscribe -m model/ trace-code          (untraced code: no implementedBy/sourceFile; needs [traceCode])
    Baseline the untraced backlog    syscribe -m <root> trace-code --write-baseline   (then replace each TODO with a reason; the list only shrinks)
    Require a newer Syscribe         .syscribe.toml: [syscribe] requires = ["planningPriority"]  ->  a syscribe without that capability refuses the model; names: syscribe capabilities (modelFormat); validate warns W329 for a capability used but not listed
    Require a syscribe version       .syscribe.toml: [syscribe] minVersion = ">=0.61.0"  ->  an older syscribe refuses the model (also what a syscribe older than `requires` reads)
    Which build is this              syscribe --version  (0.67.0-dev+<commit>[.dirty]; capabilities --json: build)
    Fail CI on new untraced code     [traceCode] validate = true  ->  validate raises W326 (new) / W327 (stale); gate with --deny W326 --deny W327
    Fail CI on stale generated code  syscribe -m model/ generate <alias> --check   (exit 2: edited by hand, source changed, output differs; validate = true on the entry adds W554)
    Generate a platform config file  syscribe -m model/ generate <alias> --config C [--stage S]   (the request's `variability` has every feature and parameter resolved; e.g. Android aconfig: examples/generators/aconfig/)
    See what a generator receives    syscribe -m model/ generate <alias> --config C --print-request   (schemas: syscribe schema generator-request / generator-response)
    Check a values file is valid     syscribe -m model/ params check values.yaml --config C   (the file as a product: E763 feature rule broken, E764/W755 parameterConstraints broken by its values; undetermined ones listed)
    What the system must enforce     syscribe -m model/ residual --config C   (the requires/excludes/group/parameter constraints open choices can break, each with an example or `unknown`)
    Emit a runtime guard             syscribe -m model/ generate <alias> --config C --print-request   (variability.guards[]: each rule the open items can break, as a JSON tree over open items (expr) with checkAt; test it against params check --json, whose findings carry the same guard id; reference evaluator: examples/generators/guards/guard_eval.py)
    Warn on late-bound constraints   .syscribe.toml: [variability] residual_constraints = true  ->  validate raises W756 for a staged, non-draft Configuration with such constraints; gate with --deny W756
    Feature pairs no product covers  syscribe -m model/ sample [--t 2] [--json]   (valid t-tuples of feature decisions the authored Configurations cover, the uncovered ones, and valid Configurations that cover the rest; read-only)
    Write covering Configurations    syscribe -m model/ sample --write Configurations/Sampled   (draft CONF-SAMPLE-* files through the guarded write; --base CONF-X to decide only what a staged or consolidating Configuration leaves open)
    Gate CI on interaction coverage  .syscribe.toml: [variability] interaction_coverage = 2  ->  validate raises W255 while non-draft Configurations leave valid pairs uncovered; gate with --deny W255
    What an element leaves open      syscribe -m model/ show <Elem> --config C   (each entry's binding at C's stage: open values and undecided gates marked; --json: entryBindings)
    Deprecate or retire a feature    syscribe -m model/ set FEAT-X status=deprecated; set FEAT-X replacedBy.add FEAT-Y   (W236 on review/approved/released products still selecting it; later status=retired: E246 where still selected, W241 what it makes dead; feature FEAT-X lists the products to migrate)
    Say when code accepts a decision realisedAt: compile|load|runtime on the design element (typedBy:/supertype: inherit it); validate: E765 realised before the window opens, W758 window reaches past it, E766 a staged Configuration leaves it open; show <Elem> lists what it consumes
    Build variables of a staged conf syscribe -m model/ build-config --config C --format env [--allow-open]   (undecided features / open parameters are named on stderr, not written; [variability] build_stage sets when the build reads them, default compile)

## Understand a change
    What changed between revisions   syscribe -m model/ changes <revA> [<revB>]
    What a change affects            syscribe -m model/ impact <id>
    Trace one requirement            syscribe -m model/ trace <REQ-id>
    Who verifies a requirement       syscribe -m model/ who-verifies <REQ-id>
    Who cites one requirement item   syscribe -m model/ refs REQ-X#grant-keys   (or impact REQ-X#grant-keys)
    Baseline an item-level link      syscribe -m model/ suspect accept <src-id> REQ-X#grant-keys
    Flag a changed code symbol       syscribe -m model/ suspect accept <elem> <path#symbol>   (implementedBy: path#symbol; then validate raises W090 when it changes, W089 if it is gone)
    Look at a peer-repo element      syscribe -m model/ show <Mount::Elem | REQ-id>   (also check-ref, links, find, list <Type> --repos; tagged [repo <alias>])
    Local users of a peer element    syscribe -m model/ who-verifies <peer REQ-id>   (also trace, impact; peer-internal links are not followed)

## Evidence and variants
    Unplanned tests (no item names)  syscribe -m model/ coverage --json     (testCasesWithoutPlanningEvidence; W319 with [planning])
    Record test results              syscribe -m model/ ingest-results <file>
    Schedule a recurring check       recurs: P1Y (or monthly, every 6 weeks, {every: P1M, on: "01", grace: P7D}) on a TestCase, PlanningItem, ReviewRecord or a [types] type with recurs = true  ->  syscribe help due
    Log an occurrence of a check     syscribe -m model/ set <PI-id> completion.add [date=YYYY-MM-DD] [note=…] [evidence.path=…] --by <you>   (never status=done: that ends the recurrence; a TestCase logs by ingest-results)
    What is due, overdue or expiring syscribe -m model/ due [--as-of YYYY-MM-DD] [--within P60D] [--json | --format ics]   (never compute dates yourself)
    Fail CI on an overdue check      syscribe -m model/ due --overdue   (exit 2), or validate --as-of "$(date +%F)" --deny W780 --deny W781
    Requirement verdicts             syscribe -m model/ requirement-coverage --config <CONF>
    Check a machine ran an action    Then action <A> ran | did not run | ran <n> times  (or: Then the actions <A>, <B> ran in this order; add `since the start` for the whole run)  ->  syscribe -m model/ simulate <TC>; kills mutate's remove-action survivors
    Check a part ran an action       Then <part> ran action <A> | did not run action <A> | ran action <A> <n> times  (or: Then <part> ran the actions <A>, <B> in this order; add `since the start` for the whole run)  ->  syscribe -m model/ simulate <TC>; kills mutate's remove-action survivors of a composite
    Verify a margin req by budgets   budgetChecks: [{element: <hw part>, resource: ram|flash|nvm|cpu, maxUtilisation?}] + verificationMethod: analysis  ->  syscribe -m model/ budgets; W694 when over (syscribe help budgets)
    Draw provided/required interfaces  type ports by a PortDef/InterfaceDef, conjugate the consumer's (isConjugated: true, ~Type or a conjugates: PortDef; direction never decides), then a Diagram with diagramKind: Component + subject: <package or part>  ->  syscribe -m model/ diagram export <Diagram> --format svg; W422 = a socket nothing provides
    Draw a sequence from a part        performs: <ActionDef> on the part, operation: <Owner>::<op> on its SendAction/PerformAction steps (isAsync: true or a payload signal = open arrow; timeout: "50 ms" on a call = {timeout 50 ms}), then a Diagram with diagramKind: Sequence + subject: <part>  ->  syscribe -m model/ diagram export <Diagram> --format plantuml; if/else = alt, if = opt, fork = par, isParallel loop = loop [parallel]
    Constrain a value on one side (one-sided range)  range: "[0, *)" (at least 0), "(0, *)", "(*, 85]" (at most 85), "0..*" on an AttributeDef or a features: entry; `*` = open end, round bracket; E680 for [0, *] or inf, E683 when a subtype opens a closed end
    Draw a class/data diagram          a Diagram with diagramKind: Class + subject: <package or definition> (attributes typed by an AttributeDef with unit:/range: show [unit] {range}; isReference: true = aggregation; a ConnectionDef = association)  ->  syscribe -m model/ diagram export <Diagram> --format plantuml
    Draw what runs on which node     deploymentKind: on hw parts, allocate software to them, then a Diagram with diagramKind: Deployment + subject: <package or node>  ->  syscribe -m model/ diagram export <Diagram> --format svg; W734 = software deployed nowhere
    Coverage incl. peer-repo reqs    syscribe -m model/ requirement-coverage --repos   (also coverage --repos, matrix --repos; peer requirements your elements reference, judged by your evidence)
    Compare two variants             syscribe -m model/ diff --config <A> --config <B>
    A value that differs per variant  same-name features: entries gated by appliesWhen ({name: maxV, value: 253, appliesWhen: Features::Grid::EU}, one per product), or one bound to a parameter (value: "{{Features::F.p}}")  ->  syscribe -m model/ export --config <C>; E252/W252 = two apply, feature-check --deep W253 = two or none in some product
    Where a variant value is read    syscribe -m model/ refs <Elem>.<attr>   (every alternative with its condition, the parameter a bound one reads; {{Elem.attr}} stays as written without --config)
    Reuse a variant's evidence       [results] transfer = "report"|"credit" in .syscribe.toml, ingest with --config, then: syscribe -m model/ results transfer --config <B>   (why each record does or does not transfer; transferable: false opts a TestCase out; W618 = slice-identical records disagree)
    Global results in a product line  ingest-results --config <CONF> (a config-less ingest prints a notice; with transfer on a global pass counts only on an invariant slice, W620)  ->  syscribe -m model/ results attach --config <CONF> --dry-run   (moves stored global evidence into one Configuration)
    Validate every variant (CI)      syscribe -m model/ validate --all-configs   (each Configuration also checked against the feature model: E216 mandatory set to false, E217/E218 group cardinality, E244 parent set to false, E219/E220 requires/excludes)
    See what a Configuration selects  syscribe -m model/ show <CONF>   (name only the choices: an unnamed parent of a selected feature is "implied by …", an unnamed mandatory member of a selected parent "mandatory"; matrix --features marks them (✓))
    Derive a variant from a base     derivedFrom: <approved CONF> in the child; list each inherited decision it changes in overrides: [<feature or feature.param>]   (W234 an undeclared override, gate with --deny W234; W235 a stale entry; a staged base's decision is closed, E754; show marks "(overrides CONF-X: <was>)")
    Pass a value down a catalogue    drives: [Features::Battery::Pack.capacityKwh] on the driving parameter (the driven one takes its value; never bindTo:, which is W256)  ->  syscribe -m model/ configure <CONF> shows "drives <driver>"; E256 bad entry, E257 two drivers/fixed/cycle
    Constrain a lower product line   requires:/excludes: [FEAT-PACK-LFP] on the upper feature, naming a FeatureDef of a Configuration in subConfigurations:  ->  syscribe -m model/ validate (E219/E220 name the consolidated Configurations; feature-check --deep E225)
    Publish a lower-tier interface   exports: [FEAT-X, Features::X.param] on the catalogue's Package _index.md  ->  an upper tier naming anything else is E524; E525 a bad entry
    Change an inherited value        syscribe -m model/ bind <child CONF> <feature | feature.param> <value> --override   (writes the value and adds the key to overrides: in one write; without --override the report lists the new W234)
    Check a Configuration is valid   syscribe -m model/ configure <CONF>   (satisfiable = valid, as validate reads it; --open: every unnamed feature open, to see what the choices force)
    Add a Configuration to a TestPlan  syscribe -m model/ set <TP> configurations.add <CONF> --by <you> --commit   (also testCases, runsOn; .remove)
    A table for a document           declare `columns:` (and `rows:`, `where:`, `sort:`) on a View, then: syscribe -m model/ view render <View> --format latex|markdown|csv|html   (syscribe help view)
    Build a document from a template  add a `type: Document` (syscribe template Document), then: syscribe -m model/ doc build <Document>   (helpers: syscribe help doc)
    Is a built document out of date  syscribe -m model/ doc build --all --check   (exit 2 names what changed)
    Feed a document generator        syscribe -m model/ export --resolved [--config <CONF>]   (bodies, effective parameter values, reverse links, questions, commit; schema: syscribe spec export)

## Learn the tool
    What can I do with a type        syscribe help PlanningItem
    Which command does X             syscribe help --search evidence
    Format reference                 syscribe spec
