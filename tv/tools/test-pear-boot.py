import subprocess
import tempfile
import unittest
from pathlib import Path

from tv_paths import TV_ROOT


class LauncherBoot(unittest.TestCase):
    def run_boot(self, delay, disabled=False):
        script = (TV_ROOT / "private/pear-build/pearwebos").read_text().split('case "${1:-status}"')[0]
        self.assertIn("DIR=/var/lib/pearwebos\n", script)
        self.assertIn("CKPT=/mnt/lg/cmn_data/checkpoint/com.webos.app.home\n", script)
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            (root / "checkpoint").mkdir()
            (root / "pid").write_text("1855")
            if disabled:
                (root / "disabled").touch()
            script = script.replace("DIR=/var/lib/pearwebos", "DIR=$PWD").replace("CKPT=/mnt/lg/cmn_data/checkpoint/com.webos.app.home", "CKPT=$PWD/checkpoint")
            result = subprocess.run(["sh", "-c", script + """
[ "$DIR" = "$PWD" ] && [ "$CKPT" = "$PWD/checkpoint" ] || exit 99
ticks=0
GUARD=0 BOOT_TO_HOME=0 QUICK_START=0 NO_UPDATE_PROMPT=0
mount_all() { :; }
umount_all() { :; }
pear_files() { :; }
home_pid() { cat pid; }
kill() { echo 1 > stopping; }
sleep() {
    if [ -f stopping ]; then
        ticks=$((ticks+1))
        if [ "$ticks" -ge "DELAY" ]; then : > pid; rm stopping; fi
    fi
}
open_home() {
    if [ ! -s pid ]; then echo 2000 > pid; mkdir -p "$CKPT"; fi
}
pear_id > "$STAMP"
cmd_boot
""".replace("DELAY", str(delay))], cwd=work, capture_output=True, timeout=15)
            self.assertEqual((root / "disabled").exists(), disabled)
            return result.returncode, (root / "pid").read_text().strip(), (root / "checkpoint.stamp").exists()

    def test_quick_start_reuses_stamp_but_old_home_takes_six_ticks_to_exit(self):
        self.assertEqual(self.run_boot(6), (0, "2000", True))

    def test_timeout_does_not_stamp_stock_or_disable_next_boot(self):
        code, _, stamped = self.run_boot(999)
        self.assertNotEqual(code, 0)
        self.assertFalse(stamped)

    def test_explicit_off_survives_boot(self):
        self.assertEqual(self.run_boot(1, True), (0, "1855", True))

    def test_pear_init_hook_detaches_to_preserve_homebrew_failsafe(self):
        source = (TV_ROOT / "tools" / "install-hooks.py").read_text()
        self.assertIn("setsid /var/lib/pearwebos/pearwebos boot", source)
        self.assertIn("[ ! -f /var/lib/pearwebos/disabled ] || exit 0", source)


if __name__ == "__main__":
    unittest.main()
