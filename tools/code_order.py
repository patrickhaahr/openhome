import fcntl
import os
import re
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

SOURCES = Path(__file__).resolve().parents[1] / "api"
READ_ROUTE = re.compile(r'\(\.Get, "([^"]+)"\)')
PATH_PARAMETER = re.compile(r"\{[^}]*\}")
FIRST_USE = re.compile(r"^c?fn=\(\d+\) (.+)$", re.MULTILINE)
ADDRESS = "127.0.0.1:3000"
KEY = "code-order"
START_SECONDS = 120
SIOCSIFFLAGS = 0x8914
IFF_UP = 1


def leave_the_network() -> None:
    os.unshare(os.CLONE_NEWUSER | os.CLONE_NEWNET)
    with socket.socket() as control:
        fcntl.ioctl(control, SIOCSIFFLAGS, struct.pack("16sH", b"lo", IFF_UP))


def read_routes() -> list[str]:
    sources = (path.read_text() for path in SOURCES.rglob("*.blood") if path.is_file())
    declared = {route for source in sources for route in READ_ROUTE.findall(source)}
    return sorted(PATH_PARAMETER.sub("1", route) for route in declared)


def answered(path: str) -> bool:
    request = urllib.request.Request(f"http://{ADDRESS}{path}", headers={"Authorization": f"Bearer {KEY}"})
    try:
        with urllib.request.urlopen(request, timeout=START_SECONDS) as reply:
            reply.read()
    except urllib.error.HTTPError:
        return True
    except OSError:
        return False
    return True


def used_functions(server: Path) -> list[str]:
    with tempfile.TemporaryDirectory() as folder:
        profile = Path(folder) / "profile"
        environment = {
            "PATH": os.environ["PATH"],
            "HOME": folder,
            "API_KEY": KEY,
            "API_BIND_ADDR": ADDRESS,
            "NOOP_PUSH_TOKEN": "code-order-push-token",
            "DATABASE_URL": f"sqlite:{folder}/app.db",
        }
        command = ["valgrind", "--quiet", "--tool=callgrind", f"--callgrind-out-file={profile}", server]
        process = subprocess.Popen(command, cwd=folder, env=environment)
        deadline = time.monotonic() + START_SECONDS
        while not answered("/api/health"):
            if process.poll() is not None or time.monotonic() > deadline:
                process.kill()
                raise SystemExit("the server did not start")
            time.sleep(0.1)
        for path in read_routes():
            answered(path)
        process.send_signal(signal.SIGTERM)
        process.wait(START_SECONDS)
        return list(dict.fromkeys(FIRST_USE.findall(profile.read_text())))


def main() -> None:
    server, order = (Path(argument).resolve() for argument in sys.argv[1:])
    leave_the_network()
    order.write_text("".join(f"{name}\n" for name in used_functions(server)))


main()
