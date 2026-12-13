"""Install OpenHome as a Home Chooser launcher and select it, preserving stock rollback."""
import json
import shlex
import subprocess
import tempfile
from pathlib import Path

from tv_paths import SSH, TV_ROOT as ROOT

APP_ID = "me.haahr.openhome.launcher"
STOCK = "com.webos.app.home"
HC_SCRIPTS = "/media/developer/apps/usr/palm/services/org.webosbrew.homechooser.service/scripts"
HC_STATE = "/var/lib/webosbrew/homechooser"
HC_INIT = "/var/lib/webosbrew/init.d/homechooser"


def default_runner(command, stdin_bytes=None):
    result = subprocess.run(SSH + [command], input=stdin_bytes, capture_output=True, check=True)
    return result.stdout


def luna(run, uri, payload, app_id="com.webos.applicationManager"):
    cmd = (
        "LS=/var/lib/pearwebos/luna-send-n; "
        '[ -x "$LS" ] || LS=/usr/bin/luna-send; '
        f'"$LS" -n 1 -a {shlex.quote(app_id)} {shlex.quote(uri)} {shlex.quote(json.dumps(payload))}'
    )
    return json.loads(run(cmd).decode("utf-8"))


def defaults(reply):
    if not reply.get("returnValue"):
        if "no matched result" in str(reply.get("errorText", "")).lower():
            return {}
        raise SystemExit(f"Cannot read existing default apps: {reply}")
    value = (reply.get("settings") or {}).get("defaultApps")
    if isinstance(value, str):
        value = json.loads(value)
    if not isinstance(value, dict):
        raise SystemExit("Missing or invalid defaultApps record")
    return value


def install_and_select(run=default_runner, root=ROOT):
    ipk = root / "private" / f"{APP_ID}_1.0.0_all.ipk"
    if not ipk.is_file():
        raise SystemExit(f"Missing built IPK: {ipk}")

    run(f"test -x {HC_SCRIPTS}/homechooser && test -x {HC_SCRIPTS}/homechooser-homekey")
    hc_status = luna(run, "luna://org.webosbrew.homechooser.service/status", {}, app_id="org.webosbrew.homechooser")
    if not hc_status.get("returnValue") or not hc_status.get("root"):
        raise SystemExit("Home Chooser service is not running as root; open Home Chooser once on the TV first")
    backup = tempfile.mkdtemp(prefix="homechooser-", dir=root / "private")
    backup = Path(backup)

    backup_tar = run(
        "tar -C / -cf - var/lib/webosbrew/init.d/60-pearwebos "
        "var/lib/openhome-tv/client.js var/lib/openhome-tv/lifecycles.js "
        "$(for p in var/lib/openhome-tv/apps.js var/lib/webosbrew/homechooser var/lib/webosbrew/init.d/homechooser var/lib/pearwebos/disabled; "
        'do [ -e "/$p" ] && printf "%s " "$p"; done) 2>/dev/null'
    )
    (backup / "homechooser-before-install.tar").write_bytes(backup_tar)

    default_apps_reply = luna(
        run,
        "luna://com.webos.settingsservice/getSystemSettings",
        {"category": "general", "keys": ["defaultApps"]},
    )
    (backup / "homechooser-before-defaultApps.json").write_text(json.dumps(default_apps_reply, indent=2) + "\n")

    previous = defaults(default_apps_reply)
    run(f"[ ! -x {HC_SCRIPTS}/homechooser-access ] || /bin/sh {HC_SCRIPTS}/homechooser-access apply")

    for name in ("apps.js", "client.js", "lifecycles.js"):
        run(f"cd /var/lib/openhome-tv && cat > {name}.new && mv {name}.new {name}",
            stdin_bytes=(ROOT / "bridge" / name).read_bytes())
    run("cd /var/lib/openhome-tv && ./client-service.sh stop && ./client-service.sh start")

    run("cat > /tmp/openhome-launcher.ipk", stdin_bytes=ipk.read_bytes())
    install_cmd = (
        "trap 'rm -f /tmp/openhome-launcher.ipk' EXIT; "
        "timeout -t 30 /var/lib/pearwebos/luna-send-n -a com.webos.applicationManager -n 100 "
        "luna://com.webos.appInstallService/dev/install "
        + shlex.quote(json.dumps({"id": APP_ID, "ipkUrl": "/tmp/openhome-launcher.ipk", "subscribe": True}))
        + " | while IFS= read -r line; do "
        'printf "%s\\n" "$line"; '
        'case "$line" in *"\\"statusValue\\":30"*|*"\\"statusValue\\": 30"*|*"\\"returnValue\\":false"*|*"\\"returnValue\\": false"*|*"\\"errorCode\\""*) break;; esac; '
        "done"
    )
    install_out = run(install_cmd).decode("utf-8")
    events = [json.loads(line) for line in install_out.splitlines() if line.strip()]
    if not events or events[-1].get("statusValue") != 30 or not events[-1].get("returnValue", True):
        raise SystemExit(f"IPK installation failed: {install_out.strip()}")

    app_info = luna(run, "luna://com.webos.applicationManager/getAppInfo", {"id": APP_ID})
    categories = (app_info.get("appInfo") or {}).get("appCategory") or []
    if "home" not in categories:
        raise SystemExit(f"Installed appInfo missing home category: {app_info}")

    try:
        result = select_and_verify(run, previous)
    except (Exception, SystemExit, KeyboardInterrupt):
        target = previous.get("home") or STOCK
        restored = luna(run, "luna://com.webos.settingsservice/setSystemSettings",
                        {"category": "general", "settings": {"defaultApps": {**previous, "home": target}}})
        if not restored.get("returnValue"):
            raise SystemExit(f"Could not restore previous Home. Backup at {backup}")
        run(f"mkdir -p {HC_STATE} && printf '%s\\n' {shlex.quote(target)} > {HC_STATE}/home && "
            f"/bin/sh {HC_SCRIPTS}/homechooser-homekey refresh")
        raise
    run("if [ -x /var/lib/pearwebos/pearwebos ]; then touch /var/lib/pearwebos/disabled && /var/lib/pearwebos/pearwebos unmount; fi")
    return result


def select_and_verify(run, previous):
    existing_defaults = {**previous, "home": APP_ID}
    run(
        f"mkdir -p {HC_STATE} && printf '%s\\n' {shlex.quote(APP_ID)} > {HC_STATE}/home && "
        f"touch {HC_STATE}/homekey && ln -sfn {HC_SCRIPTS}/homechooser {HC_INIT} && "
        f"/bin/sh {HC_SCRIPTS}/homechooser watch && "
        f"/bin/sh {HC_SCRIPTS}/homechooser-homekey apply"
    )

    set_reply = luna(
        run,
        "luna://com.webos.settingsservice/setSystemSettings",
        {"category": "general", "settings": {"defaultApps": existing_defaults}},
    )
    if not set_reply.get("returnValue"):
        raise SystemExit(f"Failed to update general/defaultApps: {set_reply}")

    hc_info = luna(run, "luna://org.webosbrew.homechooser.service/getInfo", {}, app_id=APP_ID)
    if not (hc_info.get("returnValue") and hc_info.get("root") and hc_info.get("permitted") and hc_info.get("isSelectedHome")):
        raise SystemExit(f"Home Chooser getInfo readback failed: {hc_info}")

    readback_defaults = luna(
        run,
        "luna://com.webos.settingsservice/getSystemSettings",
        {"category": "general", "keys": ["defaultApps"]},
    )
    if defaults(readback_defaults) != existing_defaults:
        raise SystemExit(f"defaultApps readback mismatch: {readback_defaults}")

    stored = run(f"cat {HC_STATE}/home").decode("utf-8").strip()
    if stored != APP_ID:
        raise SystemExit(f"Stored Home Chooser choice mismatch: {stored!r}")

    hook_status = run(f"/bin/sh {HC_SCRIPTS}/homechooser-homekey status").decode("utf-8").strip()
    if "active=yes" not in hook_status:
        raise SystemExit(f"Home Chooser key filter not active: {hook_status}")

    return {
        "app_id": APP_ID,
        "hc_info": hc_info,
        "hook_status": hook_status,
    }


if __name__ == "__main__":
    result = install_and_select()
    print(f"PASS: {result['app_id']} installed, registered, and selected in Home Chooser ({result['hook_status']}).")
