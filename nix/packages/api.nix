{
  lib,
  rustPlatform,
  cmake,
  yasm,
  perl,
  pkg-config,
  aws-lc,
  sqlite,
}:
rustPlatform.buildRustPackage {
  pname = "openhome-api";
  inherit ((lib.importTOML ../../api/Cargo.toml).package) version;
  src = lib.fileset.toSource {
    root = ../../api;
    fileset = lib.fileset.unions [
      ../../api/Cargo.toml
      ../../api/Cargo.lock
      ../../api/src
      ../../api/migrations
      ../../api/noop_migrations
      ../../api/food_migrations
      ../../api/.sqlx
    ];
  };
  cargoLock.lockFile = ../../api/Cargo.lock;
  env.SQLX_OFFLINE = "true";
  nativeBuildInputs = [
    cmake
    yasm
    perl
    pkg-config
  ];
  buildInputs = [
    aws-lc
    sqlite
  ];
  dontUseCmakeConfigure = true;
  doCheck = false;
  meta = {
    mainProgram = "openhome-api";
    platforms = lib.platforms.linux;
  };
}
