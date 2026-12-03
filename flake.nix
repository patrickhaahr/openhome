{
  description = "OpenHome packages";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = f: lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      packagesFor = pkgs: import ./nix/packages { inherit pkgs; };
      supportedPackagesFor =
        pkgs: lib.filterAttrs (_: lib.meta.availableOn pkgs.stdenv.hostPlatform) (packagesFor pkgs);
    in
    {
      packages = forAllSystems (
        pkgs:
        let
          packages = supportedPackagesFor pkgs;
        in
        packages // { default = packages.openhome; }
      );

      overlays.default = final: _: packagesFor final;

      checks = forAllSystems supportedPackagesFor;
    };
}
