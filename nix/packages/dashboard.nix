{
  lib,
  stdenvNoCC,
  bun,
  makeBinaryWrapper,
}:
let
  manifest = lib.importJSON ../../dashboard/package.json;
  installInputsDigest = builtins.substring 0 12 (
    builtins.hashString "sha256" (
      builtins.toJSON (removeAttrs manifest [ "version" ]) + builtins.readFile ../../dashboard/bun.lock
    )
  );
  deps = stdenvNoCC.mkDerivation {
    name = "openhome-dashboard-deps-bun-${bun.version}-${installInputsDigest}";
    src = lib.fileset.toSource {
      root = ../../dashboard;
      fileset = lib.fileset.unions [
        ../../dashboard/package.json
        ../../dashboard/bun.lock
      ];
    };
    nativeBuildInputs = [ bun ];
    dontConfigure = true;
    dontFixup = true;
    buildPhase = ''
      runHook preBuild
      export HOME=$TMPDIR
      bun install --frozen-lockfile --no-progress --ignore-scripts
      runHook postBuild
    '';
    installPhase = ''
      runHook preInstall
      rm -rf node_modules/.cache
      mkdir -p $out
      cp -R node_modules $out/
      runHook postInstall
    '';
    outputHashMode = "recursive";
    outputHashAlgo = "sha256";
    outputHash = (lib.importJSON ./dashboard-deps.json).${stdenvNoCC.hostPlatform.system};
  };
in
stdenvNoCC.mkDerivation {
  pname = "openhome-dashboard";
  inherit (manifest) version;
  src = lib.fileset.toSource {
    root = ../../dashboard;
    fileset = lib.fileset.unions [
      ../../dashboard/package.json
      ../../dashboard/bun.lock
      ../../dashboard/vite.config.ts
      ../../dashboard/tsconfig.json
      ../../dashboard/src
      ../../dashboard/public
    ];
  };
  nativeBuildInputs = [
    bun
    makeBinaryWrapper
  ];
  dontConfigure = true;
  buildPhase = ''
    runHook preBuild
    export HOME=$TMPDIR
    cp -R ${deps}/node_modules node_modules
    chmod -R u+w node_modules
    bun --bun node_modules/vite/bin/vite.js build
    runHook postBuild
  '';
  installPhase = ''
    runHook preInstall
    mkdir -p $out/share
    cp -R .output $out/share/openhome-dashboard
    makeBinaryWrapper ${lib.getExe bun} $out/bin/openhome-dashboard \
      --add-flags $out/share/openhome-dashboard/server/index.mjs \
      --set-default NODE_ENV production
    runHook postInstall
  '';
  passthru = { inherit deps; };
  meta = {
    mainProgram = "openhome-dashboard";
    platforms = lib.platforms.linux;
  };
}
