#!/bin/bash
# REMOTE=HOST tools/freebsd.sh COMPILER [FILES..] : the tests for x86_64-unknown-freebsd. COMPILER makes the programs here, HOST runs them (tests/remote.sh:
# one at a time, limited in time, memory and space, nothing stays there). Without FILES: all that programs of ours can be, and the programs of several crates.
# Expected results are rustc's for this host's own target, which it keeps in target/oracle of the main checkout; crates have theirs in the file.
[ "$REMOTE" ] && [ $# -ge 1 ] || { sed -n 2,4p "$0"; exit 2; }
cc=$(cd "$(dirname "$1")" && pwd)/${1##*/}; shift; cd "$(dirname "$0")/.."; ulimit -t 20; r=0
M=$(cd "$(git rev-parse --git-common-dir 2>/dev/null || echo .git)/.." 2>/dev/null && pwd); export REMOTE ORACLE=${ORACLE:-${M:-$PWD}/target/oracle}
# HOST may be older than x86-64-v3+, the default. A flag of a test comes later and counts.
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT; printf '#!/bin/bash\nexec %q -C target-cpu=x86-64 "$@"\n' "$cc" > "$W/derust"; chmod +x "$W/derust"; cc=$W/derust
if [ $# -gt 0 ]; then tests/target.sh "$cc" x86_64-unknown-freebsd "$@"; exit $?; fi
l=(); for f in tests/run*/*.rs tests/run_files/* tests/panic/*.rs tests/core/*.rs; do case $f in tests/run_linux/*|tests/run_macros/q3.rs|tests/run_surface/asm_arm64.rs|tests/run_surface/asm_x86_64.rs) ;; # what these print depends on the system or the processor
   *) l+=("$f");; esac; done
tests/target.sh "$cc" x86_64-unknown-freebsd "${l[@]}" || r=1
python3 tests/crates.py tests/crates --target x86_64-unknown-freebsd "$cc" || r=1
exit $r
