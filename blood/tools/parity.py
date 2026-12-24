import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RUST_TEST = re.compile(r"#\[(?:tokio::)?test\b[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*(?:pub\s+)?(?:async\s+)?fn\s+(\w+)")
BLOOD_TEST = re.compile(r'^test "((?:[^"\\]|\\.)*)"', re.MULTILINE)
PACKAGES = {package: (f"{package}/src", f"{package}/tests") for package in ("api", "cli", "mcp")}


def rust_tests(folders: tuple[str, ...]) -> dict[str, list[str]]:
    found = {}
    for folder in folders:
        for path in sorted((ROOT / folder).rglob("*.rs")):
            names = [name.replace("_", " ") for name in RUST_TEST.findall(path.read_text())]
            if names:
                found[str(path.relative_to(ROOT))] = names
    return found


def blood_tests(package: str) -> Counter:
    titles = Counter()
    for path in (ROOT / "blood" / package).rglob("*_tests.blood"):
        titles.update(BLOOD_TEST.findall(path.read_text()))
    return titles


def report(package: str, only: str) -> int:
    ported = blood_tests(package)
    missing = total = 0
    for path, names in rust_tests(PACKAGES[package]).items():
        absent = []
        for name in names:
            total += 1
            if ported[name]:
                ported[name] -= 1
            else:
                absent.append(name)
        missing += len(absent)
        if absent and only in path:
            print(f"{path}: {len(names) - len(absent)}/{len(names)}")
            for name in absent:
                print(f"  missing: {name}")
    print(f"{package}: {total - missing} of {total} Rust tests ported")
    return missing


only = sys.argv[1] if len(sys.argv) > 1 else ""
sys.exit(1 if sum([report(package, only) for package in PACKAGES]) else 0)
