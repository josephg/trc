# tools/rustversion.sh : to be read by scripts of bash. `rustc` and `cargo` are then those of the version that derust follows, see tools/rustversion.py.
if [ -z "$RUSTUP_TOOLCHAIN" ]; then
  rust_version=$(sed -n '1s/^rust \([^ ]*\) .*/\1/p' "$(dirname "${BASH_SOURCE[0]}")/../core/src/lib/std.patch")
  if ls -d "${RUSTUP_HOME:-$HOME/.rustup}/toolchains/$rust_version"-* > /dev/null 2>&1; then
    export RUSTUP_TOOLCHAIN=$rust_version
  else
    echo "rustversion.sh: rustc $rust_version is not installed, the default of this machine stands in" >&2
  fi
fi
