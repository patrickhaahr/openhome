import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SKIPPED = ("/upstream/", "/vendor/", "/.pio/", "/node_modules/", "dashboard/.intent/")
LINK = re.compile(r"\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")


def targets(markdown: str) -> list[str]:
    fenced = re.sub(r"```.*?```", "", markdown, flags=re.S)
    return [
        t.split("#", 1)[0]
        for t in LINK.findall(fenced)
        if not re.match(r"^[a-z][a-z0-9+.-]*:", t) and not t.startswith("#")
    ]


def env_outside_git_hooks() -> dict[str, str]:
    return {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}


def git_ignored(source: Path, target: str) -> bool:
    check = ["git", "check-ignore", "-q", target]
    return subprocess.run(check, cwd=source.parent, env=env_outside_git_hooks(), capture_output=True).returncode == 0


def broken(source: Path, markdown: str) -> list[str]:
    return [t for t in targets(markdown) if t and not (source.parent / t).exists() and not git_ignored(source, t)]


def main() -> int:
    out = subprocess.run(["git", "ls-files", "--cached", "--others", "--exclude-standard", "*.md"], cwd=ROOT, capture_output=True, text=True, check=True).stdout
    failures = [
        f"{p}: {t}"
        for p in out.splitlines()
        if not any(s in f"/{p}" for s in SKIPPED) and (ROOT / p).is_file()
        for t in broken(ROOT / p, (ROOT / p).read_text(errors="ignore"))
    ]
    for f in failures:
        print(f"broken link {f}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
