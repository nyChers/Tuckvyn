# Source this file before running cargo/rustc (bash / CI on Linux/macOS):
#   . ./scripts/rust-env.sh
# Skip this file in CI where rustup is installed normally.
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export PATH="$CARGO_HOME/bin:$PATH"
