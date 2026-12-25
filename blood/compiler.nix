{
  clang,
  lib,
  libavif,
  runCommand,
  stdenv,
  writeShellScript,
}:

let
  avifLinkingClang = writeShellScript "blood-cc" ''
    exec ${lib.getExe clang} -Wno-unused-command-line-argument \
      -isystem ${lib.getDev libavif}/include \
      -L${lib.getLib libavif}/lib -Wl,-rpath,${lib.getLib libavif}/lib "$@"
  '';
in
runCommand "blood-cc" { meta.mainProgram = "blood-cc"; } ''
  mkdir -p $out/bin $out/lib $out/lib64
  cp ${avifLinkingClang} $out/bin/blood-cc
  ln -s ${lib.getDev stdenv.cc.libc}/include $out/include
  ln -s ${lib.getLib clang.cc}/lib/clang $out/lib/clang
  ln -s "$(dirname "$(realpath $out/include/linux)")" $out/lib64/clang
''
