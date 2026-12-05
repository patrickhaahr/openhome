import tempfile
import unittest
from pathlib import Path

from doc_links import broken, targets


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


if __name__ == "__main__":
    unittest.main()
