# Build every flake package and run the NixOS module VM test for this machine's system
[group('nix')]
nix-check:
    nix flake check --print-build-logs

# Rewrite nix/packages/dashboard-deps.json after dashboard/bun.lock or the flake's bun changes (aarch64-linux needs binfmt or a remote builder)
[group('nix')]
nix-dashboard-hashes:
    #!/usr/bin/env bash
    set -euo pipefail
    hash_for() {
        local log
        log=$(nix build --impure --no-link --expr "(builtins.getFlake \"git+file://$PWD\").packages.$1.openhome-dashboard.deps.overrideAttrs { outputHash = \"\"; }" 2>&1) || true
        sed -n 's/^ *got: *//p' <<<"$log" | grep . || { echo "$log" >&2; return 1; }
    }
    x86_64=$(hash_for x86_64-linux)
    aarch64=$(hash_for aarch64-linux)
    printf '{\n  "x86_64-linux": "%s",\n  "aarch64-linux": "%s"\n}\n' "$x86_64" "$aarch64" > nix/packages/dashboard-deps.json
    cat nix/packages/dashboard-deps.json
