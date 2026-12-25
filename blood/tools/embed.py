import base64
import sqlite3
import sys
import tempfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MIGRATIONS = ROOT / "blood/api/db/generated/migrations.blood"
DATABASES = ROOT / "blood/api/testkit/generated/databases.blood"
SNAPSHOT = ROOT / "blood/dashboard/demo/generated/snapshot.blood"
RECORDED = ROOT / "dashboard/src/lib/demo/snapshot.json.zst"
SEEDED_AT = "2026-12-24 12:00:00"
SOURCES = {"MAIN": "migrations", "NOOP": "noop_migrations", "FOOD": "food_migrations"}


def raw_string(text: str) -> str:
    if '"#' in text:
        raise SystemExit('a migration contains "#, which ends a raw string')
    return f'r#"{text}"#'


def ordered(folder: str) -> list[Path]:
    return sorted(
        (ROOT / "api" / folder).glob("*.up.sql"),
        key=lambda path: int(path.name.split("_", 1)[0]),
    )


def migrations(name: str, folder: str) -> str:
    items = []
    for up in ordered(folder):
        version, rest = up.name.removesuffix(".up.sql").split("_", 1)
        down = up.with_name(up.name.replace(".up.sql", ".down.sql"))
        items.append(
            "    Migration {\n"
            f"        version: {int(version)}\n"
            f'        description: "{rest.replace("_", " ")}"\n'
            f"        up: {raw_string(up.read_text())}\n"
            f"        down: {raw_string(down.read_text())}\n"
            "    }\n"
        )
    return f"pub const {name}: [Migration; {len(items)}] = [\n{''.join(items)}]\n"


def migrated(folder: str) -> bytes:
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "image.db"
        database = sqlite3.connect(path)
        database.execute("PRAGMA page_size = 512")
        database.create_function("current_timestamp", 0, lambda: SEEDED_AT)
        for up in ordered(folder):
            database.executescript(up.read_text())
        database.execute("VACUUM")
        database.close()
        return path.read_bytes()


def image(name: str, folder: str) -> str:
    packed = zlib.compress(migrated(folder), 9, wbits=-15)
    return f'priv const {name}_IMAGE: str = "{base64.b64encode(packed).decode()}"\n'


def generated(namespace: str, render) -> str:
    constants = "\n".join(render(name, folder) for name, folder in SOURCES.items())
    return f"namespace {namespace}\n\n{constants}"


def snapshot() -> str:
    return f'namespace dashboard.demo\n\npriv const RECORDED: str = "{base64.b64encode(RECORDED.read_bytes()).decode()}"\n'


def dumps(text: str) -> list[list[str]]:
    result = []
    for line in text.splitlines():
        if "_IMAGE: str" in line:
            database = sqlite3.connect(":memory:")
            database.deserialize(zlib.decompress(base64.b64decode(line.split('"')[1]), wbits=-15))
            result.append(list(database.iterdump()))
    return result


def is_current(target: Path, text: str) -> bool:
    if not target.exists():
        return False
    committed = target.read_text()
    return committed == text or (target == DATABASES and dumps(committed) == dumps(text))


def main() -> None:
    outputs = {MIGRATIONS: generated("db", migrations), DATABASES: generated("app", image), SNAPSHOT: snapshot()}
    for target, text in outputs.items():
        if is_current(target, text):
            continue
        if sys.argv[1:] == ["--check"]:
            raise SystemExit(f"{target.relative_to(ROOT)} is stale; run just blood-embed")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)


main()
