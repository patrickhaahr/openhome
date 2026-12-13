"""Install only reviewed task scripts, preserving the original telemetry hook."""
import io
import subprocess
import tarfile

from tv_paths import SSH, TV_ROOT as root

files = {
    "var/lib/openhome-tv/alexa-block.sh": (root / "runtime" / "alexa-block.sh").read_bytes(),
    "var/lib/openhome-tv/privacy-settings.sh": (root / "runtime" / "privacy-settings.sh").read_bytes(),
    "var/lib/openhome-tv/boot.sh": (root / "runtime" / "boot.sh").read_bytes(),
    "var/lib/webosbrew/init.d/10-block-lg-telemetry": (root / "runtime" / "privacy-hosts.sh").read_bytes(),
    "var/lib/webosbrew/init.d/40-openhome-tv": b'#!/bin/sh\ntimeout -t 90 /var/lib/openhome-tv/boot.sh >> /var/lib/openhome-tv/boot.log 2>&1\n',
    "var/lib/webosbrew/init.d/60-pearwebos": b'#!/bin/sh\n[ ! -f /var/lib/pearwebos/disabled ] || exit 0\nsetsid /var/lib/pearwebos/pearwebos boot </dev/null >> /var/lib/pearwebos/boot.log 2>&1 &\n',
}
buffer = io.BytesIO()
with tarfile.open(fileobj=buffer, mode="w") as archive:
    for name, content in files.items():
        info = tarfile.TarInfo(name)
        info.mode, info.size = 0o755, len(content)
        info.mtime = 1700000000
        archive.addfile(info, io.BytesIO(content))
command = "test ! -e /var/lib/webosbrew/init.d/40-openhome-tv && test ! -e /var/lib/webosbrew/init.d/60-pearwebos && cp -p /var/lib/webosbrew/init.d/10-block-lg-telemetry /var/lib/openhome-tv/original-10-block-lg-telemetry && tar -C / -xf -"
subprocess.run(SSH + [command], input=buffer.getvalue(), check=True)
print("Installed three task hooks; original telemetry hook backed up on TV and locally.")
