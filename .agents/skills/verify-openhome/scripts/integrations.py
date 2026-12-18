import base64
import hashlib
import json
import secrets
import sys
import urllib.request
from pathlib import Path

directory = Path(sys.argv[1]) / "fixtures"
directory.mkdir(mode=0o700, exist_ok=True)


def save(name, value):
    (directory / name).write_text(json.dumps(value))


if sys.argv[2] == "setup":
    client = {"client_id": "fixture-client", "client_secret": "fixture-secret"}
    save("oauth", {"origin": sys.argv[3], "anilist": client, "trakt": client})
    save("keys", [base64.b64encode(secrets.token_bytes(32)).decode()])
    save("members", {})
else:
    request = urllib.request.Request(
        sys.argv[3] + "/api/household-users",
        headers={"Authorization": "Bearer synthetic-dashboard-api-key"},
    )
    with urllib.request.urlopen(request, timeout=5) as response:
        members = json.load(response)
    codes = {member["id"]: secrets.token_urlsafe(32) for member in members}
    save("codes", codes)
    save("members", {owner: hashlib.sha256(code.encode()).hexdigest() for owner, code in codes.items()})
