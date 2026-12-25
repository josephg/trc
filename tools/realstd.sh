#!/bin/bash
# tools/realstd.sh COMPILER OUT [--src RUST] [OPTIONS OF THE COMPILER..] : the real core, alloc and std as images, for programs with `--image OUT/std/libstd`. Experimental.
# From the component rust-src of the installed rustc, or RUST, a directory with library/ (and library/vendor). core, alloc and std go through tools/realcore.py: it rewrites a copy
# and blanks what does not compile; OUT/{core,alloc,std}.log tell what. OUT/dep has the crates that std needs. OUT must be new. About two minutes.
. "$(dirname "$0")/rustversion.sh"
export RUSTUP_AUTO_INSTALL=0; cd "$(dirname "$0")/.." || exit 2; [ $# -ge 2 ] || { sed -n 2,4p tools/realstd.sh; exit 2; }
D=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); mkdir -p "$(dirname "$2")"; O=$(cd "$(dirname "$2")" && pwd)/$(basename "$2"); shift 2
rust=; [ "$1" != --src ] || { rust=$(cd "$2" && pwd); shift 2; }
rust=${rust:-$(rustc --print sysroot)/lib/rustlib/src/rust}; L=$rust/library V=$rust/library/vendor
[ -d "$V" ] || { echo "no $V: rustup component add rust-src, or --src"; exit 2; }
mkdir "$O" "$O/dep" || exit 2
opts=(-C debug-assertions=off "$@"); case " $*" in *" wasm32"*) ;; *) opts=(-C panic=unwind "${opts[@]}");; esac; # as rustc has it, also for programs with -C panic=abort
t=$(printf '%s\n' "$@" | grep -A1 '^--target$' | tail -1); export STD_ENV_ARCH=${t%%-*}; [ "$t" ] || case $(uname -m) in arm64|aarch64) STD_ENV_ARCH=aarch64;; *) STD_ENV_ARCH=x86_64;; esac
# Images of the library note only the name of the one below them: here they lie in several folders.
opts+=(-L "$O/core" -L "$O/alloc" -L "$O/dep")
real() { local c=$1; shift; python3 tools/realcore.py "$D" "$rust" --crate $c --out "$O/$c" --time 600 "$@" > "$O/$c.log" 2>&1; [ -f "$O/$c/lib$c" ] || { tail -5 "$O/$c.log"; exit 1; }; sed -n '/^Blanked/,/^$/p' "$O/$c.log" | awk -v c=$c 'NR > 1 { n += $1 } END { print c ": " n + 0 " items blanked" }'; }
real core --flags "${opts[*]}"
real alloc --on "$O/core" --flags "${opts[*]}"
im=$O/alloc/liballoc x=()
# With metadata of their own: a program may use another cfg_if or libc.
one() { local n=$1 e=$2 f=$3; shift 3; "$D" --library --crate-type lib --crate-name $n -C metadata=std --edition $e --image "$im" "${x[@]}" "${opts[@]}" "$@" $f -o "$O/dep/lib$n" || exit 1; im=$O/dep/lib$n; x+=(--extern "$n=$im"); }
# What it would do in assembler it also has in Rust.
one compiler_builtins 2024 "$L"/compiler-builtins/compiler-builtins/src/lib.rs --cfg 'feature="compiler-builtins"' --cfg 'feature="unmangled-names"' --cfg intrinsics_enabled --cfg optimizations_enabled --cfg mem_unaligned --cfg f16_enabled --cfg f128_enabled $([ "$t" != wasm32-wasip1 ] || echo '--cfg target_os="unknown"')
one cfg_if 2018 "$V"/cfg-if-*/src/lib.rs
one libc 2021 "$V"/libc-0.2*/src/lib.rs --cfg 'feature="extra_traits"' --cfg freebsd12
one hashbrown 2024 "$V"/hashbrown-*/src/lib.rs --cfg 'feature="nightly"' --cfg 'feature="rustc-internal-api"' --cfg 'feature="core"' --cfg 'feature="alloc"'
one rustc_demangle 2018 "$V"/rustc-demangle-*/src/lib.rs
[ "$STD_ENV_ARCH" = wasm32 ] || {
    # What finds the names and lines of a backtrace in the program's file.
    dep='feature="rustc-dep-of-std"'
    one adler2 2021 "$V"/adler2-*/src/lib.rs --cfg "$dep"
    one miniz_oxide 2021 "$V"/miniz_oxide-*/src/lib.rs --cfg "$dep"
    one memchr 2021 "$V"/memchr-*/src/lib.rs --cfg "$dep"
    one gimli 2024 "$V"/gimli-*/src/lib.rs --cfg "$dep" --cfg 'feature="read"' --cfg 'feature="read-core"'
    one object 2018 "$V"/object-*/src/lib.rs --cfg "$dep" $(printf -- '--cfg feature="%s" ' read_core elf macho pe coff unaligned archive)
    one addr2line 2018 "$V"/addr2line-*/src/lib.rs --cfg "$dep"
}
one unwind 2024 "$L"/unwind/src/lib.rs
one std_detect 2024 "$L"/std_detect/src/lib.rs
x+=(--extern "alloc=$O/alloc/liballoc")
case $t in
    wasm32-wasip1) one wasip1 2021 "$V"/wasip1-1*/src/lib.rs --cfg 'feature="rustc-dep-of-std"';;
    wasm32-unknown-unknown) one dlmalloc 2021 "$V"/dlmalloc-*/src/lib.rs --cfg 'feature="rustc-dep-of-std"';;
esac
one panic_abort 2024 "$L"/panic_abort/src/lib.rs
# Which of the two a program gets is told by its `-C panic`.
one panic_unwind 2024 "$L"/panic_unwind/src/lib.rs
real std --on "$O/core" --flags "--image $im ${x[*]} ${opts[*]} --cfg backtrace_in_libstd --cfg feature=\"backtrace\""
