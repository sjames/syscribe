"""TC-TRS-BENCH-001 — the benchmark task sets (REQ-TRS-BENCH-002)."""
import json
import re
import os
import subprocess
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(HERE)
sys.path.insert(0, BENCH)
import run  # noqa: E402
import score  # noqa: E402

SYSCRIBE = score.find_syscribe(None)


def task_dirs(s):
    root = os.path.join(BENCH, s)
    if not os.path.isdir(root):
        return []
    return [os.path.join(root, n) for n in sorted(os.listdir(root))
            if os.path.isfile(os.path.join(root, n, "task.md"))]


ALL = [("tasks", d) for d in task_dirs("tasks")] + [("tasks-epl", d) for d in task_dirs("tasks-epl")]


class TaskSetTest(unittest.TestCase):
    def test_sizes_and_licence(self):
        own = task_dirs("tasks")
        self.assertGreaterEqual(len(own), 12)
        domains = {run.read_task(d)[0].get("domain") for d in own}
        self.assertGreaterEqual(len(domains), 6, domains)
        self.assertGreaterEqual(len(task_dirs("tasks-epl")), 5)
        with open(os.path.join(BENCH, "tasks-epl", "LICENSE")) as f:
            self.assertIn("Eclipse Public License - v 2.0", f.read())
        self.assertTrue(os.path.isfile(os.path.join(BENCH, "tasks-epl", "NOTICE")))

    def test_task_md_well_formed(self):
        ids = set()
        for s, d in ALL:
            with self.subTest(task=d):
                meta, body = run.read_task(d)
                prefix = "BENCH-EPL-" if s == "tasks-epl" else "BENCH-"
                self.assertRegex(str(meta.get("id")), "^" + prefix + r"[0-9]{3}$")
                self.assertNotIn(meta["id"], ids)
                ids.add(meta["id"])
                self.assertTrue(meta.get("domain"))
                self.assertIn(meta.get("difficulty"), (1, 2, 3, 4, 5))
                self.assertIsInstance(meta.get("constructs"), list)
                self.assertTrue(meta["constructs"])
                self.assertTrue(body)
                if s == "tasks-epl":
                    self.assertTrue(meta.get("source"))
                self.assertTrue(os.path.isdir(os.path.join(d, "reference")))

    def test_description_names_every_stable_id(self):
        for _, d in ALL:
            with self.subTest(task=d):
                _, body = run.read_task(d)
                p = subprocess.run([SYSCRIBE, "-m", os.path.join(d, "reference"), "export"],
                                   capture_output=True, text=True)
                elements = json.loads(p.stdout)["elements"]
                for e in elements:
                    sid = (e.get("frontmatter") or {}).get("id")
                    if sid:
                        self.assertIn(str(sid), body, "%s not named in the description" % sid)

    def test_natural_descriptions(self):
        banned = re.compile(r"\b(part definitions?|part usages?|ports?|port definitions?|attributes?|"
                            r"typed by|speciali[sz](?:es|ation|ed|e)|subsets?|redefines?|satisfies|"
                            r"verifies|derivedFrom|allocations?|packages?|state machines?|"
                            r"action definitions?|syscribe|sysml|yaml|frontmatter)\b", re.I)
        for _, d in ALL:
            with self.subTest(task=d):
                with open(os.path.join(d, "natural.md")) as f:
                    text = f.read()
                self.assertNotIn("`", text)
                self.assertIsNone(banned.search(text), banned.search(text) and banned.search(text).group(0))
                p = subprocess.run([SYSCRIBE, "-m", os.path.join(d, "reference"), "export"],
                                   capture_output=True, text=True)
                for e in json.loads(p.stdout)["elements"]:
                    sid = (e.get("frontmatter") or {}).get("id")
                    if sid:
                        self.assertIn(str(sid), text)

    def test_references_validate(self):
        for _, d in ALL:
            with self.subTest(task=d):
                p = subprocess.run([SYSCRIBE, "-m", os.path.join(d, "reference"), "validate", "--json"],
                                   capture_output=True, text=True)
                findings = json.loads(p.stdout)
                errors = [f for f in findings if f.get("severity") == "error"]
                self.assertEqual(errors, [])


if __name__ == "__main__":
    unittest.main()
