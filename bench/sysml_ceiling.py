#!/usr/bin/env python3
"""Score the upstream SysML v2 of the EPL tasks against their references (PI-BENCH-006).

    sysml_ceiling.py <SysML-v2-Release checkout> [--json] [--syscribe PATH] [--keep DIR]

Each BENCH-EPL task was ported from upstream SysML v2 files (listed in tasks-epl/NOTICE). This
reads those files through a `sysmlSubmodel:` package and scores them with score.py, exactly as
the SysML arm of run.py is scored. A perfect reader scores close to 1.0; what it misses is what
the SysML v2 reader (or the port) loses, so it is the ceiling of the SysML arm on these tasks.
Standard library only.
"""
import argparse
import json
import os
import re
import shutil
import sys
import tempfile

BENCH = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, BENCH)
import run  # noqa: E402
import score  # noqa: E402


def sources(notice_path):
    """Task id -> upstream file paths, from the NOTICE's task-to-source table."""
    with open(notice_path) as f:
        text = f.read()
    table = text.split("Task to source file", 1)[1]
    out, cur = {}, None
    for line in table.splitlines():
        m = re.match(r"\s+(BENCH-EPL-\d+)\s+(\S.*\.sysml)\s*$", line)
        if m:
            cur = m.group(1)
            out[cur] = [m.group(2)]
        elif cur and line.strip().endswith(".sysml"):
            out[cur].append(line.strip())
    return out


def build(upstream, files, dest):
    """A model root holding the upstream files under a `sysmlSubmodel:` package."""
    os.makedirs(dest)
    run.prepare_sysml(dest)
    for rel in files:
        shutil.copy(os.path.join(upstream, rel),
                    os.path.join(dest, run.SYSML_DIR, os.path.basename(rel)))


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("upstream", help="a checkout of github.com/Systems-Modeling/SysML-v2-Release")
    ap.add_argument("--json", action="store_true", help="print the reports as JSON")
    ap.add_argument("--syscribe", help="path to the syscribe binary")
    ap.add_argument("--keep", help="build the models in this directory and keep them")
    a = ap.parse_args(argv)
    syscribe = score.find_syscribe(a.syscribe)
    root = a.keep or tempfile.mkdtemp(prefix="sysml-ceiling-")
    reports = {}
    try:
        for tid, files in sorted(sources(os.path.join(BENCH, "tasks-epl", "NOTICE")).items()):
            dest = os.path.join(root, tid)
            if os.path.exists(dest):
                shutil.rmtree(dest)
            build(a.upstream, files, dest)
            reports[tid] = score.score(syscribe, dest,
                                       os.path.join(BENCH, "tasks-epl", tid, "reference"))
    finally:
        if not a.keep:
            shutil.rmtree(root, ignore_errors=True)
    if a.json:
        print(json.dumps(reports, indent=2, sort_keys=True))
        return 0
    print("| Task | F1 | " + " | ".join("%s R" % c for c in score.CLASSES) + " |")
    print("|---|---|" + "---|" * len(score.CLASSES))
    for tid, r in reports.items():
        print("| %s | %.3f | %s |" % (tid, r["f1"], " | ".join(
            "%.2f" % r["classes"][c]["recall"] for c in score.CLASSES)))
    print("| **mean** | %.3f | |" % run.mean([r["f1"] for r in reports.values()]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
