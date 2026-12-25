{
  fetchFromGitHub,
  runCommand,
  blood,
}:

let
  source = fetchFromGitHub {
    owner = "anomalyco";
    repo = "blood";
    tag = "v${blood.version}";
    sparseCheckout = [
      "pkg/ui/linux"
      "pkg/ui/web/js"
    ];
    hash = "sha256-hMIpLOzRTwz1UE72bbQtn0Hsg8eUw26Gfp7QmX5on9E=";
  };
in
runCommand "blood-browser-host-${blood.version}" { } ''
  mkdir $out
  cp ${source}/pkg/ui/web/js/{abi,editor,host,render,trap,window}.js $out/
  cp ${source}/pkg/ui/linux/shaders.wgsl.inc $out/ui.wgsl
''
