---
type: ReviewRecord
id: RR-TRS-002
name: Owner approval of the next scope change made while fixing GH #604
status: closed
reviewType: requirements_review
reviewDate: "2026-12-20"
reviewedBy: [sjames]
recordedAt: "https://github.com/sjames/syscribe/issues/604"
reviews:
  - REQ-TRS-NEXT-001
  - REQ-TRS-NEXT-002
---

The owner approved extending `next` beyond leaves: a `todo` or `in_progress` composite whose
steps are all `done` is offered as work to close ("all N step(s) done — close it or add steps"),
with a stable `kind` in `--json`. REQ-TRS-NEXT-002 states the rule; REQ-TRS-NEXT-001 carries a
scope-change amendment citing this record.
