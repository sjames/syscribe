#!/usr/bin/env python3
"""Run the authoring benchmark (REQ-TRS-BENCH-004, ADR-SYS-BENCH-001).

    run.py --agent-cmd '<command>' [--run <name>] [--sets tasks,tasks-epl]
           [--tasks ID,ID] [--timeout SECONDS] [--syscribe PATH]
    run.py --reference-as-output [...]        # dry run: no model is called
    --tier explicit|natural   which description the model sees (task.md or natural.md)
    --arm syscribe|sysml      what the agent writes: Syscribe Markdown (default), or SysML v2
                              text for structure and behaviour, read through `sysmlSubmodel:`

For each task the prompt (`syscribe --agent-instructions`, then the task description) is
written to the agent command's standard input. The command runs in a fresh, empty directory
and must write the Syscribe model there. The output is then scored against the reference
with score.py. Results: bench/results/<run>/{scores.json, summary.md, <task>/prompt.md,
<task>/model/, <task>/agent.log}.
"""
import argparse
import datetime
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import time

BENCH = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, BENCH)
import score  # noqa: E402

DEFAULT_SETS = ("tasks", "tasks-epl")

INSTRUCTION = """
---

# Task

Write a Syscribe model of the system described below. Write the model files into the current
working directory, which is the model root (put a root `_index.md` there). Use only the stable
ids the description names. When you are done, `syscribe -m . validate` should report no error.

"""


ARMS = ("syscribe", "sysml")

# The SysML v2 control arm (PI-BENCH-006): the same prompt and description, but structure and
# behaviour are written as SysML v2 text. Syscribe reads it through a `sysmlSubmodel:` package,
# so the output is scored by the same scorer as the Markdown arm.
SYSML_DIR = "sysml"
SYSML_INSTRUCTION = """
---

# Arm: SysML v2

Write every structural and behavioural element of the model (part, port, attribute, item,
interface, connection, action and state definitions and usages, and the links between them) as
SysML v2 textual notation, in one or more `.sysml` files in the `sysml/` directory.
`sysml/_index.md` marks that directory as a SysML v2 submodel (`sysmlSubmodel: true`): do not
change it, and put no other `.md` file there. Only the elements SysML v2 has no form for here,
`Requirement`, `TestCase` and `ADR`, are Syscribe Markdown files, outside `sysml/`. A SysML
element satisfies a requirement with `satisfy 'REQ-...' by <element>;`. `syscribe -m . validate`
reads the `.sysml` files: `W541` is a SysML v2 parse error and `W543` lists constructs it did not
read; treat both as problems to fix.
"""
SYSML_MARKDOWN_TYPES = {"Package", "Requirement", "TestCase", "ADR"}


def prepare_sysml(out):
    """Lay out the SysML arm's model root: a root package and the `sysml/` submodel."""
    with open(os.path.join(out, "_index.md"), "w") as f:
        f.write("---\ntype: Package\nname: Model\n---\n")
    os.makedirs(os.path.join(out, SYSML_DIR))
    with open(os.path.join(out, SYSML_DIR, "_index.md"), "w") as f:
        f.write("---\ntype: Package\nname: SysML\nsysmlSubmodel: true\n---\n")


def markdown_structure(syscribe, out):
    """Elements the SysML arm wrote as Markdown though SysML v2 has a form for them."""
    exp = score.run_json(syscribe, out, ["export"])
    found = []
    for e in (exp or {}).get("elements") or []:
        if str(e.get("file", "")).endswith(".md") and e.get("type") not in SYSML_MARKDOWN_TYPES:
            found.append(e.get("qname", ""))
    return sorted(found)


def read_task(task_dir):
    """Parse task.md: (frontmatter dict, body). Frontmatter is flat `key: value` YAML."""
    with open(os.path.join(task_dir, "task.md")) as f:
        text = f.read()
    m = re.match(r"^---\n(.*?)\n---\n?(.*)$", text, re.S)
    if not m:
        raise ValueError("%s/task.md has no frontmatter" % task_dir)
    meta = {}
    key = None
    for line in m.group(1).splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        item = re.match(r"^\s+-\s+(.*)$", line)
        if item and key:
            if not isinstance(meta.get(key), list):
                meta[key] = []
            meta[key].append(item.group(1).strip().strip("\"'"))
            continue
        kv = re.match(r"^([A-Za-z_][A-Za-z0-9_]*):\s*(.*)$", line)
        if kv:
            key, val = kv.group(1), kv.group(2).strip()
            if val.startswith("[") and val.endswith("]"):
                meta[key] = [v.strip().strip("\"'") for v in val[1:-1].split(",") if v.strip()]
            elif val == "":
                meta[key] = []
            else:
                val = val.strip("\"'")
                meta[key] = int(val) if re.fullmatch(r"-?\d+", val) else val
    return meta, m.group(2).strip()


TIERS = ("explicit", "natural")


def read_body(task_dir, tier):
    """The description shown to the model: task.md's body (explicit) or natural.md (natural)."""
    meta, body = read_task(task_dir)
    if tier == "natural":
        with open(os.path.join(task_dir, "natural.md")) as f:
            body = f.read().strip()
    return meta, body


def discover(sets, only, tier="explicit"):
    tasks = []
    for s in sets:
        root = os.path.join(BENCH, s)
        if not os.path.isdir(root):
            continue
        for name in sorted(os.listdir(root)):
            d = os.path.join(root, name)
            if os.path.isfile(os.path.join(d, "task.md")):
                meta, body = read_body(d, tier)
                if only and meta.get("id") not in only:
                    continue
                tasks.append({"set": s, "dir": d, "meta": meta, "body": body})
    return tasks


def agent_instructions(syscribe):
    p = subprocess.run([syscribe, "--agent-instructions"], capture_output=True, text=True)
    if p.returncode != 0:
        sys.exit("run.py: `syscribe --agent-instructions` failed: " + p.stderr)
    return p.stdout


def run_agent(cmd, prompt, cwd, timeout, log_path):
    start = time.monotonic()
    with open(log_path, "w") as log:
        proc = subprocess.Popen(cmd, shell=True, cwd=cwd, stdin=subprocess.PIPE,
                                stdout=log, stderr=subprocess.STDOUT, text=True,
                                start_new_session=True)
        try:
            proc.communicate(prompt, timeout=timeout)
            status = proc.returncode
            timed_out = False
        except subprocess.TimeoutExpired:
            os.killpg(proc.pid, signal.SIGKILL)
            proc.wait()
            status = None
            timed_out = True
        except BrokenPipeError:
            proc.wait()
            status = proc.returncode
            timed_out = False
    return status, timed_out, round(time.monotonic() - start, 2)


def log_mentions_tasks(log_path):
    """True when the agent's log names a task folder: it may have seen a reference model."""
    try:
        with open(log_path, errors="replace") as f:
            text = f.read()
    except OSError:
        return False
    needles = [os.path.join(BENCH, s) for s in DEFAULT_SETS] + ["bench/tasks", "/reference/"]
    return any(n in text for n in needles)


def mean(xs):
    return round(sum(xs) / len(xs), 4) if xs else 0.0


def summarise(entries):
    def row(label, es):
        return "| %s | %d | %.3f | %.3f | %.3f | %.3f |" % (
            label, len(es), mean([e["score"]["validF1"] for e in es]),
            mean([e["score"]["f1"] for e in es]),
            mean([e["score"]["strict"]["f1"] for e in es]),
            mean([1.0 if e["score"]["valid"] else 0.0 for e in es]))

    out = ["| Group | Tasks | Mean validF1 | Mean F1 | Mean strict F1 | Valid fraction |",
           "|---|---|---|---|---|---|"]
    out.append(row("**all**", entries))
    clean = [e for e in entries if not e.get("contaminated")]
    if len(clean) != len(entries):
        out.append(row("**all, contaminated excluded**", clean))
    for key, label in (("set", "set"), ("domain", "domain"), ("difficulty", "difficulty")):
        groups = {}
        for e in entries:
            groups.setdefault(str(e[key]), []).append(e)
        for g in sorted(groups):
            out.append(row("%s: %s" % (label, g), groups[g]))
    out += ["", "| Task | Set | validF1 | F1 | Errors | Agent |", "|---|---|---|---|---|---|"]
    # A contaminated task's log names a task folder: the agent may have seen a reference.
    for e in entries:
        agent = "timed out" if e["timedOut"] else ("exit %s" % e["agentStatus"])
        if e.get("contaminated"):
            agent += ", **contaminated**"
        if e.get("markdownStructure"):
            agent += ", %d Markdown structure elements" % len(e["markdownStructure"])
        out.append("| %s | %s | %.3f | %.3f | %d | %s |" % (
            e["id"], e["set"], e["score"]["validF1"], e["score"]["f1"],
            e["score"]["errors"], agent))
    return "\n".join(out) + "\n"


def write_outputs(run_dir, meta, entries):
    with open(os.path.join(run_dir, "scores.json"), "w") as f:
        json.dump({"meta": meta, "tasks": entries}, f, indent=2, sort_keys=True)
    with open(os.path.join(run_dir, "summary.md"), "w") as f:
        f.write("# Benchmark run `%s`\n\n" % meta["run"])
        f.write("- Agent: `%s`\n- %s\n- Tier: %s; arm: %s; scoring: %s\n\n" % (
            meta.get("agentCmd") or "reference copied (dry run)", meta.get("syscribeVersion", ""),
            meta.get("tier", "explicit"), meta.get("arm", "syscribe"),
            "aligned names (strict F1 in its own column)" if meta.get("aligned", True) else "strict"))
        f.write(summarise(entries))


def rescore(run_dir, syscribe, strict):
    """Recompute every task's score from <run>/<task>/model; agent data is kept."""
    with open(os.path.join(run_dir, "scores.json")) as f:
        data = json.load(f)
    by_id = {t["meta"]["id"]: t for t in discover(DEFAULT_SETS, None)}
    for e in data["tasks"]:
        t = by_id[e["id"]]
        e["score"] = score.score(syscribe, os.path.join(run_dir, e["id"], "model"),
                                 os.path.join(t["dir"], "reference"), strict=strict)
        e.setdefault("tier", data["meta"].get("tier", "explicit"))
    data["meta"]["aligned"] = not strict
    data["meta"].setdefault("tier", "explicit")
    write_outputs(run_dir, data["meta"], data["tasks"])
    print("rescored %s" % run_dir)
    return 0


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    mode = ap.add_mutually_exclusive_group(required=True)
    mode.add_argument("--agent-cmd", help="shell command: prompt on stdin, writes the model into its cwd")
    mode.add_argument("--reference-as-output", action="store_true",
                      help="copy each reference instead of calling a model (harness check)")
    mode.add_argument("--rescore", metavar="RUN_DIR",
                      help="re-score the saved outputs of a run with the current scorer")
    ap.add_argument("--run", help="run name (default: a timestamp)")
    ap.add_argument("--results", default=os.path.join(BENCH, "results"), help="results directory")
    ap.add_argument("--sets", default=",".join(DEFAULT_SETS), help="task sets (folders under bench/)")
    ap.add_argument("--tasks", help="comma-separated task ids")
    ap.add_argument("--tier", choices=TIERS, default="explicit",
                    help="explicit: task.md (identifiers spelled out); natural: natural.md (default explicit)")
    ap.add_argument("--arm", choices=ARMS, default="syscribe",
                    help="syscribe: Markdown model (default); sysml: SysML v2 text for structure")
    ap.add_argument("--strict", action="store_true", help="score without name alignment")
    ap.add_argument("--timeout", type=float, default=900, help="seconds per task (default 900)")
    ap.add_argument("--syscribe", help="path to the syscribe binary")
    a = ap.parse_args(argv)

    syscribe = score.find_syscribe(a.syscribe)
    if a.rescore:
        return rescore(a.rescore, syscribe, a.strict)
    only = set(t.strip() for t in a.tasks.split(",")) if a.tasks else None
    tasks = discover([s.strip() for s in a.sets.split(",") if s.strip()], only, a.tier)
    if not tasks:
        sys.exit("run.py: no tasks selected")

    run = a.run or datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    run_dir = os.path.join(a.results, run)
    os.makedirs(run_dir, exist_ok=True)
    preamble = agent_instructions(syscribe)

    entries = []
    for t in tasks:
        tid = t["meta"]["id"]
        tdir = os.path.join(run_dir, tid)
        out = os.path.join(tdir, "model")
        if os.path.exists(tdir):
            shutil.rmtree(tdir)
        os.makedirs(out)
        arm_note = SYSML_INSTRUCTION if a.arm == "sysml" else ""
        prompt = preamble + INSTRUCTION + arm_note + t["body"] + "\n"
        with open(os.path.join(tdir, "prompt.md"), "w") as f:
            f.write(prompt)
        reference = os.path.join(t["dir"], "reference")
        if a.reference_as_output:
            shutil.rmtree(out)
            shutil.copytree(reference, out)
            status, timed_out, secs = 0, False, 0.0
        else:
            if a.arm == "sysml":
                prepare_sysml(out)
            status, timed_out, secs = run_agent(a.agent_cmd, prompt, out, a.timeout,
                                                os.path.join(tdir, "agent.log"))
        rep = score.score(syscribe, out, reference, strict=a.strict)
        contaminated = (not a.reference_as_output) and log_mentions_tasks(
            os.path.join(tdir, "agent.log"))
        entry = {
            "id": tid, "set": t["set"], "domain": t["meta"].get("domain", ""),
            "difficulty": t["meta"].get("difficulty", ""),
            "agentStatus": status, "timedOut": timed_out, "seconds": secs, "score": rep,
            "contaminated": contaminated, "tier": a.tier, "arm": a.arm,
        }
        if a.arm == "sysml":
            # Structure written as Markdown would score the Markdown format, not SysML v2.
            entry["markdownStructure"] = markdown_structure(syscribe, out)
        entries.append(entry)
        print("%-16s validF1 %.3f  F1 %.3f  errors %d%s" % (
            tid, rep["validF1"], rep["f1"], rep["errors"],
            ("  (timed out)" if timed_out else "") + ("  (CONTAMINATED)" if contaminated else "")
            + ("  (%d Markdown structure elements)" % len(entry["markdownStructure"])
               if entry.get("markdownStructure") else "")),
            flush=True)

    meta = {"run": run, "agentCmd": a.agent_cmd, "referenceAsOutput": a.reference_as_output,
            "tier": a.tier, "arm": a.arm, "aligned": not a.strict,
            "timeout": a.timeout, "syscribeVersion": subprocess.run(
                [syscribe, "--version"], capture_output=True, text=True).stdout.strip()}
    write_outputs(run_dir, meta, entries)
    print("wrote %s" % run_dir)
    return 0


if __name__ == "__main__":
    sys.exit(main())
