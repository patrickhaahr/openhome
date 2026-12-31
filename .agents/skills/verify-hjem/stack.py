import datetime
import json
import os
import signal
import socket
import subprocess
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

BUILD = Path(__file__).resolve().parents[3] / "build"
KEY = "synthetic-key-0123456789abcdef"
API, DASHBOARD, MCP = "127.0.0.1:4810", "127.0.0.1:4811", "127.0.0.1:4812"
START_SECONDS = 30
COPENHAGEN = {"WEATHER_LATITUDE": "55.6761", "WEATHER_LONGITUDE": "12.5683"}


def ask(method: str, path: str, body: dict | None = None) -> dict | list:
    request = urllib.request.Request(
        f"http://{API}{path}",
        method=method,
        data=None if body is None else json.dumps(body).encode(),
        headers={"Authorization": f"Bearer {KEY}", "Content-Type": "application/json"},
    )
    with urllib.request.urlopen(request, timeout=START_SECONDS) as reply:
        return json.load(reply)


def refuse_taken_ports() -> None:
    for address in (API, DASHBOARD, MCP):
        host, port = address.split(":")
        with socket.socket() as probe:
            if probe.connect_ex((host, int(port))) == 0:
                raise SystemExit(f"another program listens on {address}")


def wait_for_api(server: subprocess.Popen) -> None:
    deadline = time.monotonic() + START_SECONDS
    while server.poll() is None and time.monotonic() < deadline:
        try:
            ask("GET", "/api/household-users")
            return
        except urllib.error.HTTPError:
            raise
        except OSError:
            time.sleep(0.1)
    raise SystemExit("the API did not start")


def seed() -> None:
    today = datetime.date.today()
    day = lambda ago: (today - datetime.timedelta(days=ago)).isoformat()
    alex = ask("POST", "/api/household-users", {"name": "Alex"})["id"]
    ask("POST", "/api/household-users", {"name": "Robin"})
    bench = ask("POST", "/api/exercises", {"name": "Synthetic Press", "category": "gym"})["id"]
    for ago in range(0, 30, 3):
        ask("POST", "/api/body_weight", {"date": day(ago), "weight_kg": 80 + ago / 10})
        sets = [{"set_number": 1, "reps": 8, "weight_kg": 60 + ago}]
        ask("POST", "/api/workouts", {"date": day(ago), "name": "Push", "exercises": [{"exercise_id": bench, "order_index": 0, "sets": sets}]})
    ask("POST", "/api/important-dates", {"title": "Trip æøå", "date": day(-20), "kind": "yearly", "person_ids": [alex], "show_when_idle": True, "request_id": "date"})
    wishes = ask("POST", "/api/wishlists", {"owner_id": alex, "name": "Ideas"})["id"]
    ask("POST", "/api/wishlist/items", {"owner_id": alex, "list_id": wishes, "title": "Lamp", "request_id": "wish", "price": "199 kr"})
    ask("POST", "/api/watchlist/entries", {"owner_id": alex, "kind": "movie", "title": "Harbour Lights", "request_id": "watch"})


def main() -> None:
    refuse_taken_ports()
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    shared = {"PATH": os.environ["PATH"], "API_KEY": KEY, "HJEM_API_URL": f"http://{API}"}
    with tempfile.TemporaryDirectory(prefix="hjem-") as folder:
        settings = {"API_BIND_ADDR": API, "DATABASE_URL": f"sqlite:{folder}/app.db", "NOOP_PUSH_TOKEN": "synthetic-push-token-0123456789"}
        servers = [subprocess.Popen([BUILD / "hjem-api"], cwd=folder, env=shared | settings | COPENHAGEN)]
        try:
            wait_for_api(servers[0])
            seed()
            site = {"DASHBOARD_BIND_ADDR": DASHBOARD, "IDLE_TIMEOUT_SECONDS": "0"}
            servers.append(subprocess.Popen([BUILD / "dashboard/hjem-dashboard"], cwd=BUILD / "dashboard", env=shared | site))
            servers.append(subprocess.Popen([BUILD / "hjem-mcp"], cwd=folder, env=shared | {"MCP_BIND_ADDR": MCP}))
            print(f"ready: API http://{API}, Dashboard http://{DASHBOARD}, MCP http://{MCP}/mcp, key {KEY}", flush=True)
            signal.pause()
        except KeyboardInterrupt:
            print("stopping", flush=True)
        finally:
            for server in reversed(servers):
                server.terminate()
            for server in servers:
                server.wait(START_SECONDS)


main()
