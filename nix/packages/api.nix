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
let
  sqliteWithoutMemoryStatistics = sqlite.overrideAttrs (old: {
    env = old.env // {
      NIX_CFLAGS_COMPILE = "${old.env.NIX_CFLAGS_COMPILE} -DSQLITE_DEFAULT_MEMSTATUS=0";
    };
  });
in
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
    sqliteWithoutMemoryStatistics
  ];
  dontUseCmakeConfigure = true;
  doCheck = false;
  meta = {
    mainProgram = "openhome-api";
    platforms = lib.platforms.linux;
  };
}
