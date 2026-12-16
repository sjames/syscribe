"""TC-TRS-BENCH-003 — the benchmark run harness (REQ-TRS-BENCH-004)."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(HERE)
RUN = os.path.join(BENCH, "run.py")
sys.path.insert(0, BENCH)
import run  # noqa: E402


def first_ids(n):
    return [t["meta"]["id"] for t in run.discover(run.DEFAULT_SETS, None)][:n]


class RunTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="bench-run-")

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def harness(self, *args):
        p = subprocess.run([sys.executable, RUN, "--results", self.tmp, "--run", "r"] + list(args),
                           capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        with open(os.path.join(self.tmp, "r", "scores.json")) as f:
            return json.load(f)["tasks"]

    def test_dry_run_scores_one(self):
        tasks = self.harness("--reference-as-output")
        self.assertEqual(len(tasks), len(run.discover(run.DEFAULT_SETS, None)))
        self.assertTrue({t["set"] for t in tasks} >= {"tasks", "tasks-epl"})
        for t in tasks:
            self.assertEqual(t["score"]["validF1"], 1.0, t["id"])
        self.assertTrue(os.path.isfile(os.path.join(self.tmp, "r", "summary.md")))

    def test_agent_writing_nothing_scores_zero(self):
        tasks = self.harness("--agent-cmd", "cat > /dev/null", "--tasks", ",".join(first_ids(2)))
        self.assertEqual(len(tasks), 2)
        for t in tasks:
            self.assertEqual(t["score"]["f1"], 0.0)
            self.assertEqual(t["agentStatus"], 0)

    def test_timeout(self):
        tasks = self.harness("--agent-cmd", "sleep 30", "--timeout", "1",
                             "--tasks", first_ids(1)[0])
        self.assertTrue(tasks[0]["timedOut"])
        self.assertEqual(tasks[0]["score"]["validF1"], 0.0)

    def test_log_naming_a_task_folder_is_contaminated(self):
        tid = first_ids(1)[0]
        tasks = self.harness("--agent-cmd", "cat > /dev/null; echo grep bench/tasks-epl/X/reference/a.md",
                             "--tasks", tid)
        self.assertTrue(tasks[0]["contaminated"])
        tasks = self.harness("--agent-cmd", "cat > /dev/null", "--tasks", tid)
        self.assertFalse(tasks[0]["contaminated"])
        with open(os.path.join(self.tmp, "r", "summary.md")) as f:
            self.assertNotIn("contaminated excluded", f.read())

    def test_natural_tier_uses_natural_md(self):
        tid = first_ids(1)[0]
        self.harness("--agent-cmd", "cat > /dev/null", "--tier", "natural", "--tasks", tid)
        t = run.discover(run.DEFAULT_SETS, {tid})[0]
        with open(os.path.join(t["dir"], "natural.md")) as f:
            natural = f.read().strip()
        with open(os.path.join(self.tmp, "r", tid, "prompt.md")) as f:
            prompt = f.read()
        self.assertIn(natural, prompt)
        self.assertNotIn(t["body"], prompt)

    def test_sysml_arm_lays_out_submodel_and_flags_markdown_structure(self):
        tid = first_ids(1)[0]
        # An agent that writes its structure as Markdown instead of SysML v2.
        tasks = self.harness(
            "--agent-cmd", "cat > /dev/null; printf -- '---\\ntype: PartDef\\nname: Pump\\n---\\nP.\\n' > Pump.md",
            "--arm", "sysml", "--tasks", tid)
        self.assertEqual(tasks[0]["arm"], "sysml")
        self.assertEqual(tasks[0]["markdownStructure"], ["Pump"])
        model = os.path.join(self.tmp, "r", tid, "model")
        with open(os.path.join(model, run.SYSML_DIR, "_index.md")) as f:
            self.assertIn("sysmlSubmodel: true", f.read())
        with open(os.path.join(self.tmp, "r", tid, "prompt.md")) as f:
            self.assertIn("# Arm: SysML v2", f.read())
        # The Markdown arm neither lays out a submodel nor checks for one.
        tasks = self.harness("--agent-cmd", "cat > /dev/null", "--tasks", tid)
        self.assertNotIn("markdownStructure", tasks[0])
        self.assertFalse(os.path.exists(os.path.join(model, run.SYSML_DIR)))

    def test_ceiling_reads_every_epl_tasks_upstream_files(self):
        import sysml_ceiling
        src = sysml_ceiling.sources(os.path.join(BENCH, "tasks-epl", "NOTICE"))
        epl = [t["meta"]["id"] for t in run.discover(["tasks-epl"], None)]
        self.assertEqual(sorted(src), sorted(epl))
        for tid, files in src.items():
            self.assertTrue(files and all(f.endswith(".sysml") for f in files), tid)

    def test_rescore_recomputes_from_saved_outputs(self):
        tid = first_ids(1)[0]
        self.harness("--agent-cmd", "cat > /dev/null", "--tasks", tid)
        t = run.discover(run.DEFAULT_SETS, {tid})[0]
        out = os.path.join(self.tmp, "r", tid, "model")
        shutil.rmtree(out)
        shutil.copytree(os.path.join(t["dir"], "reference"), out)
        p = subprocess.run([sys.executable, RUN, "--rescore", os.path.join(self.tmp, "r")],
                           capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        with open(os.path.join(self.tmp, "r", "scores.json")) as f:
            tasks = json.load(f)["tasks"]
        self.assertEqual(tasks[0]["score"]["validF1"], 1.0)
        self.assertEqual(tasks[0]["agentStatus"], 0)

    def test_prompt_never_contains_reference(self):
        self.harness("--agent-cmd", "cat > /dev/null")
        for t in run.discover(run.DEFAULT_SETS, None):
            with self.subTest(task=t["meta"]["id"]):
                with open(os.path.join(self.tmp, "r", t["meta"]["id"], "prompt.md")) as f:
                    prompt = f.read()
                self.assertIn(t["body"], prompt)
                ref = os.path.join(t["dir"], "reference")
                for dp, _, files in os.walk(ref):
                    for fn in files:
                        with open(os.path.join(dp, fn)) as f:
                            text = f.read().strip()
                        # Every reference file has frontmatter; its full text never reaches the prompt.
                        self.assertNotIn(text, prompt, os.path.join(dp, fn))


if __name__ == "__main__":
    unittest.main()
