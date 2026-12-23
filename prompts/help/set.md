# set — safe, schema-aware mutation of an allowlist of fields

## SYNOPSIS
    syscribe -m <root> set <qname|id> status=<value> [--dry-run]
    syscribe -m <root> set <qname|id> evidence.add ref=<id> [rationale=<text>] [--dry-run]
    syscribe -m <root> set <qname|id> evidence.add path=<path> [rationale=<text>] [--dry-run]
    syscribe -m <root> set <qname|id> evidence.add commit=<sha> [repo=<dir>] [rationale=<text>] [--dry-run]
    syscribe -m <root> set <PI> evidence.add ref=<id>|path=<path>|commit=<sha> criterion=<A1>[,<A2>…] [--dry-run]
    syscribe -m <root> set <PI> acceptance.add [id=<A<n>>] text=<what the item must deliver> [--dry-run]
    syscribe -m <root> set <qname|id> achieves.add <req-id> [--dry-run]
    syscribe -m <root> set <PI> question.add text=<question> [recommended=<proposal>] [--dry-run]
    syscribe -m <root> set <PI> question.answer <Qn> text=<answer> [by=<actor>] [--dry-run]
    syscribe -m <root> set <PI> question.defer <Qn> [--dry-run]
    syscribe -m <root> set <ADR|REQ> amendment.add kind=clarification|scope-change reason=<text> [ref=<ref>] [by=<who>] [date=<YYYY-MM-DD>] [--dry-run]
    syscribe -m <root> set <id> completion.add [date=<YYYY-MM-DD>] [outcome=done|skipped|failed] [note=<text>] [by=<who>] [evidence.path=<p>|evidence.ref=<id>|evidence.commit=<sha>] [--dry-run]
    syscribe -m <root> set <id> recurs=<period> [--dry-run]
    syscribe -m <root> set <qname|id> <scalar>=<value> [--dry-run]
    syscribe -m <root> set <qname|id> <list>.add <value> [--dry-run]
    syscribe -m <root> set <qname|id> <list>.remove <value> [--dry-run]

## DESCRIPTION
Mutates one field on an existing element without hand-editing YAML frontmatter.
One operation per call: a second one (`set X status=done evidence.add ref=Y`) is refused
with exit 1 and nothing written, so run one `set` per change (GH #542).
Deliberately narrow — an explicit allowlist of fields — rather
than the MCP `update_element` tool's arbitrary-field merge: every operation here
validates its own value **before** anything is written, so a typo is caught at
the point of the edit instead of only at the next full-model `validate` (which
might not catch it at all, if the typo doesn't happen to trip an existing rule).

**`status=<value>`** is checked against the target type's own status enum when
it has one (`Requirement`, `TestCase`, `TestPlan`, `ADR`, `PlanningItem`,
`ReviewRecord`, `FeatureDef`: `proposed`/`active`/`deprecated`/`retired`) — an out-of-enum value is refused with the allowed list, no file
written. Setting a `PlanningItem` to `status: done` additionally runs the same
`W310` check `validate` would (an `achieves:` Requirement not yet meeting its own
verification bar) and prints it as a warning — non-blocking, matching `W310`'s
own severity; the write still proceeds.

**`question.add` / `question.answer` / `question.defer`** record and resolve a `PlanningItem`'s inline
`questions:` (see `questions`). `question.add` appends an `open` entry with the next free `Q<n>`;
`question.answer` sets `status: answered`, `answer`, `answeredAt` (and `answeredBy` from `by=`), replacing
a previous answer; `question.defer` sets `status: deferred`. Only the edited entry's lines change —
comments and order elsewhere are byte-identical. An unknown `Qn`, an empty text or a non-PlanningItem
is refused (exit 1, nothing written). A question reserved to a person (`answerBy: human`, or every
question under `[agents] human_only_answers = true` unless it says `answerBy: any`) cannot be answered by
an agent (`--by` without `--as-human`): `question.answer` is refused naming `human_only_answers`, also
under `--dry-run`. A person answers it without `--by`, or with `--by <person> --as-human`.

**`acceptance.add`** (GH #624, `ADR-SYS-PLANITEM-003`) appends one acceptance criterion `{id, text}` to a
`PlanningItem`'s `acceptance:` — a deliverable of the work, not a product obligation (that is a `Requirement`).
The id defaults to the next `A<n>` above every id in use; `id=A<n>` sets it, and an id in use is refused (an id
is never reused for another criterion). An empty text, a malformed id or a non-PlanningItem is refused (exit 1,
nothing written); on a `done` item the new criterion has no evidence yet, so a note says `E737` follows. Under
the `[agents]` policy an agent may add criteria but no write of an agent may remove or reword one.

**`criterion=<A1>[,<A2>…]`** on `evidence.add` names the acceptance criteria the entry proves, written as
`criterion: A1` (one) or `criterion: [A1, A2]` (several); an id the item does not define is refused with
`E736`'s message. When an entry with the same target already exists, the ids are added to that entry's
`criterion:` (only that line changes, or one line is added) instead of the reported no-op; ids it already names,
or no `criterion=` at all, stay the no-op.

**`completion.add`** (GH #638, ADR-SYS-RECUR-001) logs one occurrence of a recurring element — a PlanningItem
with `recurs:`, or an element of a `[types]` type declared `recurs = true` without a `doneField` — by appending
`{date, outcome?, by?, evidence?, note?}` to `completions:`. `date` defaults to the local date, `by` to `--by`.
Refused (exit 1) on an element that does not recur (give it `recurs:` first), on a `doneField` type (set that
field instead: `set <id> custom.<field>=<date>`), or when the entry would be malformed (`E781`). Never set a
recurring item `status=done` for an occurrence: that ends the recurrence. `syscribe due` shows the next one.

**`recurs=<period>`** sets the short form of `recurs:` as written (`P6M`, `monthly`, `every 2 weeks`) after
checking it parses (`E780`) and that the element's type admits it.

**`amendment.add`** (GH #454) records a change to an accepted `ADR` or a confirmed `Requirement`:
it appends `{date, by, reason, ref?, kind}` to `amendments:`. `date` defaults to today (UTC) and `by`
to `--by` (or pass `by=`/`date=`). `kind` must be `clarification` (meaning unchanged) or `scope-change`
(what is decided changed); `reason` must be non-empty; `ref=` must resolve — a question `PI-X#Qn`, a
requirement item `REQ-X#slug`, an element id (typically a `ReviewRecord`), or a commit of the model's
repository (the `E330` bar). Anything else, a missing author, or an element that is not an ADR or a
Requirement is refused with nothing written. A `scope-change` whose `ref` is missing or is not an owner
reference (an answered question, a ReviewRecord, a person's commit) is written, with the `W325` note on
stderr. Edit the decision text in the same change; with `[traceability] require_amendments = true`,
`validate` raises `W324` for an edit no amendment covers.

**`evidence.add`** appends one entry to `evidence:` without disturbing existing
order. `ref=<id>` must resolve to some model element (permissive by kind, like
`blockedBy:`); `path=<path>` must resolve as `validate` resolves it (GH #502): `repo:<path>` is
relative to the repository, `model:<path>` or a bare path to the model root, an
absolute path as is, and an `http(s)://` URI or a package reference is external
(same as `sourceFile`/`implementedBy`, `W023`);
`commit=<sha>` (GH #455) must be 7–40 hexadecimal characters and, when the model is in
a git repository, name exactly one commit there (the `E728` bar) — a malformed,
unknown or ambiguous hash is refused with nothing written.
`repo=<dir>` (GH #588, only with `commit=`) names the git repository that holds the commit — a
submodule or a sibling checkout, as a directory relative to the repository root (`repo_root` in
`.syscribe.toml`, else the model's git work tree) — and is written as the entry's `repo:` key. The
commit is then checked in that repository, and a `repo` that is malformed, missing (not checked
out), or not a git repository of its own is refused with nothing written: `set` records only a
commit it could verify, so check the repository out first. (A hand-written entry whose repository
is not checked out is the warning `W334` in `validate`, not `E728`.)
An optional `rationale=<text>` makes the entry a **waiver**: it is recorded, but a waived entry never
counts as proof that the item is done (`E719`, `require_before_done`), even though its target
resolves. `set` says so when it writes one ("Added waived evidence entry", with a note — under
`--dry-run` too); leave `rationale=` out to record real proof (GH #593). The `E719` message and the
`require_before_done` refusal name the waived entries when an item has only those. If an entry naming the
same target already exists (the same `ref:`, `path:`, or `commit:` in the same `repo:`), the command
reports it and changes nothing — the existing entry, rationale included, is
kept as authored.

**`achieves.add <req-id>`** appends to `achieves:` without disturbing existing
order; the target must resolve to a native `Requirement` (mirrors `E714`/`E715`)
or the edit is refused. Adding an id that is already listed reports it and
changes nothing.

**`name=<text>`** (GH #502) changes the label of an id-identified element (Requirement, TestCase,
PlanningItem, ADR, …) in place, validated like any other field. For a name-identified element
(`PartDef`, `Package`, `FeatureDef`, …) the name is also the last segment of its qualified name,
so changing it is a rename and is refused with a pointer to `move`, which rewrites every reference.
Prose that quotes the old name by hand is not rewritten; the command lists where it is.

**Generic fields.** `<scalar>=<value>` sets one of: name (see above), assignedTo, responsibility,
breakdownAdr, asilLevel, reqDomain, reqClass, requirementKind,
verificationMethod, testLevel, itemType, priority (replaced in place, or appended when
absent). On a PlanningItem `priority` is `urgent`, `high`, `medium` or `low` (GH #622; another
value is refused with `E729`); on a software part it is the integer scheduling priority. `<list>.add <value>` appends to one of: tags, blockedBy, derivedFrom,
verifies, satisfies, confirms, hazardousEvents, and on a TestPlan configurations,
testCases and runsOn (runsOn also on a TestCase), and on a Configuration overrides (the
inherited decisions it changes, GH #626: `set CONF-X overrides.add Features::F.param`), and on a
deprecated or retired FeatureDef replacedBy (its successor, a FeatureDef that is not retired and not
itself; refused with `E258` otherwise — set `status=deprecated` first; ADR-SYS-FEATLIFE-001) (an
existing item is a no-op).
`<list>.remove <value>` takes the entry out of any of these lists (an emptied list
becomes `[]`; an entry that is not there is a no-op). For `configurations`,
`testCases` and `runsOn`, `.add` first checks the value names a Configuration, a
TestCase or a TestEnvironment, and that the element has the field (GH #537).
The edit is first applied to a candidate copy of the model and validated; if it
would introduce a new error on the edited file (e.g. `E302` for an out-of-enum
`reqDomain`, `E720` for a dangling `blockedBy`) it is refused and nothing is
written. New warnings are printed as notes. Any other field is refused with the
list of supported ones.

Every operation is a line-level edit, byte-preserving for the rest of the file
— the same "surgical edit" bar `move` holds itself to for reference rewriting.
`status=` replaces only the `status:` line. `achieves.add` and `evidence.add`
insert only the new item's lines after the list's last item, at the list's own
indentation (or append a new block list at the end of the frontmatter when the
field is absent); YAML comments, the quoting of other fields and the existing
entries are left exactly as they were. A list written inline on one line
(`achieves: [REQ-A]`) is rewritten as a block list on that line only; a flow
list spread over several lines is the one layout that falls back to
re-serializing the frontmatter (comments and quoting may then be normalized).
The Markdown body is never touched.

An element with no file of its own (GH #578) is not edited through the file its
`file_path` points at. One emitted by a `foreignFormat:` plugin, declared by an
`annotationFormat:` marker comment or read from a `sysmlSubmodel:` `.sysml` file is
refused (exit 1, nothing written) with where it is authored: the plugin alias and its
package, the marker's `file:line`, or the `.sysml` file. A `featureTree:` entry of a
`FeatureModel` sheet is edited in place: only that entry's lines of the sheet change.
Its `name=` (its place in the tree) and a flow-style entry (`- {name: X}`) are refused,
naming the sheet and the entry. `move` and the MCP write tools refuse the same way;
MCP `update_element` also edits a `featureTree:` entry in place.

## OPTIONS
    --dry-run        Preview the unified diff without writing.
    --json           One result envelope instead of text: {ok, dryRun, command, wrote, wouldWrite, commit, messages, diff}.

Also accepts the global write options (see `syscribe help`): `--by <actor>`, `--reason <text>`,
`--commit` (commit just this change, with the actor as author and `Syscribe-*` trailers) and
`--expect-hash <hash>` (refuse if the file has changed since `show` printed that `contentHash`).
`question.answer` records `--by` as `answeredBy`; `amendment.add` records it as the entry's `by`.

## EXAMPLES
    # against the bundled PlanningItem example (examples/planning-item/model/)
    syscribe -m examples/planning-item/model/ set REQ-RTH-003 status=implemented
    syscribe -m examples/planning-item/model/ set TC-RTH-NOISE-001 status=retired --dry-run
    syscribe -m examples/planning-item/model/ set PI-RTH-DOCS-001 status=in_progress
    syscribe -m examples/planning-item/model/ set PI-RTH-DOCS-001 evidence.add ref=TC-RTH-BATT-001
    syscribe -m examples/planning-item/model/ set PI-RTH-DOCS-001 evidence.add path=docs/rth-design.txt
    syscribe -m <root> set PI-X-001 evidence.add commit=3f9c2a1   # a commit of your repository
    syscribe -m examples/planning-item/model/ set PI-RTH-DOCS-001 achieves.add REQ-RTH-002
    # put a Configuration under confirmation in a plan; take a TestCase out
    syscribe -m <root> set TP-HTR-001 configurations.add CONF-HTR-001 --by agent-x --commit
    syscribe -m <root> set TP-HTR-001 testCases.remove TC-HTR-007
    # amend an accepted decision: edit its text, then record why (date = today, by = --by)
    syscribe -m <root> set ADR-X-001 amendment.add kind=scope-change reason="Patch also covers message B" ref=PI-X-001#Q2 --by alice
    syscribe -m <root> set ADR-X-001 amendment.add kind=clarification reason="Name the timeout unit" --by alice

## SEE ALSO
    applies-when, move, show
