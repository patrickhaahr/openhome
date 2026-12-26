{
  clang,
  lib,
  lld,
  runCommand,
  writeShellScript,
  arm,
}:
let
  libc = arm.glibc;
  gcc = arm.stdenv.cc.cc;
  wrapper = writeShellScript "blood-cc" ''
    exec ${clang.cc}/bin/clang -Wno-unused-command-line-argument \
      --target=aarch64-unknown-linux-gnu -fuse-ld=${lld}/bin/ld.lld \
      --gcc-toolchain=${gcc} \
      -isystem ${lib.getDev libc}/include -isystem ${arm.linuxHeaders}/include \
      -isystem ${lib.getDev arm.libavif}/include \
      '-DLIBAVIF_PATH="${lib.getLib arm.libavif}/lib/libavif.so"' \
      -B${libc}/lib -L${libc}/lib -L${lib.getLib gcc}/lib \
      -Wl,--dynamic-linker=${libc}/lib/ld-linux-aarch64.so.1,-rpath,${libc}/lib:${lib.getLib gcc}/lib "$@"
  '';
in
runCommand "blood-cc" { meta.mainProgram = "blood-cc"; } ''
  mkdir -p $out/bin $out/lib $out/lib64
  cp ${wrapper} $out/bin/blood-cc
  ln -s ${lib.getDev libc}/include $out/include
  ln -s ${lib.getLib clang.cc}/lib/clang $out/lib/clang
  ln -s ${arm.linuxHeaders}/include $out/lib64/clang
''
