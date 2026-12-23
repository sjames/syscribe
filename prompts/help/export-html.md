# export-html — generate a standalone offline HTML site for the model

Render the whole model as a self-contained, multi-file static HTML site that
works directly from `file://` — no web server, no network access. Every asset
(stylesheet, Mermaid runtime, search) is bundled and referenced by relative
path, so the output directory can be zipped, copied, or opened straight from
disk.

## SYNOPSIS
    syscribe -m <root> export-html [--out <dir>] [--css <file>] [--repos] [--as-of YYYY-MM-DD]

## OPTIONS

  --out <dir>     Output directory (default: `html`). Created if missing.
  --css <file>    Use this CSS file verbatim as the site stylesheet instead of
                  the bundled default theme.
  --repos         Multi-repo composition (GH #548): build `reports/coverage.html`
                  over the `coverage --repos` view — the peer requirements of a
                  `[repos]` model that local elements reference, judged by local
                  test cases and derivations only, tagged `repo <alias>` and listed with their state
                  under "Peer requirements referenced by local elements". A peer
                  requirement gets no element page. Without `--repos` the site is
                  unchanged.
  --as-of <date>  Add `reports/agenda.html` (what recurs or expires, as of the
                  date; `syscribe help due`) and the as-of codes (W780–W783,
                  I780, I781, W943) to the validation report. Without it the site
                  reads no clock.

## Output layout

    <out>/
      index.html                  model overview + offline search box
      style.css                   the default theme (or your --css file)
      mermaid.min.js              bundled Mermaid runtime (offline)
      search.js                   client-side search over an inline index
      search-index.json           {qname,id,type,name,url} per element
      all-elements.html           complete element listing (every element, grouped)
      elements/<sanitized>.html   one page per element; its sidebar is a focused
                                  tree: top-level packages, the siblings along the
                                  path to the element, and its children
      reports/validation.html     validation findings
      reports/coverage.html       requirement-verification coverage
      reports/traceability.html   requirements × derivedFrom × verifying tests
      reports/heat.html           heat report

Element page filenames are the qualified name with `::` and `/` replaced by
`__` (e.g. `Requirements::REQ-FX-001` → `elements/Requirements__REQ-FX-001.html`).

Each element page shows its identity (name, type, qname, stable id, status), a
frontmatter table with cross-references rendered as links, the rendered Markdown
documentation (user-defined `links:` render as one linked `links.<type>` row per
link type; inbound ones appear under the type's inverse, or `<type> (inbound)`),
and an inlined diagram (SVG for block diagrams, client-side
Mermaid for `diagramKind: Mermaid`). A package page (or any element that owns
children) adds a `<section id="members">` listing its direct members — each
linked to its element page, with type, name and status — generated from the
directory tree; an empty package shows an explicit "No members." state.

## Offline guarantee

No generated page loads anything over the network. Search works without
`fetch()`: the index is also embedded inline in `index.html` as
`window.SEARCH_INDEX`.

## Theming a custom stylesheet

A `--css` author can target the class names the generator emits:

  .sitenav          the namespace navigation tree (`a.active` = current page)
  .content          the main column
  .badge            the element-type chip (also `.badge-<type-lowercased>`)
  .meta             the identity/status line under the title
  .fm-table         the frontmatter key/value table
  .doc              the rendered Markdown documentation block
  #members          the generated member list of a package (`p.empty` when none)
  .diagram          the inlined SVG / Mermaid container
  .refs             a resolved cross-reference list
  .search-box       the search input on the index page
  .search-results   the search result list
  pre.mermaid       a Mermaid source block (rendered client-side)
