# Test the Blood port, optionally narrowed by paths or -k TEXT
[group('blood')]
[working-directory: 'blood']
[positional-arguments]
blood-test *args:
    blood test "$@"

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
