import importlib.util
import io
import json
import subprocess
import tarfile
import tempfile
import unittest
from pathlib import Path

from tv_paths import TV_ROOT


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


build_ipk_mod = load_module("build_homechooser_ipk", TV_ROOT / "tools" / "build-homechooser-ipk.py")
install_mod = load_module("install_homechooser_launcher", TV_ROOT / "tools" / "install-homechooser-launcher.py")


class HomeChooserIpkTest(unittest.TestCase):
    def test_built_ipk_structure_and_homechooser_contract(self):
        ipk = TV_ROOT / "private" / build_ipk_mod.IPK_NAME
        self.assertTrue(ipk.is_file(), f"Expected built IPK at {ipk}")

        members = subprocess.check_output(["ar", "-t", str(ipk)]).decode("ascii").splitlines()
        self.assertEqual(members, ["debian-binary", "control.tar.gz", "data.tar.gz"])

        debian_binary = subprocess.check_output(["ar", "-p", str(ipk), "debian-binary"]).decode("ascii")
        self.assertEqual(debian_binary, "2.0\n")

        control_raw = subprocess.check_output(["ar", "-p", str(ipk), "control.tar.gz"])
        with tarfile.open(fileobj=io.BytesIO(control_raw), mode="r:gz") as tar:
            control = tar.extractfile("./control").read().decode("utf-8")
        self.assertIn(f"Package: {build_ipk_mod.APP_ID}\n", control)
        self.assertIn("webOS-Package-Format-Version: 2\n", control)

        data_raw = subprocess.check_output(["ar", "-p", str(ipk), "data.tar.gz"])
        prefix = f"./usr/palm/applications/{build_ipk_mod.APP_ID}/"
        with tarfile.open(fileobj=io.BytesIO(data_raw), mode="r:gz") as tar:
            names = set(tar.getnames())
            self.assertIn(prefix + "appinfo.json", names)
            self.assertIn(prefix + "main.qml", names)
            self.assertIn(prefix + "icon.png", names)
            self.assertIn(prefix + "largeIcon.png", names)
            self.assertIn(prefix + "ui/HomeDashboard.qml", names)
            self.assertIn(prefix + "ui/icons/agent-frame.png", names)
            self.assertIn(prefix + "fonts/FamiljenGrotesk-Regular.ttf", names)

            appinfo = json.loads(tar.extractfile(prefix + "appinfo.json").read().decode("utf-8"))
            self.assertEqual(appinfo["id"], build_ipk_mod.APP_ID)
            self.assertEqual(appinfo["type"], "qml")
            self.assertEqual(appinfo["main"], "main.qml")
            self.assertIn("home", appinfo["appCategory"])
            self.assertIn("org.webosbrew.homechooser.applications", appinfo["requiredPermissions"])
            self.assertNotIn("requiredACG", appinfo)
            self.assertNotEqual(appinfo.get("defaultWindowType"), "overlay")

            for member in tar.getmembers():
                if member.name.endswith((".qml", ".js")):
                    text = tar.extractfile(member).read().decode("utf-8")
                    self.assertNotIn("/var/lib/pearwebos", text, f"Jail-incompatible path in {member.name}")

    def test_install_and_select_offline_flow_preserves_defaults_and_backs_up_first(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            (root / "private").mkdir()
            (root / "private" / build_ipk_mod.IPK_NAME).write_bytes(b"fake-ipk-bytes")
            calls = []
            default_apps = {"kidsApp": "com.webos.app.kidshome", "home": "com.webos.app.home"}

            def fake_run(cmd, stdin_bytes=None):
                calls.append((cmd, stdin_bytes))
                if "homechooser.service/status" in cmd:
                    return json.dumps({"returnValue": True, "root": True}).encode()
                if "tar -C / -cf -" in cmd:
                    return b"backup-tar-bytes"
                if "getSystemSettings" in cmd:
                    return json.dumps({"returnValue": True, "settings": {"defaultApps": dict(default_apps)}}).encode()
                if "setSystemSettings" in cmd:
                    self.assertIn("kidsApp", cmd)
                    self.assertIn(build_ipk_mod.APP_ID, cmd)
                    default_apps["home"] = build_ipk_mod.APP_ID
                    return json.dumps({"returnValue": True}).encode()
                if "appInstallService/dev/install" in cmd:
                    return json.dumps({"statusValue": 30, "details": {"packageId": build_ipk_mod.APP_ID}}).encode()
                if "applicationManager/getAppInfo" in cmd:
                    return json.dumps({"returnValue": True, "appInfo": {"id": build_ipk_mod.APP_ID, "appCategory": ["home"]}}).encode()
                if "homechooser.service/getInfo" in cmd:
                    return json.dumps({
                        "returnValue": True, "apiVersion": 3, "root": True, "permitted": True, "isSelectedHome": True,
                    }).encode()
                if "cat /var/lib/webosbrew/homechooser/home" in cmd:
                    return (build_ipk_mod.APP_ID + "\n").encode()
                if "homechooser-homekey status" in cmd:
                    return b"active=yes target=me.haahr.openhome.launcher\n"
                return b""

            def failed_install(cmd, stdin_bytes=None):
                if "appInstallService/dev/install" in cmd:
                    return b'{"returnValue":false,"statusValue":300}'
                return fake_run(cmd, stdin_bytes)

            with self.assertRaises(SystemExit):
                install_mod.install_and_select(run=failed_install, root=root)
            self.assertFalse(any("touch /var/lib/pearwebos/disabled" in c or "setSystemSettings" in c for c, _ in calls))

            def failed_selection(cmd, stdin_bytes=None):
                if "homechooser-homekey status" in cmd:
                    return b"active=no"
                if "setSystemSettings" in cmd and build_ipk_mod.APP_ID not in cmd:
                    self.assertIn("kidsApp", cmd)
                    self.assertIn("com.webos.app.home", cmd)
                    default_apps["home"] = "com.webos.app.home"
                    return b'{"returnValue":true}'
                return fake_run(cmd, stdin_bytes)

            with self.assertRaises(SystemExit):
                install_mod.install_and_select(run=failed_selection, root=root)
            self.assertEqual(default_apps["home"], "com.webos.app.home")
            self.assertFalse(any("touch /var/lib/pearwebos/disabled" in c for c, _ in calls))
            result = install_mod.install_and_select(run=fake_run, root=root)
            self.assertEqual(result["app_id"], build_ipk_mod.APP_ID)
            self.assertEqual(next((root / "private").glob("homechooser-*/homechooser-before-install.tar")).read_bytes(), b"backup-tar-bytes")
            backup_index = next(i for i, (c, _) in enumerate(calls) if "tar -C / -cf -" in c)
            pear_disable_index = next(i for i, (c, _) in enumerate(calls) if "pearwebos/disabled" in c and "touch" in c)
            self.assertLess(backup_index, pear_disable_index)
            self.assertTrue(any("touch /var/lib/webosbrew/homechooser/homekey" in c for c, _ in calls))
            self.assertTrue(any("homechooser-homekey apply" in c for c, _ in calls))
            self.assertTrue(any(b == b"fake-ipk-bytes" for _, b in calls))
            self.assertFalse(any("reboot" in c.lower() for c, _ in calls))


if __name__ == "__main__":
    unittest.main()
