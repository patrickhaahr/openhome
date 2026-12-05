# Repository guidance

- Read `CONTEXT.md` and the `docs/context/` area files it links before changing product behavior or domain terminology.
- Run project commands through `devenv shell -- <command>`.
- Use `just` recipes; run `just` to list them. Add a recipe when a required project command is missing.
- Keep every file under 20,000 bytes, the cap `tools/git-file-size-guard` enforces at commit time; `just file-size-check` lists offenders. Split by responsibility; `.gitattributes` exemptions are only for generated output and plain data.
- Write no code comments ([ADR 0018](docs/adr/0018-no-code-comments.md)): put the why in names, types and tests, decisions in `docs/adr/`, and known hacks in GitHub issues. `just comment-check` ratchets the remaining ones down.
- After changes, run the modified areas' `just <area>-check` gates and fix all errors; `just check` runs every area.
- Deploy: read [the deployment skill](.agents/skills/deploy/SKILL.md) when asked to deploy or release this repository to the Pi, including a bare "deploy" request.
- Verify: read [the verification skill](.agents/skills/verify-openhome/SKILL.md) when proving an API, MCP or Dashboard change works on a running stack.
- Nix: read [ADR 0037](docs/adr/0037-native-nixos-packaging.md) before changing `flake.nix`, `flake.lock` or `nix/`, and run `just nix-dashboard-hashes` after changing `dashboard/bun.lock` or `flake.lock`. `just check` leaves out `just nix-check` because it needs KVM and takes minutes. Run it after changing those files or what the api, mcp or dashboard package builds from (manifests, lockfiles, migrations), and before a release.
