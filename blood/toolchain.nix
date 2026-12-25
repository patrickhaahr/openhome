{ fetchurl, stdenvNoCC }:

stdenvNoCC.mkDerivation (finalAttrs: {
  pname = "blood";
  version = "0.0.23";

  src = fetchurl {
    url = "https://github.com/anomalyco/blood/releases/download/v${finalAttrs.version}/blood-${finalAttrs.version}-linux-x86_64.tar.gz";
    hash = "sha256-Irx7SJZgffwNadq5HbVEFrlDZ7gWRud9EgVPaChm7Jo=";
  };
  sourceRoot = ".";
  dontFixup = true;

  installPhase = ''
    mkdir -p $out/bin $out/libexec
    cp -r . $out/libexec/blood
    ln -s $out/libexec/blood/blood $out/bin/blood
  '';
})
