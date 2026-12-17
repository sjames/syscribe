# suspect — content-baseline suspect-link detection

## SYNOPSIS
    syscribe -m <root> suspect list
    syscribe -m <root> suspect accept <source> <target>
    syscribe -m <root> suspect accept --all
    syscribe -m <root> suspect accept --all-unbaselined

## DESCRIPTION
A **suspect link** is a trace link whose target changed after the link was last
reviewed. Review captures a **baseline** — a BLAKE3 hash of a canonical
projection of the target — stored on the *source* element in `traceBaselines:`
(the element that holds the link, per §12.1). Validation recomputes the target's
projection hash and compares it to the stored baseline; a mismatch surfaces as
warning **W090**.

The projection hashes the markdown body plus the normative frontmatter fields and
**excludes** editorial/presentation fields (`name`, `displayOrder`, `extRef`,
diagram layout, and `traceBaselines` itself), so cosmetic edits do not raise a
suspect flag.

User-defined links (`links:`, declared in `[linkTypes]` of `.syscribe.toml`) are
trace links too: they are listed, baselined and flagged like any other, keyed by the
target as authored, unless the link type declares `suspect = false`.

**Item-level links (GH #453).** A citation of an anchored requirement item in a
source's body — `REQ-X#grant-keys`, the item written `1. {#grant-keys} …` — is an
item-level trace link (kind `cites`). Its baseline hashes that item's text only, so
W090 fires when that item changes and not when another item is edited, inserted or
reordered. A by-number reference (`REQ-X#5`, `REQ-X item 5`) cannot be baselined —
the number moves when an item is inserted — so `accept` refuses it and asks for an
anchor; a question reference (`PI-Y#Q3`) cannot be baselined either.

**Code symbols (GH #564).** An `implementedBy:` entry `path#symbol` (e.g.
`repo:src/frame.rs#parse_frame`) is tracked too, keyed by the entry as written.
Its baseline hashes the symbol's source text, delimited with the `[matchers]`
function patterns (W009's): from the line where the definition starts to its
closing brace (or, without balanced braces, to the next definition or end of
file). Editing that function makes it suspect; editing the rest of the file does
not. A symbol that is no longer found is W089 (or W023 for a missing file), not
W090.

**Elements without a file of their own (GH #573).** An element a `foreignFormat:`
plugin emits, an element of an `annotationFormat:` package, or one read from a
`.sysml`/`.kerml` file of a `sysmlSubmodel: true` package has no `.md` of its own.
Its baselines live on the anchor — the package `_index.md` that declares the
plugin, annotation format or submodel — under its qualified name:

    elementBaselines:
      "Interfaces::media::MediaItem":
        Interfaces/media/MediaItem.aidl#MediaItem: "blake3:…"

`accept`, `--all` and `--all-unbaselined` write there, and `list` and W090 read
there. An entry for a qualified name the anchor no longer emits is W097.
A baseline that an earlier release wrote into the anchor's own `traceBaselines:`
is not read for the element: its link is listed as unbaselined; accept it again
and delete the stray key. A `FeatureModel` sheet's `featureTree:` entries keep
theirs on the sheet the same way. Rows of an FMEA/TARA sheet cannot be baselined.

Detection is **opt-in and additive**: a link with no baseline is never flagged
during `validate`. `suspect list` still surfaces unbaselined links so coverage
gaps stay discoverable.

## COMMANDS
    list
        Report every suspect link (baselined, target changed) and every
        unbaselined link. Read-only; output is deterministic.

    accept <source> <target>
        Re-baseline one link: capture <target>'s current projection hash into
        <source>'s `traceBaselines` map (for an element without a file of its own,
        its anchor's `elementBaselines`). <source> and <target> may be a stable id
        or a qualified name. It is an error if <target> is not referenced by any
        trace link on <source>. <target> may be an item anchor `REQ-X#slug` that
        <source>'s body cites; the key stored is the citation as written.
        <target> may also be an `implementedBy:` entry `path#symbol` of
        <source>, as written; its symbol's current source text is hashed.

    accept --all
        Re-baseline every currently-suspect link across the model in one pass
        (the W090 set). This reflects review: it clears outstanding suspect flags.

    accept --all-unbaselined
        Onboarding: baseline every link that has NO baseline yet (and whose target
        resolves). Never overwrites an existing baseline, so it cannot clear an
        outstanding suspect flag. Idempotent. Mutually exclusive with --all.

## VALIDATION
W090 is a Warning: draft-visible, non-fatal by default, and gateable in CI with
`--deny W090` (exit code 2 when a suspect link exists).
W097 (an `elementBaselines:` entry for a qualified name that is not one of the
anchor's elements) is a Warning too; `elementBaselines:` anywhere but such an
anchor is W047.

## EXAMPLES
    syscribe -m model/ suspect list
    syscribe -m model/ suspect accept TC-UAV-CARGO-001 REQ-UAV-CARGO-001
    syscribe -m model/ suspect accept <src-id> REQ-TRS-ITEMREF-005#by-number   # one cited item
    syscribe -m model/ suspect accept --all
    syscribe -m model/ suspect accept --all-unbaselined   # one-time onboarding
    syscribe -m model/ validate --deny W090

## SEE ALSO
    validate, trace, links, repos, link-types
