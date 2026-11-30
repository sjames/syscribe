---
type: Requirement
id: REQ-TRS-VIEWTAB-006
name: "LaTeX table views set width columns ragged and wrap long mark notes"
status: approved
reqDomain: software
reqClass: system
tags:
  - cli
  - documents
  - view
---

The LaTeX form of a table view (`view render --format latex`, `view()` in a template) shall lay out without justified narrow columns or overfull notes (GH #536).

1. {#ragged} A column with `width:` is `>{\raggedright\arraybackslash}p{<width>}` (`\raggedleft` for `align: right`, `\centering` for `align: center`), so its text is not justified or hyphenated. The document loads the `array` package.
2. {#note} A mark note spans the table in a wrapping column: when every column has a width, the sum of the widths and the column separation; otherwise, for a note longer than 60 characters, the line width less the column separation. A shorter note stays on one line (`l`), so a narrow table is not widened by it.
