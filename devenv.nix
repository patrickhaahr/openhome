{ pkgs, lib, config, inputs, ... }:

{
  # https://devenv.sh/languages/
  languages.rust = {
    enable = true;
    channel = "stable";
  };

  # https://devenv.sh/packages/
  packages = with pkgs; [
    # Rust / Axum API
    openssl
    pkg-config
    sqlx-cli
    sqlite
    # Meal photo AVIF encoding: libavif-sys and libaom-sys build vendored C with CMake.
    # aom prefers yasm; nasm 3's help text fails aom 3.11's nasm capability probe.
    cmake
    yasm

    # Expo / React Native
    bun
    watchman

    # Firmware / PlatformIO (`pio`)
    platformio

    # Repo tooling
    just
    git
    python3
    # TV asset/syntax tools only: importing Qt/GTK development packages here
    # propagates their compiler flags into every Rust build in this shell.
    (writeShellScriptBin "qmlformat" ''
      exec ${lib.getExe' qt6.qtdeclarative "qmlformat"} "$@"
    '')
    (writeShellScriptBin "rsvg-convert" ''
      exec ${lib.getExe' librsvg "rsvg-convert"} "$@"
    '')
  ];

  # https://devenv.sh/integrations/android/
  # Versions match React Native 0.86: compileSdk/targetSdk 36, NDK 27.1
  android = {
    enable = true;
    reactNative.enable = true;
    platforms.version = [ "36" ];
    # safe-area-context uses AGP's default Build Tools 35 alongside Expo's 36.
    buildTools.version = [ "35.0.0" "36.0.0" ];
    ndk = {
      enable = true;
      version = [ "27.1.12297006" ];
    };
    # Flip this on when you want a headless emulator (large download)
    emulator.enable = true;
  };

  # devenv runs `prek run -a` on every shell entry (fmt + clippy ~3min).
  # Hooks are already enforced at commit time, so make the shell-entry run a
  # no-op; remove this if you want lint re-checked on each `cd`.
  tasks."devenv:git-hooks:run".exec = lib.mkForce ":";

  enterShell = ''
    repo_root=$(git rev-parse --show-toplevel 2>/dev/null || pwd)
    export DATABASE_URL="sqlite:$repo_root/api/data/app.db"
    if [ ! -f "$repo_root/api/data/app.db" ]; then
      mkdir -p "$repo_root/api/data"
      sqlx database create && sqlx migrate run --source "$repo_root/api/migrations" >/dev/null
    fi
    export ANDROID_SDK_ROOT="$ANDROID_HOME"
    # Emulator needs its bundled libs on LD_LIBRARY_PATH (otherwise it dies on a
    # libc++ symbol error), and AVDs live in ~/.android/avd, not devenv's
    # default repo-local .android/avd directory.
    export LD_LIBRARY_PATH="$ANDROID_HOME/emulator/lib64:$LD_LIBRARY_PATH"
    export ANDROID_AVD_HOME="$HOME/.android/avd"
    echo "OpenHome development shell (devenv)"
    echo "Run 'just' from the repo root to list available commands"
  '';

  # https://devenv.sh/tests/
  enterTest = ''
    just api-test
  '';

  # https://devenv.sh/git-hooks/
  # Runs through devenv shell so it works even when git commit is invoked
  # outside the devenv environment (plain PATH lacks cargo/just).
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
      args = [ "shell" "--" "just" "check" ];
      pass_filenames = false;
    };
  };
}
