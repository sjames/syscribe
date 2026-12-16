# import-reqif — create Requirements from a ReqIF document

## SYNOPSIS
    syscribe -m <root> import-reqif <file.reqif> [--into <package>] [--id-prefix <PFX>]
        [--class <reqClass>] [--domain <reqDomain>] [--update] [--prune] [--dry-run]
    syscribe -m <root> import-reqif --adopt <package> [--label <label>] [--dry-run]

## DESCRIPTION
Reads the SPEC-OBJECTs of a ReqIF document (an OEM export, or a file written by
`export-reqif`) and creates one native `Requirement` per object. Objects typed
`Package` or `TestCase` (folders, tests) are skipped.

Each requirement is `status: draft`, takes its name from the `NAME` / `ReqIF.Name` /
`ReqIF.ChapterName` / `Title` attribute (else the object's `LONG-NAME`) and its body
from the `DESC` / `ReqIF.Text` / `Text` / `Description` attribute reduced to plain
paragraphs (an object without text gets the placeholder "No text in the ReqIF source." because an empty
body is `E012`). The OEM identifier (`ReqIF.ForeignID`, `ID` or `SYSCRIBE_ID`, else the
object IDENTIFIER) is kept in `extRef: ["reqif:<id>"]`. Ids are `<PFX>-NNN`, numbered
after any existing id with that prefix.

An object whose identifier repeats within the file is skipped (reported as `duplicate`). A
SYSCRIBE_ID that is already the id of a requirement matches it, so an `export-reqif` file imports
back onto its own model without creating anything.

Re-importing is idempotent: an object whose `reqif:<id>` already exists is reported
as `exists` and left alone. With `--update` its name and body are rewritten when they
differ — every other frontmatter field is kept. A body that has headings or code fences of its
own (it was worked on after import) is kept and only the name is refreshed. Only requirements
stored in their own `<id>.md` file with LF line endings are rewritten; others are reported as
failed and the exit code is 1.
A changed text is then picked up by the normal suspect-link / baseline machinery.

The paragraphs above describe an import into an existing package without `importedFrom:`.

## IMPORTED PACKAGES (read-only base files + overlays)
When the `--into` package declares `importedFrom:` — or does not exist yet, in which case
the import creates it with `importedFrom: reqif` — the requirements are written as read-only
base files (ADR-SYS-OVERLAY-001, `syscribe spec import`):

- a base file holds only `type`, `id`, `name`, `extRef`, `origin: {document, importedAt}`
  and the source text;
- a new requirement also gets an overlay under `Overlays/` (`[overlays] dir`) with
  `status: draft`, `--class`, `--domain` and its `baseHash`; an existing overlay is never
  touched — local fields go there through `set`, `applies-when` and the other writers;
- `--update` rewrites the whole base file from the source (no partial rewrite, a hand-extended
  body is not kept); an overlay whose base changed is then stale (W570) until
  `syscribe overlay accept <id>`;
- the `extRef` join looks only inside the `--into` package;
- new ids skip every id named by an overlay, even a dangling one (`next-id` too);
- a requirement whose object is no longer in the document is reported as `missing in source`;
  `--prune` deletes its base file and leaves its overlay, which then raises E570.

## ADOPTING AN EARLIER IMPORT
`--adopt <package>` converts a package imported with the earlier tool and edited since: it
sets `importedFrom: <label>` (default reqif) on the package `_index.md`, moves every local
field of each file into a new overlay (with `baseHash`), and leaves source-owned lines and
bodies as they are. A body extended locally (headings or code fences) is copied whole into
the overlay's local notes and listed, so the next `--update` loses nothing. It refuses (exit 1,
nothing written) if the package is already imported or an overlay it would create already
exists. `--dry-run` prints, per file, the fields that would move. `--commit`/`--by` apply.

Not yet: CSV/Excel mapping files, ReqIF relations and attribute enumerations
(status/domain), and nested SPEC-HIERARCHY folders (GH #241).

## OPTIONS
    --into <package>   Target package (default Requirements).
    --id-prefix <PFX>  Stable-id prefix (default REQ-IMP).
    --class <c>        reqClass of created requirements (default stakeholder).
    --domain <d>       reqDomain of created requirements (default system).
    --update           Rewrite already-imported requirements (name and body; the whole
                       base file in an imported package).
    --prune            Imported package only: delete the base files of requirements
                       missing from the document. Refused on a native package.
    --adopt <package>  Convert an earlier import to base files + overlays (no file).
    --label <label>    With --adopt: the importedFrom: label (default reqif).
    --dry-run          List what would be created, updated, pruned or adopted; write nothing.

Exit 0 · 1 on an unreadable or malformed file, a document without requirement
objects, a write failure, `--prune` on a native package, or a refused `--adopt`.

## SEE ALSO
    export-reqif, overlay, next-id, set, validate, `syscribe spec import`
