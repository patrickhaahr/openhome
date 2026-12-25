# Test the Blood port, optionally narrowed by paths or -k TEXT
[group('blood')]
[working-directory: 'blood']
[positional-arguments]
blood-test *args:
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
    cp --no-preserve=mode "$BLOOD_BROWSER_HOST"/* dashboard/web/* build/dashboard/assets/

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
    cd blood && blood check . && blood test . --all-reaching
