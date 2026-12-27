#!/bin/bash
# Quick local differential run: tests/quick.sh <compiler> files...   (oracle output cached). A test may be a directory with a main.rs, and say `// edition: 2024`.
. "$(dirname "$0")/../tools/rustversion.sh"
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
ulimit -t 20; cc=$1; shift
S=${TMPDIR:-/tmp}/derust-quick-$RUSTUP_TOOLCHAIN; mkdir -p $S; export cc S
one() { f=$1; new=$f; [ -d $f ] && { f=${f%/}/main.rs; new=$(ls -t $(find $1 -type f) | head -1); }; k=$(echo "$f" | tr '/' '_'); ed=$(sed -n 's|^// edition: ||p' $f); ed=${ed:-2021}
  if [ ! -f $S/$k.exp ] || [ $new -nt $S/$k.exp ]; then RUSTC_BOOTSTRAP=1 rustc --edition $ed -A warnings -C debug-assertions=on -C overflow-checks=on $f -o $S/$k.rs 2>$S/$k.rerr || { echo "ORACLE-REJECTS $f"; exit; }; $S/$k.rs >$S/$k.exp 2>/dev/null; r=$?; [ $r = 134 ] && r=101; echo "exit $r" >>$S/$k.exp; fi
  perl -e 'alarm 10; exec @ARGV' $cc --edition $ed $f -o $S/$k.out 2>$S/$k.err || { echo "COMPILE-FAIL $f: $(head -2 $S/$k.err | tr '\n' ' ')"; exit; }
  perl -e 'alarm 10; exec @ARGV' $S/$k.out >$S/$k.got 2>/dev/null; echo "exit $?" >>$S/$k.got
  cmp -s $S/$k.exp $S/$k.got && echo "ok $f" || { echo "FAIL $f"; diff -a $S/$k.exp $S/$k.got | head -${LINES_:-6}; }; }
export -f one
said=$(printf '%s\n' "$@" | xargs -P ${JOBS:-4} -I{} bash -c 'one {}' 2>/dev/null | sort); echo "$said"
n=$(grep -c '^ok ' <<< "$said"); echo "$n of $# ok" >&2; [ $n = $# ]
