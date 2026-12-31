---
name: verify-hjem
description: Run Hjem's API, Dashboard and MCP adapter on synthetic data and drive them as the household does. Use to prove a change to a server, the house, the phone app or the Blood version beyond `just check`.
---

# Verify Hjem

Everything runs on loopback with invented data in a temporary folder that goes away at the end. The API does call public services: the weather, the ECB rates, Lichess and the Danish food database.

1. Build with `just blood-api`, `just blood-dashboard` and `blood build mcp -o build/hjem-mcp`, each under `devenv shell --`.
2. Run `python3 .agents/skills/verify-hjem/stack.py` in the background. It prints `ready:` with the addresses and the key. A traceback or `the API did not start` is a failure.
3. Drive the flow that changed, then read the result back over the API:
   - **API**: `curl -H "Authorization: Bearer $KEY" http://127.0.0.1:4810/api/body_weight`. `/api/weather` proves outbound TLS.
   - **House**: open a place such as `/lists` in a browser. Add a wish, scroll with the wheel, save, and see it in the list. Look at the letters and the fields too: the renderer in `dashboard/web` reads Blood's draw lists itself, and no test sees what it draws.
   - **MCP**: `initialize`, then `tools/list` at `http://127.0.0.1:4812/mcp` with the bearer key.
   - **Phone**: build and install as [its guide](../../../mobile/AGENTS.md) says, connect to `http://10.0.2.2:4810`, and record a Body Weight with Wi-Fi off. Leave the app and turn Wi-Fi on: the weight reaches the API within a minute.
4. Stop the stack with Ctrl-C or SIGTERM. Every server must exit by itself.

For a new Blood version, keep the old binaries and compare: the same requests to both APIs, the old database opened by the new API, and every place of the house side by side, each version in its own browser because a hidden tab stands still.
