# show — element details and documentation

## SYNOPSIS
    syscribe -m <root> show <qname|id> [--config <CONF>] [--no-related]

## DESCRIPTION
Prints an element's frontmatter fields (type, status, integrity level, extRef,
domain, …), its inline features, and its documentation body. Accepts a qualified
name (Pkg::Sub::Name) or a stable id (REQ-*, TC-*, SG-*, …). User-defined links
(`links:`) appear as one `links.<type>` row per link type.

An `ADR` or `Requirement` with `amendments:` (GH #454) gets an `## Amendments` table before
the documentation body — one row per well-formed entry in authored order: Date, Kind
(`clarification`/`scope-change`), By, Reason, Ref. Add an entry with
`set <id> amendment.add`.

Value references (GH #452): each `{{Elem.attr}}` in the documentation body — outside code,
but inside ```gherkin scenarios — is printed as the attribute's current value followed by
its unit (`{{PolicydBounds.snapshotFixedBytes}}` → `47244 B`). The file keeps the raw form;
an unresolvable reference is printed as written (`validate` reports it as `E331`).
`refs Elem.attr` lists every use and every copied value.

Values that differ between products (GH #601). The `## Features` table has `Value` and `When`
columns: each entry's `value:` (else `default:`) with its unit, and its own `appliesWhen:`. An
*alternative group* (same-name entries gated by `appliesWhen:`) is listed one row per alternative,
each with its value and condition; a value bound to a feature parameter is shown with its
placeholder (`{{Features::Inv.limitV}} V`). Without `--config` a value reference to either stays as
written in the body. `--config <CONF>` shows the element as projected onto that Configuration:
gated entries reduced to the product's, bound values and feature placeholders substituted, value
references rendered with the product's values; a `config` row says so. `contentHash` stays the
base file's (an edit with `--expect-hash` is still checked against the file). An element gated out
of the Configuration is an error (exit 1).

After the documentation body come the §3.10 annotations attached from other files:
one `## Documentation (<locale>)` section per locale variant (`locale:` +
`qualifiedName:`), and one `## Note: <name>` section per `about:` comment that lists
the element (with the comment's source file and locale). A `localeDocs` / `notes`
row in the field table summarises them.

For a package (`Package`/`LibraryPackage`/`Namespace`) — or any element that owns
child elements in the directory tree — a `## Members (N)` table lists its **direct**
children (Element = stable id else qualified name, Type, Name, Status), sorted by
qualified name and generated from the loaded model, never from the `_index.md` prose.
An empty package shows `## Members (0)` and `_(no members)_`. `--no-related` does not
suppress it.

Ends with a type-appropriate "Related:" footer suggesting the traceability
commands that answer the natural next questions about this same element —
`trace`/`who-verifies`/`impact`/`refs` for a `Requirement`; `impact`/
`connectivity`/`n2`/`refs` for an architecture element (`PartDef`/`Part`/…);
just `impact`/`refs` for everything else. Text-mode only.

## OPTIONS
    --config <CONF> Show the element as projected onto a Configuration (id or qualified name).
    --no-related    Suppress the "Related:" footer (scripting/piping).

## EXAMPLES
    syscribe -m model/ show UAV::Avionics::FlightController
    syscribe -m model/ show REQ-UAV-NAV-001
    syscribe -m model/ show REQ-UAV-NAV-001 --no-related
    syscribe -m model_gti/ show System::Hardware::ControlBoard --config CONF-GTI-US-M3-001   # one product's values

## SEE ALSO
    links, refs, trace, find, ls, lint-docs
