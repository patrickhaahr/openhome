# Test the Blood port, optionally narrowed by paths or -k TEXT
[group('blood')]
[working-directory: 'blood']
[positional-arguments]
blood-test *args:
    python3 mobile/tools/gather.py
    blood test "$@"

# Build the API server into blood/build, with the code that one recorded run uses side by side
[group('blood')]
[working-directory: 'blood']
blood-api:
    mkdir -p build
    blood build api -o build/openhome-api --symbols
    python3 tools/code_order.py build/openhome-api build/code-order.txt
    BLOOD_CODE_ORDER="$PWD/build/code-order.txt" blood build api -o build/openhome-api

# Build the Dashboard server into blood/build/dashboard, with everything its panel needs in the browser
[group('blood')]
[working-directory: 'blood']
blood-dashboard:
    mkdir -p build/dashboard/assets
    blood build dashboard -o build/dashboard/openhome-dashboard
    blood build panel.open_surface -o build/dashboard/assets/surface.wasm --target wasm32-unknown-unknown --emit cdylib --opt s
    cp --no-preserve=mode "$BLOOD_BROWSER_HOST"/* build/dashboard/assets/
    cp --no-preserve=mode dashboard/web/* build/dashboard/assets/

# Preview the Dashboard in Blood at http://127.0.0.1:3002/ on the synthetic API's invented data (Ctrl-C stops both)
[group('blood')]
blood-dashboard-synthetic: dashboard-synthetic-build blood-dashboard
    #!/usr/bin/env bash
    set -euo pipefail
    OPENHOME_PREVIEW_API_PORT=3101 TMDB_READ_ACCESS_TOKEN="${TMDB_READ_ACCESS_TOKEN:-}" api/target/debug/examples/dashboard_preview &
    trap "kill $! 2>/dev/null || true" EXIT
    cd blood/build/dashboard
    OPENHOME_API_URL=http://127.0.0.1:3101 API_KEY=synthetic-dashboard-api-key DASHBOARD_BIND_ADDR=127.0.0.1:3002 IDLE_PREVIEW=true ./openhome-dashboard

# Build the phone app for arm64 into blood/build/openhome-phone.apk (an x86_64 emulator needs -Pexpo.useLegacyPackaging=true)
[group('blood')]
[working-directory: 'blood/mobile']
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
    cp android/app/build/outputs/apk/release/app-release.apk ../build/openhome-phone.apk

# Install blood/build/openhome-phone.apk on the device or emulator with this serial, preserving the app's data
[group('blood')]
blood-phone-install serial:
    adb -s {{quote(serial)}} install -r blood/build/openhome-phone.apk

# Regenerate the migrations, test databases and demo data embedded in the Blood port
[group('blood')]
blood-embed:
    python3 blood/tools/embed.py

# List source tests that have no Blood counterpart, optionally under one path
[group('blood')]
blood-parity path="":
    python3 blood/tools/parity.py {{quote(path)}}

# Type-check and test the Blood port and prove its generated files are current
[group('blood')]
blood-check: comment-check file-size-check
    python3 blood/tools/embed.py --check
    python3 blood/mobile/tools/gather.py
    cd blood/mobile && blood check
    cd blood && blood check . && blood test . --all-reaching
