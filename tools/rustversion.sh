# tools/rustversion.sh : to be read by scripts of bash. `rustc` and `cargo` are then those of the version that derust follows, see tools/rustversion.py.
export RUSTUP_AUTO_INSTALL=0
if [ -z "$RUSTUP_TOOLCHAIN" ]; then
  rust_version=$(sed -n '1s/^rust \([^ ]*\) .*/\1/p' "$(dirname "${BASH_SOURCE[0]}")/../core/src/lib/std.version")
  if ls -d "${RUSTUP_HOME:-$HOME/.rustup}/toolchains/$rust_version"-* > /dev/null 2>&1; then
    export RUSTUP_TOOLCHAIN=$rust_version
  else
    echo "rustversion.sh: derust follows rustc $rust_version, which is not installed here (set RUSTUP_TOOLCHAIN to compare with another one)" >&2
    exit 1
  fi
fi
