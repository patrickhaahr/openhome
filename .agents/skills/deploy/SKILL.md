---
name: deploy
description: Deploy OpenHome to Lili on NixOS, pin a branch or merge revision, or verify that Lili runs the requested revision. A bare “deploy” targets Lili.
---

# Deploy OpenHome to Lili

Run project commands through `devenv shell --` in the checkout named below.
Only use OpenHome’s own `just deploy` for an explicitly requested legacy
[Compose release](../../../dashboard/README.md#docker-deployment).

## Select the source

1. **OpenHome.** Inspect the working tree and resolve the requested revision
   to a full SHA. For latest master, fetch and resolve `origin/master`. For
   a merged PR, use its merge commit. Account for local changes separately.
   Run the release checks in [AGENTS.md](../../../AGENTS.md) against the
   selected source. Push only with explicit authorization.
2. **NixOS.** Read `~/nixos-config/AGENTS.md` and inspect the checkout,
   `flake.lock` and `modules/aspects/homelab/openhome.nix`. Identify the
   deployment checkout by comparing its unmodified system output path
   with Lili’s active path below. If the main checkout includes unrelated
   host changes, use a checkout based on the running configuration.
   Keep the durable pin in the main checkout aligned with the release.

## Build and compare

1. For a persistent release, use a revision available on GitHub. In each
   affected NixOS checkout, set `rev` to the selected SHA and run
   `devenv shell -- nix flake lock --override-input openhome "github:patrickhaahr/openhome/$rev"`.
   Confirm the locked revision and review the diff for unrelated changes.
   Run `devenv shell -- just verify lili` and commit the verified pin locally.
   For a pin-only request, report the commit and stop before activation.
   For verification only, leave the lock unchanged and pass
   `--override-input openhome "github:patrickhaahr/openhome/$rev" --no-write-lock-file`
   to the build instead.
2. From the deployment checkout on Nika, build the actual system. Lili’s
   host module selects the ARM cross-builds and the native dashboard build.
   `just verify lili` only dry-runs this part.

   ```sh
   system=$(devenv shell -- nix build --no-link --print-out-paths \
     .#nixosConfigurations.lili.config.system.build.toplevel) || exit 1
   printf '%s\n' "$system"
   ssh lili 'readlink -f /run/current-system; readlink -f /nix/var/nix/profiles/system'
   ```

3. Compare the output path with both the active system and the boot
   profile. If both match, skip activation. Different Git revisions can
   produce the same system. For verification only, report any mismatch
   and continue to live checks without changing the host.

## Activate a changed system

1. Copy the build with `nix copy --to ssh-ng://lili "$system"`. Inspect
   `ssh lili "sudo -n '$system/bin/switch-to-configuration' dry-activate"`.
   Resolve unrelated service changes before switching.
2. Before switching, record the previous system path and a private backup
   location. Back up the SQLite databases in `/var/lib/openhome` with
   SQLite’s online backup facility and copy `meal-photos/` with `app.db`.
   Verify the copies are readable and consistent. Keep the original data
   in place.
3. From the same NixOS checkout on Nika, run
   `devenv shell -- just deploy lili` following the host’s elevation
   instructions. Recheck both system paths against the build. If the
   command fails, check whether activation already succeeded before
   retrying the failed phase.

## Verify the running release

- Check `ActiveState`, `NRestarts` and recent journal errors for
  `openhome-api`, `openhome-mcp` and `openhome-dashboard`. Allow time
  for startup, then confirm the services stay active.
- Use the live host’s credentials without printing them. Confirm an
  authenticated API read, a read-only MCP tool call and an HTTPS dashboard
  page with its referenced assets. Exercise the changed behavior with a
  safe read-back. Keep synthetic preview results separate.
- Report the source SHA, pin commit, active and boot path comparison,
  live results, any backup location and remaining gaps. On failure,
  preserve the previous generation and backups. Check migration
  compatibility before rollback. Restore data only under a deliberate
  recovery plan that keeps `app.db` and `meal-photos/` together.
