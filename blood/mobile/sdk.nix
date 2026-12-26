let
  lock = builtins.fromJSON (builtins.readFile ../../flake.lock);
  pkgs = import (fetchTree lock.nodes.nixpkgs.locked) {
    config.android_sdk.accept_license = true;
    config.allowUnfree = true;
  };
in
(pkgs.androidenv.composeAndroidPackages {
  platformVersions = [ "36" "37.0" ];
  buildToolsVersions = [ "36.0.0" "37.0.0" ];
  includeNDK = true;
  ndkVersions = [ "27.1.12297006" ];
  cmakeVersions = [ "3.22.1" ];
}).androidsdk
