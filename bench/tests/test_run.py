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
