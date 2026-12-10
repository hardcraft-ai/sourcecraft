#!/bin/sh
# Build and check. Rust toolchain and build output live on /Volumes/HOMEROS when that disk is there.
#   sh rakenna.sh              release build
#   sh rakenna.sh test         unit tests
#   sh rakenna.sh ci           build, tests, clippy, every fact file checked
# Releases are built by the hosted machines when asked for (.github/workflows/build.yml, AGENTS.md).
# The test of the database as the store runs when SOURCECRAFT_TEST_DB names a database to test in (or
# "test_db" in ~/SourceCraft/settings.json does); it is skipped otherwise.
set -e
cd "$(dirname "$0")/engine"
H=/Volumes/HOMEROS/rust
if [ -d "$H/cargo/bin" ]; then
  export RUSTUP_HOME=$H/rustup CARGO_HOME=$H/cargo CARGO_TARGET_DIR=$H/target/sourcecraft
  export PATH=$H/cargo/bin:$PATH
fi
case "${1:-build}" in
  test) cargo test --release ;;
  ci)
    if [ -z "$SOURCECRAFT_TEST_DB" ] && [ -f "$HOME/SourceCraft/settings.json" ]; then
      SOURCECRAFT_TEST_DB=$(sed -n 's/.*"test_db"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$HOME/SourceCraft/settings.json" | head -1)
      [ -n "$SOURCECRAFT_TEST_DB" ] && export SOURCECRAFT_TEST_DB
    fi
    [ -n "$SOURCECRAFT_TEST_DB" ] && echo "database   tested in ${SOURCECRAFT_TEST_DB%%\?*}" || echo "database   not tested: SOURCECRAFT_TEST_DB names none"
    cargo build --release
    cargo test --release
    cargo clippy --release --all-targets -- -D warnings
    # The repository's own fact files, whatever store this machine uses.
    SOURCECRAFT_DB=files "${CARGO_TARGET_DIR:-target}/release/sourcecraft" facts check --facts ../facts
    ;;
  *) cargo build --release ;;
esac
