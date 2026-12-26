import pathlib
import tarfile

MOBILE = pathlib.Path(__file__).resolve().parents[1]
API = MOBILE.parent / "api"
FRAMEWORK = pathlib.PurePosixPath("package/blood/native")
SHARED = [
    "backlight/contract.blood",
    "backlight/selection.blood",
    "calendar/copenhagen.blood",
    "calendar/day.blood",
    "calendar/moment.blood",
    "fitness/contract.blood",
]
WORKSPACE = b'''Workspace { members: [".app", ".blood-native/native"], toolchain: "0.0.23" }
'''
PACKAGE = b"""Package {
    name: "phone"
    version: "0.1.0"
    deps: [Dep { name: "native", source: .Path { path: "../.blood-native/native" } }]
}
"""


def is_shipped(name):
    return name.endswith(".blood") and not name.endswith("_tests.blood")


def framework_files():
    [archive] = (MOBILE / "vendor").glob("blood-native-*.tgz")
    with tarfile.open(archive) as package:
        members = [(pathlib.PurePosixPath(member.name), member) for member in package]
        files = {path.name: package.extractfile(member).read() for path, member in members if path.parent == FRAMEWORK and is_shipped(path.name)}
    return files | {path.name: path.read_bytes() for path in (MOBILE / "testing").glob("*.blood")}


def app_files():
    sources = [path for path in (MOBILE / "src").rglob("*.blood") if is_shipped(path.name)]
    own = {str(path.relative_to(MOBILE / "src")): path.read_bytes() for path in sources}
    shared = {f"contract/{name}": (API / name).read_bytes() for name in SHARED}
    return own | shared | {"package.blood": PACKAGE}


def fill(folder, files):
    for path in folder.rglob("*"):
        if path.is_file() and str(path.relative_to(folder)) not in files:
            path.unlink()
    for name, content in files.items():
        path = folder / name
        if not path.exists() or path.read_bytes() != content:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)


fill(MOBILE / ".blood-native/native", framework_files())
fill(MOBILE / ".app", app_files())
if not (MOBILE / "workspace.blood").exists():
    (MOBILE / "workspace.blood").write_bytes(WORKSPACE)
