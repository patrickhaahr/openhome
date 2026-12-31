{ fetchurl, stdenvNoCC }:

stdenvNoCC.mkDerivation (finalAttrs: {
  pname = "blood";
  version = "0.0.28";

  src = fetchurl {
    url = "https://github.com/anomalyco/blood/releases/download/v${finalAttrs.version}/blood-${finalAttrs.version}-linux-x86_64.tar.gz";
    hash = "sha256-ZyL0jsBAcBdZXAU5aCB3EyOFYHcQ8WV+N2aISmSDNls=";
  };
  sourceRoot = ".";
  dontFixup = true;

  installPhase = ''
    mkdir -p $out/bin $out/libexec
    cp -r . $out/libexec/blood
    ln -s $out/libexec/blood/blood $out/bin/blood
  '';
})
