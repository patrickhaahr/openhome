"""Build the standalone OpenHome Home Chooser launcher IPK locally."""
import gzip
import io
import json
import shutil
import tarfile
from pathlib import Path

from tv_paths import TV_ROOT as ROOT

APP_ID = "me.haahr.openhome.launcher"
VERSION = "1.0.0"
IPK_NAME = f"{APP_ID}_{VERSION}_all.ipk"
MTIME = 1700000000


def tar_gz_bytes(entries):
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w") as archive:
        for arcname, data, mode in entries:
            info = tarfile.TarInfo(arcname)
            info.size = len(data)
            info.mode = mode
            info.mtime = MTIME
            info.uid = 0
            info.gid = 0
            info.uname = "root"
            info.gname = "root"
            archive.addfile(info, io.BytesIO(data))
    out = io.BytesIO()
    with gzip.GzipFile(filename="", mode="wb", fileobj=out, mtime=MTIME) as gz:
        gz.write(raw.getvalue())
    return out.getvalue()


def ar_bytes(members):
    chunks = [b"!<arch>\n"]
    for name, data in members:
        header = (
            f"{name:<16}"
            f"{MTIME:<12}"
            f"{0:<6}"
            f"{0:<6}"
            f"{100644:<8}"
            f"{len(data):<10}"
            "`\n"
        ).encode("ascii")
        chunks.append(header)
        chunks.append(data)
        if len(data) % 2:
            chunks.append(b"\n")
    return b"".join(chunks)


def build_ipk(root=ROOT):
    stage = root / "private" / "homechooser-build"
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)

    appinfo = {
        "id": APP_ID,
        "version": VERSION,
        "vendor": "OpenHome",
        "type": "qml",
        "main": "main.qml",
        "title": "OpenHome",
        "icon": "icon.png",
        "largeIcon": "largeIcon.png",
        "bgColor": "#000000",
        "appCategory": ["home"],
        "requiredPermissions": ["org.webosbrew.homechooser.applications"],
        "noSplashOnLaunch": True,
        "visible": True,
    }
    (stage / "appinfo.json").write_text(json.dumps(appinfo, indent=2) + "\n")
    shutil.copy(root / "launcher" / "HomeChooserApp.qml", stage / "main.qml")
    shutil.copy(root / "private" / "icons" / "app-icon-80.png", stage / "icon.png")
    shutil.copy(root / "private" / "icons" / "app-icon-130.png", stage / "largeIcon.png")
    for directory in ("ui", "fonts"):
        shutil.copytree(root / "launcher" / directory, stage / directory)
    shutil.copytree(root / "private" / "icons", stage / "ui" / "icons")
    for license_name in ("LICENSE-PearWebOS", "LICENSE-Phosphor"):
        shutil.copy(root / "launcher" / license_name, stage / license_name)

    data_entries = []
    installed_bytes = 0
    prefix = f"./usr/palm/applications/{APP_ID}/"
    for path in sorted(stage.rglob("*")):
        if not path.is_file():
            continue
        rel = path.relative_to(stage).as_posix()
        payload = path.read_bytes()
        installed_bytes += len(payload)
        data_entries.append((prefix + rel, payload, 0o644))

    control_text = (
        f"Package: {APP_ID}\n"
        f"Version: {VERSION}\n"
        "Section: misc\n"
        "Priority: optional\n"
        "Architecture: all\n"
        f"Installed-Size: {installed_bytes}\n"
        "Maintainer: OpenHome\n"
        "Description: OpenHome native TV launcher\n"
        "webOS-Package-Format-Version: 2\n"
        "webOS-Packager-Version: 1.0.0\n"
    ).encode("utf-8")

    debian_binary = b"2.0\n"
    control_tar_gz = tar_gz_bytes([("./control", control_text, 0o644)])
    data_tar_gz = tar_gz_bytes(data_entries)
    ipk_path = root / "private" / IPK_NAME
    ipk_path.write_bytes(ar_bytes([
        ("debian-binary", debian_binary),
        ("control.tar.gz", control_tar_gz),
        ("data.tar.gz", data_tar_gz),
    ]))
    return ipk_path


if __name__ == "__main__":
    out = build_ipk()
    print(f"PASS: standalone Home Chooser launcher IPK built locally: {out.relative_to(ROOT.parent)}")
