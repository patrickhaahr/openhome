{
  lib,
  rustPlatform,
  pkg-config,
  aws-lc,
}:
rustPlatform.buildRustPackage {
  pname = "openhome-mcp";
  inherit ((lib.importTOML ../../mcp/Cargo.toml).package) version;
  src = lib.fileset.toSource {
    root = ../..;
    fileset = lib.fileset.unions [
      ../../mcp/Cargo.toml
      ../../mcp/Cargo.lock
      ../../mcp/src
      ../../api/Cargo.toml
      ../../api/src
    ];
  };
  cargoRoot = "mcp";
  buildAndTestSubdir = "mcp";
  cargoLock.lockFile = ../../mcp/Cargo.lock;
  nativeBuildInputs = [ pkg-config ];
  buildInputs = [ aws-lc ];
  doCheck = false;
  meta = {
    mainProgram = "openhome-mcp";
    platforms = lib.platforms.linux;
  };
}
