import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RUST_TEST = re.compile(r"#\[(?:tokio::)?test\b[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*(?:pub\s+)?(?:async\s+)?fn\s+(\w+)")
PYTHON_TEST = re.compile(r"^    def test_(\w+)\(", re.MULTILINE)
VITEST_TEST = re.compile(r'\b(?:test|it)(?:\.each\(.*?\))?\(\s*["`]((?:[^"`\\]|\\.)*)["`]', re.DOTALL)
KOTLIN_TEST = re.compile(r"@Test\s+fun\s+(\w+)\(")
CAPITAL = re.compile(r"(?<!^)([A-Z])")
BLOOD_TEST = re.compile(r'^test "((?:[^"\\]|\\.)*)"', re.MULTILINE)
RUST_PACKAGES = ("api", "cli", "mcp")
ADAPTER_TESTS = ("api", "adapter")


def named_tests(paths: list[Path], pattern: re.Pattern) -> dict[str, list[str]]:
    found = {}
    for path in paths:
        names = [name.replace("_", " ") for name in pattern.findall(path.read_text())]
        if names:
            found[str(path.relative_to(ROOT))] = names
    return found


def rust_tests(package: str) -> dict[str, list[str]]:
    return named_tests([path for folder in ("src", "tests") for path in sorted((ROOT / package / folder).rglob("*.rs"))], RUST_TEST)


def script_tests() -> dict[str, list[str]]:
    return named_tests(sorted((ROOT / "scripts").glob("test_*.py")), PYTHON_TEST)


def dashboard_tests() -> dict[str, list[str]]:
    return named_tests(sorted((ROOT / "dashboard/tests").rglob("*.test.ts*")), VITEST_TEST)


def phone_tests() -> dict[str, list[str]]:
    found = named_tests(sorted((ROOT / "mobile/e2e/src").rglob("*Test.kt")), KOTLIN_TEST)
    return {path: [CAPITAL.sub(r" \1", name).lower() for name in names] for path, names in found.items()}


def tested_package(test: Path) -> str:
    folders = test.relative_to(ROOT / "blood").parts
    return "mcp" if folders[:2] == ADAPTER_TESTS else folders[0]


def blood_tests(package: str) -> Counter:
    titles = Counter()
    for path in (ROOT / "blood").rglob("*_tests.blood"):
        if tested_package(path) == package:
            titles.update(BLOOD_TEST.findall(path.read_text()))
    return titles


def report(package: str, sources: dict[str, list[str]], only: str) -> int:
    ported = blood_tests(package)
    missing = total = 0
    for path, names in sources.items():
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
    print(f"{package}: {total - missing} of {total} source tests ported")
    return missing


only = sys.argv[1] if len(sys.argv) > 1 else ""
suites = {package: rust_tests(package) for package in RUST_PACKAGES} | {"gates": script_tests(), "dashboard": dashboard_tests(), "mobile": phone_tests()}
sys.exit(1 if sum([report(package, sources, only) for package, sources in suites.items()]) else 0)
