# overlay — review the local overlays of imported read-only requirements

## SYNOPSIS
    syscribe -m <root> overlay list [--json]
    syscribe -m <root> overlay accept <id|qname> [--dry-run]
    syscribe -m <root> overlay accept --all [--dry-run]
    syscribe -m <root> overlay show <id|qname>

## DESCRIPTION
A package whose `_index.md` declares `importedFrom: <label>` holds **base files**
written by an importer (`import-reqif`, or any tool following the importer
contract). They are read-only. Everything the model adds to an imported
requirement or package (`status`, `appliesWhen`, `derivedFrom`, tags, …) lives in
its **overlay**, a separate `type: Overlay` file (by default under `Overlays/`,
mirroring the base's path) that is merged into the base at load time
(ADR-SYS-OVERLAY-001).

An overlay records `baseHash:`, a hash Syscribe computes over the base's `type`,
`id`, `name`, `extRef` and body (not `origin` or `sourceStatus`). It is written
when the overlay is created and refreshed only by `overlay accept`. When the base
changes afterwards — a re-import or a hand edit — the local decisions were made
against different text, and validation raises `W570` on the overlay (draft-
suppressed; gate with `--deny W570`).

The state of an overlay is one of:

    current       baseHash matches the base
    stale         the base changed since baseHash (W570 unless the element is draft)
    unbaselined   no baseHash (an overlay written by hand); silent in validate
    dangling      its target matches nothing (E570); not merged
    invalid       its target cannot carry an overlay (E571); not merged
    duplicate     another overlay names the same target (E573); not merged

`stale` is a hash comparison only: a draft element's overlay is listed as stale
even though W570 is suppressed for it.

## COMMANDS
    list
        Every overlay file of the model, sorted by path, with its target (the
        stable id of a requirement, the qualified name of a package), its state
        and its path. With `--json`: `{"overlays": [{target, qname, path, state,
        label, baseHash, currentHash}]}`. Read-only.

    accept <id|qname>
        After reviewing the overlay against the changed base, record the base's
        current hash as the overlay's `baseHash`. Only that one line of the
        overlay is written (inserted after `overlays:` when absent). An overlay
        that is already current is left alone. <id|qname> names the imported
        element (a requirement id, or a package's qualified name).

    accept --all
        Accept every stale or unbaselined overlay in one pass.

    show <id|qname>
        The overlay's target, import label and origin, paths, state and hashes,
        its local fields and local notes, and — when the model is in a git
        repository — a diff of the base text at the newest commit whose base
        hashed to `baseHash` against the current text. The history of the base
        file is followed across renames and read up to `[agents] audit_limit`
        commits (default 200). Without git, without baseHash, or when no commit
        matches, it says that no diff is available.

## OPTIONS
    --json        list: emit JSON instead of text.
    --all         accept: every stale or unbaselined overlay.
    --dry-run     accept: report what would be written; write nothing.

`accept` is a writing command: `--by`, `--reason` and `--commit` record and
commit the change like any other writer.

## EXIT STATUS
0 on success; 1 on a usage error or a refusal (an element that is not imported or
has no overlay, an unreadable overlay).

## EXAMPLES
    syscribe -m <root> overlay list
    syscribe -m <root> overlay list --json
    syscribe -m <root> overlay show REQ-IMP-001
    syscribe -m <root> overlay accept REQ-IMP-001 --dry-run
    syscribe -m <root> overlay accept REQ-IMP-001 --by alice --reason "re-reviewed after re-import" --commit
    syscribe -m <root> overlay accept --all
    syscribe -m <root> validate --deny W570

## SEE ALSO
    import-reqif, set, show, suspect, validate
