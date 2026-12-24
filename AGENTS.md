# Repository guidance

- Read `CONTEXT.md` and the `docs/context/` area files it links before changing product behavior or domain terminology. Area rules live in `dashboard/AGENTS.md` and `blood/AGENTS.md`.
- Run project commands through `devenv shell -- <command>` and prefer `just` recipes (`just` lists them); add a recipe when a needed command is missing.
- After changes, run the modified areas' `just <area>-check` gates and fix every error; `just check` runs all of them and is the commit hook.
- When `just file-size-check` fails, split the file by responsibility; `.gitattributes` exemptions are only for generated output and plain data.
- Deploy OpenHome with the [Lili NixOS skill](.agents/skills/deploy/SKILL.md) for a bare “deploy”, a production revision pin or a check that Lili runs the requested revision.
- Verify: read [the verification skill](.agents/skills/verify-openhome/SKILL.md) to prove an API, MCP or Dashboard change works on a running stack.
- Nix: read [ADR 0037](docs/adr/0037-native-nixos-packaging.md) before changing `flake.nix`, `flake.lock` or `nix/`, and run `just nix-dashboard-hashes` after changing `dashboard/bun.lock` or `flake.lock`. `just check` leaves out the KVM-bound `just nix-check`; run it after changing those files or what the api, mcp or dashboard packages build from, and before a release.
