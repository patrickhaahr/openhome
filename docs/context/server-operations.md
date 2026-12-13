# Server Operations

Part of the OpenHome domain language; see [CONTEXT.md](../../CONTEXT.md).

**AdGuard Protection**:
The network-level ad blocking managed through the Axum API.
_Avoid_: DNS filter, firewall setting

**Protection Pause**:
A time-boxed suspension of AdGuard Protection that resumes automatically when it ends.
_Avoid_: Disable, timeout

### Host power

Lili can wake, shut down or reboot Nika and Zaza. The Server page and
`openhome hosts` read the same operation. Online means a pinned SSH connection
returned a boot ID. Offline means SSH could not reach the host on the LAN.
A network interruption can look like power loss. A refused connection,
unrecognized key or invalid reply leaves the state unknown.

```sh
openhome hosts nika status
openhome hosts nika wake --wait
openhome hosts zaza reboot --confirm --wait
openhome hosts zaza shutdown --confirm --wait
```

With `--wait`, the CLI exits successfully only after the API observes completion
for the same operation ID. The API checks for a new boot ID on reboot, an
online response on wake and two consecutive offline probes on shutdown.
Observation ends after two minutes. The API retains operation state in memory.
After a restart, check status before deciding whether to retry a lost response.

Each host uses the environment prefix `OPENHOME_NIKA_` or `OPENHOME_ZAZA_`
with `MAC`, `BROADCAST`, `SSH` (user@IPv4), `IDENTITY` and `KNOWN_HOSTS`.
The last two are file paths. Pin each host key and restrict each identity on
the target to `status`, `shutdown` and `reboot`. A status response is the
contents of `/proc/sys/kernel/random/boot_id`. Power commands must acknowledge
scheduling before the machine disconnects.

### Optional timers

Use an always-on machine for scheduled wake. Give a systemd oneshot service
the CLI, `OPENHOME_API_URL` and `OPENHOME_API_KEY_FILE` pointing to a private
key file. For example, a weekday wake service can run
`openhome hosts nika wake --wait` with a timer using
`OnCalendar=Mon..Fri *-*-* 07:30:00 Europe/Copenhagen`. Set `TimeoutStartSec=4min`
on the service and `Persistent=false` on the timer so missed actions are skipped.
Leave retries disabled and verify unattended boot before scheduling power loss.
