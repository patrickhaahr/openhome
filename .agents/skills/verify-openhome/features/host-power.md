# Host power

The preview API uses simulated Nika, Zaza, Vivi and Lili hosts with independent boot IDs.

## Sub-features

Status, Wake, Reboot, Shut down and confirmation by operation ID.

## How to get to it (user POV)

Open Server. Nika, Vivi and Lili start online. Zaza starts offline. Neither Pi offers Wake.

## Driving it with verify-openhome

Use the preview run's API URL and synthetic key. Check that the URL is loopback
before sending any action. Run `OPENHOME_API_KEY="$API_KEY" cli/target/debug/openhome --url "$API_URL" hosts zaza wake --wait`.
Verify Zaza is online on Server. Cancel a shutdown on Nika and check that
it stays online, then confirm a reboot and wait for completion.

## Gotchas

Wait 30 seconds between actions on the same host. Start a fresh preview to
reset both machines. Never run these checks against the household endpoint.
