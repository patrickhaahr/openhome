import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parent.parent / "runtime/alexa-block.sh"

STUB = '''#!/usr/bin/env python3
import json
import os
from pathlib import Path
import sys

state = Path(os.environ["ALEXA_TEST_STATE"])
mounts_file = Path(os.environ["ALEXA_BLOCK_MOUNTS"])
log_file = state / "calls.jsonl"
name = Path(sys.argv[0]).name


def record(entry):
    with log_file.open("a") as fh:
        fh.write(json.dumps(entry) + "\\n")


def read_binds():
    path = state / "binds.json"
    return json.loads(path.read_text()) if path.exists() else {}


def write_binds(binds):
    (state / "binds.json").write_text(json.dumps(binds))
    foreign = state / "foreign.mounts"
    lines = foreign.read_text().splitlines() if foreign.exists() else []
    for target in binds:
        lines.append(f"bind {target} ext4 rw 0 0")
    mounts_file.write_text("\\n".join(lines) + ("\\n" if lines else ""))


if name == "timeout":
    args = sys.argv[1:]
    if len(args) >= 2 and args[0] == "-t":
        args = args[2:]
    os.execvp(args[0], args)
elif name == "mount":
    assert sys.argv[1] == "--bind", sys.argv
    source, target = sys.argv[2], sys.argv[3]
    binds = read_binds()
    binds[target] = source
    write_binds(binds)
    record({"cmd": "mount", "source": source, "target": target})
elif name == "umount":
    target = sys.argv[1]
    binds = read_binds()
    binds.pop(target, None)
    write_binds(binds)
    record({"cmd": "umount", "target": target})
elif name == "stat":
    target = sys.argv[-1]
    binds = read_binds()
    resolved = binds.get(target, target)
    st = os.stat(resolved)
    print(f"{st.st_dev}:{st.st_ino}")
elif name == "luna-send-n":
    record({"cmd": "luna", "args": sys.argv[1:]})
    uri = sys.argv[-2]
    payload = json.loads(sys.argv[-1])
    fail_lock = os.environ.get("ALEXA_TEST_FAIL_LOCK", "")
    if uri.endswith("/closeByAppId") and os.environ.get("ALEXA_TEST_FAIL_CLOSE") == "1":
        sys.exit(1)
    if uri.endswith("/lockApp") and payload.get("id") == fail_lock:
        print('{"returnValue":false,"errorText":"simulated"}')
        sys.exit(0)
    print('{"returnValue":true}')
elif name == "ls-control":
    record({"cmd": "ls-control", "args": sys.argv[1:]})
else:
    sys.exit(2)
'''


class AlexaBlockTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name)
        self.root = self.base / "root"
        self.state = self.base / "state"
        self.bin = self.base / "bin"
        self.proc = self.base / "proc"
        for directory in (self.root / "tmp", self.state, self.bin, self.proc):
            directory.mkdir(parents=True)
        self.mounts = self.state / "mounts"
        self.mounts.write_text("")
        stub = self.bin / "stub"
        stub.write_text(STUB)
        stub.chmod(0o755)
        for tool in ("timeout", "mount", "umount", "stat", "luna-send-n", "ls-control"):
            (self.bin / tool).symlink_to(stub)
        self.env = dict(
            os.environ,
            PATH=str(self.bin) + os.pathsep + os.environ["PATH"],
            ALEXA_TEST_STATE=str(self.state),
            ALEXA_BLOCK_ROOT=str(self.root),
            ALEXA_BLOCK_LUNA_SEND=str(self.bin / "luna-send-n"),
            ALEXA_BLOCK_LS_CONTROL=str(self.bin / "ls-control"),
            ALEXA_BLOCK_MOUNTS=str(self.mounts),
            ALEXA_BLOCK_PROC=str(self.proc),
        )

    def populate_tv_files(self, include_blocked_list=True):
        for rel in (
            "usr/palm/applications/amazon.alexa.view/index.html",
            "usr/palm/applications/amazon.alexapr/index.html",
            "media/developer/apps/usr/palm/applications/amazon.alexa.view/index.html",
            "var/palm/jail/wap/usr/palm/applications/amazon.alexa.view/index.html",
            "usr/sbin/amazon-alexa-adapter",
            "usr/sbin/amazon-alexa-vsk",
            "var/palm/jail/wap/usr/sbin/amazon-alexa-adapter",
        ):
            path = self.root / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("payload")
        services = self.root / "usr/share/luna-service2/services.d"
        services.mkdir(parents=True, exist_ok=True)
        for kind, binary in (("plugin", "amazon-alexa-adapter"), ("vsk", "amazon-alexa-vsk")):
            (services / f"amazon.alexa.adapter.{kind}.service").write_text(
                f"[D-BUS Service]\nName=amazon.alexa.adapter.{kind}\nExec=/usr/sbin/{binary}\n"
            )
        if include_blocked_list:
            block_dir = self.root / "var/preferences/com.webos.applicationManager/blockedSystemAppList"
            block_dir.mkdir(parents=True, exist_ok=True)
            (block_dir / "EU.json").write_text('{"blocked_system_applist":["com.lg.stock.hidden"]}\n')

    def run_script(self, *args, extra_env=None):
        env = dict(self.env, **(extra_env or {}))
        return subprocess.run(["sh", str(SCRIPT), *args], capture_output=True, text=True, env=env, timeout=15)

    def read_binds(self):
        path = self.state / "binds.json"
        return json.loads(path.read_text()) if path.exists() else {}

    def read_calls(self):
        path = self.state / "calls.jsonl"
        return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []

    def test_apply_idempotent_and_restore_preserves_backups(self):
        self.populate_tv_files()
        first = self.run_script("apply")
        self.assertEqual(first.returncode, 0, first.stderr)
        binds = self.read_binds()
        self.assertEqual(len(binds), 9)
        self.assertIn(str(self.root / "usr/palm/applications/amazon.alexa.view"), binds)
        self.assertIn(str(self.root / "media/developer/apps/usr/palm/applications/amazon.alexa.view"), binds)
        self.assertIn(str(self.root / "usr/sbin/amazon-alexa-adapter"), binds)
        self.assertIn(str(self.root / "usr/share/luna-service2/services.d/amazon.alexa.adapter.plugin.service"), binds)
        replacement = (self.root / "var/lib/openhome-tv/alexa-plugin.service").read_text()
        self.assertIn("Exec=/bin/false", replacement)

        eu_json = self.root / "var/preferences/com.webos.applicationManager/blockedSystemAppList/EU.json"
        backup = self.root / "var/lib/openhome-tv/blocked-system-applist-EU.json.orig"
        self.assertEqual(
            json.loads(eu_json.read_text())["blocked_system_applist"],
            ["com.lg.stock.hidden", "amazon.alexa.view", "amazon.alexapr"],
        )
        self.assertEqual(
            json.loads(backup.read_text())["blocked_system_applist"],
            ["com.lg.stock.hidden"],
        )

        second = self.run_script("apply")
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(
            json.loads(backup.read_text())["blocked_system_applist"],
            ["com.lg.stock.hidden"],
        )

        restored = self.run_script("restore")
        self.assertEqual(restored.returncode, 0, restored.stderr)
        self.assertEqual(self.read_binds(), {})
        self.assertFalse((self.root / "tmp/openhome-alexa-mounts").exists())
        self.assertEqual(
            json.loads(eu_json.read_text())["blocked_system_applist"],
            ["com.lg.stock.hidden"],
        )

    def test_preserve_other_settings_and_unowned_blocks(self):
        self.populate_tv_files()
        path = self.root / "var/preferences/com.webos.applicationManager/blockedSystemAppList/EU.json"
        original = {"region": "EU", "blocked_system_applist": ["amazon.alexapr", "lg.hidden"]}
        path.write_text(json.dumps(original))
        self.assertEqual(self.run_script("restore").returncode, 0)
        self.assertEqual(json.loads(path.read_text()), original)
        self.assertEqual(self.run_script("apply").returncode, 0)
        self.assertEqual(json.loads(path.read_text())["region"], "EU")
        self.assertEqual(self.run_script("restore").returncode, 0)
        self.assertEqual(json.loads(path.read_text()), original)

    def test_luna_failures_do_not_skip_masks_or_second_app(self):
        self.populate_tv_files()
        result = self.run_script(
            "apply",
            extra_env={"ALEXA_TEST_FAIL_LOCK": "amazon.alexa.view", "ALEXA_TEST_FAIL_CLOSE": "1"},
        )
        self.assertNotEqual(result.returncode, 0)
        lock_targets = [
            json.loads(call["args"][-1])["id"]
            for call in self.read_calls()
            if call["cmd"] == "luna" and call["args"][-2].endswith("/lockApp")
        ]
        self.assertEqual(lock_targets, ["amazon.alexa.view", "amazon.alexapr"])
        self.assertEqual(len(self.read_binds()), 9)
        self.assertTrue(any(call["cmd"] == "ls-control" for call in self.read_calls()))

    def test_foreign_mount_is_refused_without_aborting_other_masks(self):
        self.populate_tv_files()
        foreign_target = str(self.root / "usr/palm/applications/amazon.alexa.view")
        (self.state / "foreign.mounts").write_text(f"other {foreign_target} overlay rw 0 0\n")
        self.mounts.write_text(f"other {foreign_target} overlay rw 0 0\n")
        result = self.run_script("apply")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Refusing foreign mount", result.stderr)
        binds = self.read_binds()
        self.assertNotIn(foreign_target, binds)
        self.assertIn(str(self.root / "usr/palm/applications/amazon.alexapr"), binds)
        self.assertIn(str(self.root / "usr/sbin/amazon-alexa-adapter"), binds)

    def test_missing_optional_paths_succeed_cleanly(self):
        result = self.run_script("apply")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse((self.root / "var/lib/openhome-tv/alexa-plugin.service").exists())


if __name__ == "__main__":
    unittest.main()
