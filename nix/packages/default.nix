{ pkgs }:
{
  openhome = pkgs.callPackage ./cli.nix { };
}
