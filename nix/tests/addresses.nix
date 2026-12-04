{ self, pkgs }:
let
  inherit (pkgs) lib;
  addresses = import ../module/addresses.nix lib;
  expected = {
    "127.0.0.1" = {
      socketAddress = "127.0.0.1:8000";
      localUrl = "http://127.0.0.1:8000";
    };
    "192.168.1.10" = {
      socketAddress = "192.168.1.10:8000";
      localUrl = "http://192.168.1.10:8000";
    };
    "0.0.0.0" = {
      socketAddress = "0.0.0.0:8000";
      localUrl = "http://127.0.0.1:8000";
    };
    "::" = {
      socketAddress = "[::]:8000";
      localUrl = "http://[::1]:8000";
    };
    "[::]" = {
      socketAddress = "[::]:8000";
      localUrl = "http://[::1]:8000";
    };
    "::1" = {
      socketAddress = "[::1]:8000";
      localUrl = "http://[::1]:8000";
    };
    "[::1]" = {
      socketAddress = "[::1]:8000";
      localUrl = "http://[::1]:8000";
    };
    "fd7a:115c:a1e0::1" = {
      socketAddress = "[fd7a:115c:a1e0::1]:8000";
      localUrl = "http://[fd7a:115c:a1e0::1]:8000";
    };
  };
  actual = lib.mapAttrs (
    address: _: lib.mapAttrs (_: render: render address 8000) addresses
  ) expected;

  ipv6Loopback =
    (pkgs.nixos {
      imports = [ self.nixosModules.default ];
      services.openhome.api.listenAddress = "[::1]";
    }).config.services.openhome;
  apiUrlDefaults = {
    mcp = ipv6Loopback.mcp.apiUrl;
    dashboard = ipv6Loopback.dashboard.apiUrl;
  };
  expectedApiUrlDefaults = {
    mcp = "http://[::1]:8000";
    dashboard = "http://[::1]:8000";
  };
in
assert lib.assertMsg (actual == expected) "addresses render as ${builtins.toJSON actual}";
assert lib.assertMsg (
  apiUrlDefaults == expectedApiUrlDefaults
) "the apiUrl defaults for an API on [::1] are ${builtins.toJSON apiUrlDefaults}";
pkgs.emptyFile
