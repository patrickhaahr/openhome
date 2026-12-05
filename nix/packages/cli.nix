{
  lib,
  rustPlatform,
  pkg-config,
  aws-lc,
}:
rustPlatform.buildRustPackage {
  pname = "openhome";
  inherit ((lib.importTOML ../../cli/Cargo.toml).package) version;
  src = ../../cli;
  cargoHash = "sha256-K1dwtDDPgax+txLfOIl1i1wQQ6aIuw9s/Dam0NjN7kI=";
  nativeBuildInputs = [ pkg-config ];
  buildInputs = [ aws-lc ];
  doCheck = false;
  meta.mainProgram = "openhome";
}
