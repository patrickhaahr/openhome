{
  clang,
  lib,
  libavif,
  lld,
  runCommand,
  stdenv,
  writeShellScript,
}:

let
  clangWithAvif = writeShellScript "blood-cc" ''
    exec ${lib.getExe clang} -Wno-unused-command-line-argument \
      -isystem ${lib.getDev libavif}/include \
      '-DLIBAVIF_PATH="${lib.getLib libavif}/lib/libavif.so"' \
      ''${BLOOD_CODE_ORDER:+-fuse-ld=${lib.getExe' lld "ld.lld"} -Wl,--no-warn-symbol-ordering "-Wl,--symbol-ordering-file=$BLOOD_CODE_ORDER"} "$@"
  '';
in
runCommand "blood-cc" { meta.mainProgram = "blood-cc"; } ''
  mkdir -p $out/bin $out/lib $out/lib64
  cp ${clangWithAvif} $out/bin/blood-cc
  ln -s ${lib.getDev stdenv.cc.libc}/include $out/include
  ln -s ${lib.getLib clang.cc}/lib/clang $out/lib/clang
  ln -s "$(dirname "$(realpath $out/include/linux)")" $out/lib64/clang
''
