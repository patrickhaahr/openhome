# Test the Blood port, optionally narrowed by paths or -k TEXT
[group('blood')]
[working-directory: 'blood']
[positional-arguments]
blood-test *args:
    blood test "$@"

# Regenerate the migrations and test databases embedded in the Blood API
[group('blood')]
blood-migrations:
    python3 blood/tools/embed_migrations.py

# List Rust tests that have no Blood counterpart, optionally under one path
[group('blood')]
blood-parity path="":
    python3 blood/tools/parity.py {{quote(path)}}

# Type-check and test the Blood port and prove its generated files are current
[group('blood')]
blood-check: comment-check file-size-check
    python3 blood/tools/embed_migrations.py --check
    cd blood && blood check . && blood test . --all-reaching
