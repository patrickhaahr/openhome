{ pkgs, lib, ... }:

let
  blood = pkgs.callPackage ./toolchain.nix { };
in
{
  packages = with pkgs; [
    blood
    clang
    lld
    valgrind
    just
    git
    python3
    sqlite
    bun
    nodejs
  ];

  languages.java.jdk.package = pkgs.jdk17;
  android = {
    enable = true;
    platforms.version = [ "36" ];
    buildTools.version = [ "36.0.0" ];
    ndk.enable = false;
    cmake.version = [ ];
    extras = [ ];
    emulator.enable = true;
  };

  tasks."devenv:git-hooks:run".exec = lib.mkForce ":";
  env.BLOOD_CC = lib.getExe (pkgs.callPackage ./compiler.nix { });
  env.BLOOD_WASM_CC = "${pkgs.clang.cc}/bin/clang";
  env.BLOOD_BROWSER_HOST = pkgs.callPackage ./browser-host.nix { inherit blood; };

  enterShell = ''
    export ANDROID_SDK_ROOT="$ANDROID_HOME"
    # Emulator needs its bundled libs on LD_LIBRARY_PATH (otherwise it dies on a
    # libc++ symbol error), and AVDs live in ~/.android/avd, not devenv's
    # default repo-local .android/avd directory.
    export LD_LIBRARY_PATH="$ANDROID_HOME/emulator/lib64:$LD_LIBRARY_PATH"
    export ANDROID_AVD_HOME="$HOME/.android/avd"
  '';

  enterTest = "just check";

  git-hooks.hooks = {
    git-file-size-guard = {
      enable = true;
      name = "git-file-size-guard";
      entry = "bash tools/git-file-size-guard";
      pass_filenames = false;
      always_run = true;
    };
    just-check = {
      enable = true;
      name = "just check";
      entry = "${pkgs.devenv}/bin/devenv";
      args = [
        "shell"
        "--"
        "just"
        "check"
      ];
      pass_filenames = false;
    };
  };
}
