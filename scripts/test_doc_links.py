import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from doc_links import broken, env_outside_git_hooks, targets


class Targets(unittest.TestCase):
    def test_keeps_relative_paths_and_drops_urls_anchors_and_fences(self):
        md = "[a](docs/a.md#x) [b](https://x.y) [c](#top) [d](mailto:a@b) ```\n[e](gone.md)\n``` [f](../f.md \"t\")"
        self.assertEqual(targets(md), ["docs/a.md", "../f.md"])


class Broken(unittest.TestCase):
    def test_resolves_links_relative_to_the_source_file(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / "sub").mkdir()
            (root / "here.md").write_text("")
            source = root / "sub" / "doc.md"
            self.assertEqual(broken(source, "[ok](../here.md) [gone](missing.md)"), ["missing.md"])

    def test_git_ignored_targets_live_on_one_host_only_even_inside_a_commit_hook(self):
        with tempfile.TemporaryDirectory() as d:
            subprocess.run(["git", "init", "-q", d], env=env_outside_git_hooks(), check=True)
            (Path(d) / ".gitignore").write_text("*.local\n")
            with mock.patch.dict(os.environ, {"GIT_DIR": "/set-by-a-hook"}):
                self.assertEqual(broken(Path(d) / "doc.md", "[key](keys/host.local) [gone](gone.md)"), ["gone.md"])


if __name__ == "__main__":
    unittest.main()
