default:
    @just --list

setup:
    python3 mobile/tools/gather.py
    blood pkg fetch

check: blood-check comment-check docs-check

file-size-check:
    bash tools/git-file-size-guard --tree

comment-check:
    blood run gates -- comments check

docs-check:
    blood run gates -- doc-links

nix-check:
    nix build .#hjem-arm64 --no-link

# Test the Blood port, optionally narrowed by paths or -k TEXT
[group('blood')]
[positional-arguments]
blood-test *args:
    python3 mobile/tools/gather.py
    blood test "$@"

# Build the API server into build, with the code that one recorded run uses side by side
[group('blood')]
blood-api:
    mkdir -p build
    blood build api/hjem -o build/hjem-api --symbols
    python3 tools/code_order.py build/hjem-api build/code-order.txt
    BLOOD_CODE_ORDER="$PWD/build/code-order.txt" blood build api/hjem -o build/hjem-api

# Build the Dashboard server into build/dashboard, with everything its panel needs in the browser
[group('blood')]
blood-dashboard:
    mkdir -p build/dashboard/assets
    blood build dashboard/server -o build/dashboard/hjem-dashboard
    BLOOD_CC="$BLOOD_WASM_CC" blood build panel.open_surface -o build/dashboard/assets/surface.wasm --target wasm32-unknown-unknown --emit cdylib --opt s
    cp --no-preserve=mode "$BLOOD_BROWSER_HOST"/* build/dashboard/assets/
    cp --no-preserve=mode dashboard/web/* build/dashboard/assets/

# Build the phone app for arm64 into build/hjem-phone.apk (an x86_64 emulator needs -Pexpo.useLegacyPackaging=true)
[group('blood')]
[working-directory: 'mobile']
[positional-arguments]
blood-phone-apk *gradle_args:
    #!/usr/bin/env bash
    set -euo pipefail
    ANDROID_HOME="$(nix build --impure --no-link --print-out-paths --file sdk.nix)/libexec/android-sdk"
    export ANDROID_HOME ANDROID_SDK_ROOT="$ANDROID_HOME" EXPO_NO_TELEMETRY=1
    python3 tools/gather.py
    bun install --frozen-lockfile
    node_modules/.bin/expo prebuild --platform android --no-install
    env -u BLOOD_CC android/gradlew --project-dir android --console=plain :app:assembleRelease "$@"
    mkdir -p ../build
    cp android/app/build/outputs/apk/release/app-release.apk ../build/hjem-phone.apk

# Install build/hjem-phone.apk on the device or emulator with this serial, preserving the app's data
[group('blood')]
blood-phone-install serial:
    adb -s {{quote(serial)}} install -r build/hjem-phone.apk

# Regenerate the migrations, test databases and demo data embedded in the Blood port
[group('blood')]
blood-embed:
    python3 tools/embed.py

# Type-check and test the Blood port and prove its generated files are current
[group('blood')]
blood-check: file-size-check
    python3 tools/embed.py --check
    python3 mobile/tools/gather.py
    cd mobile && blood check
    blood check . && blood test . --all-reaching
