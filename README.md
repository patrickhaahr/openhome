# Hjem

Hjem is a household dashboard, API, MCP server, CLI and Android app written in Blood. The original OpenHome project remains on the master branch.

Run `devenv shell -- just setup` to populate the package cache. Use `devenv shell -- just check` for the workspace tests and repository checks. The [development guide](AGENTS.md) covers the individual targets.

Build Lili’s ARM64 servers and the browser bundle with `devenv shell -- just nix-check`. The NixOS configuration on Lili owns the service settings, storage, credentials and HTTPS routing. Hjem uses an independent copy of the OpenHome databases. Changes made in one application do not sync to the other.

The [comparison](COMPARISON.md) and [known differences](DIFFERENCES.md) describe the original port. The [Bloodshot sources](videos/README.md) document the films made during that work.
