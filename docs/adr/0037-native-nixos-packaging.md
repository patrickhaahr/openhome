# Native NixOS packages and module

OpenHome runs on NixOS from this flake. It exports the `openhome-api`,
`openhome-mcp` and `openhome-dashboard` packages and a `services.openhome`
module that runs them as systemd units (#362). The Compose stack stays
supported until the Raspberry Pi has moved to NixOS. The Nix files cannot
explain the choices below.

- **Dashboard dependencies come from a fixed-output `bun install`, with one
  hash per system.** nixpkgs has no fetcher for `bun.lock`. bun downloads only
  the host's native packages (rolldown, Tailwind oxide, lightningcss), so
  x86_64-linux and aarch64-linux produce different `node_modules` and each has
  its own hash in `nix/packages/dashboard-deps.json`.
  `just nix-dashboard-hashes` rewrites that file. We rejected bun2nix because
  it adds a flake input and a generated lock translation for the same result.
- **The dependency derivation's name carries the bun version and a digest of
  `bun.lock` and `package.json`.** Nix reuses a fixed-output path whose name
  and hash it already has, without running the build. With a constant name, a
  machine that had the old modules kept building the Dashboard from them after
  `bun.lock` changed, and the stale hash went unnoticed. A new name forces a
  new download, so a stale hash fails the build, and a manifest that no longer
  matches the lock fails `bun install --frozen-lockfile`. The digest leaves
  out the manifest's `version`, which every Dashboard release bumps and which
  does not change what bun installs. Changing `dashboard/bun.lock` or the
  flake's bun therefore requires `just nix-dashboard-hashes`.
- **The flake's nixpkgs is pinned to the revision the homelab configuration
  uses.** The homelab makes this flake's nixpkgs follow its own, so its bun
  decides what `bun install` produces there. Keeping the two pins on the same
  revision means the committed hashes are the ones the host will check.
- **The Rust packages link nixpkgs' aws-lc and SQLite.** nixpkgs' cargo hook
  sets `AWS_LC_SYS_USE_SYSTEM` and `LIBSQLITE3_SYS_USE_PKG_CONFIG`, so the
  crates link the nixpkgs libraries where the Docker images compile their own
  copies. libaom, libavif and libdbus still build from the crates' vendored C.
  The api builds libaom with yasm because nasm 3 fails libaom 3.11's assembler
  probe.
- **The Docker integration is opt-in through `DOCKER_ENABLED=true`.** The API
  used to turn it on whenever `/var/run/docker.sock` existed. A host with a
  podman-compatible socket passed that probe and then failed every request on
  permissions, and no setting turned the integration off. `compose.yml` sets
  the variable beside its socket mount.
- **One environment file feeds all three services.** `API_KEY` has to reach
  the API, the MCP adapter and the Dashboard, and a single sops-nix secret is
  the least to manage. The cost is that the MCP adapter and the Dashboard also
  receive `NOOP_PUSH_TOKEN` and the upstream credentials that only the API
  uses.
- **What the configuration sets wins over the environment file.** systemd
  lets an `EnvironmentFile` override `Environment=`, so the `.env` of a
  Compose deployment, with its `DATABASE_URL=sqlite:./data/app.db`, would
  break the native API. Each unit therefore loads a second, generated file
  after the host's, holding the unit's `environment`, and systemd lets the
  later file win. The variables stay in `environment` as well, where NixOS
  rejects two conflicting definitions and other modules can read them.
- **The state directory is fixed at `/var/lib/openhome`, where #362 lists
  `stateDir` as an option with that default.** It is the API unit's
  `StateDirectory`, so systemd creates it and makes it the only writable path
  under `ProtectSystem=strict`. A settable path would need tmpfiles rules and
  `ReadWritePaths`, a second code path with no present use.
  `services.openhome.stateDir` stays as a read-only option so backups can
  refer to it.
- **The module ships no reverse proxy and applies no overlay.** All three
  services listen on loopback by default (ADR 0003 keeps the API key on the
  servers). The host owns TLS, names and routing, as
  `dashboard/Caddyfile.example` shows for Compose. Package defaults come from
  this flake's own outputs, so importing the module never changes the host's
  `pkgs`.
- **The module ships no D-Bus policy for BlueZ.** BlueZ's own policy lets any
  user call `org.bluez`. The module test proves it by calling BlueZ on the
  system bus from a unit with the API's user and sandbox settings.
- **Only the Rust services deny writable-executable memory.** bun's JIT maps
  such memory, so the Dashboard unit leaves `MemoryDenyWriteExecute` off. The
  three units otherwise share one sandbox in
  `nix/module/shared-service-config.nix`.

The module test (`nix/tests/module.nix`, run by `just nix-check`) boots a host
that sets the enable flags and an environment file shaped like a Compose
`.env`. It then moves a database written by an API running as the container's
user into the state directory with the README's commands and reads the record
back. It cannot cover the databases on the Pi, a real Bluetooth adapter, or
outbound network calls, because the test machine has no network and no
adapter.
