{
  lib,
  rustPlatform,
  pkg-config,
  aws-lc,
}:
rustPlatform.buildRustPackage {
  pname = "openhome";
  inherit ((lib.importTOML ../../cli/Cargo.toml).package) version;
  src = lib.fileset.toSource {
    root = ../../cli;
    fileset = lib.fileset.unions [
      ../../cli/Cargo.toml
      ../../cli/Cargo.lock
      ../../cli/src
    ];
  };
  cargoLock.lockFile = ../../cli/Cargo.lock;
  nativeBuildInputs = [ pkg-config ];
  buildInputs = [ aws-lc ];
  doCheck = false;
  meta.mainProgram = "openhome";
}
