{ pkgs }:
{
  openhome = pkgs.callPackage ./cli.nix { };
  openhome-api = pkgs.callPackage ./api.nix { };
  openhome-mcp = pkgs.callPackage ./mcp.nix { };
  openhome-dashboard = pkgs.callPackage ./dashboard.nix { };
}
