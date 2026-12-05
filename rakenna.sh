#!/bin/sh
# Build and check. Rust toolchain and build output live on /Volumes/HOMEROS when that disk is there.
#   sh rakenna.sh              release build
#   sh rakenna.sh test         unit tests
#   sh rakenna.sh ci           build, tests, clippy, every fact file checked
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
    cargo build --release
    cargo test --release
    cargo clippy --release -- -D warnings
    "${CARGO_TARGET_DIR:-target}/release/sourcecraft" facts check --facts ../facts
    ;;
  *) cargo build --release ;;
esac
