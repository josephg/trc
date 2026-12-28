#!/bin/bash
# one.sh FILE..: small programs through the new core, all that is known of them.
for f in "$@"; do echo "== $f"; for o in "" -O; do rustc +1.101.0 --edition 2021 -Awarnings $o -o /tmp/one$$ "$f" && /tmp/one$$ > /tmp/one$$.a 2>&1; echo "rustc $?"
VERIFY=1 DERUST_CORE=1 SLICE=1 $DERUST --edition 2021 -Awarnings $o -o /tmp/one$$ "$f" 2>&1 | cut -c1-600 | head -60 && /tmp/one$$ > /tmp/one$$.b 2>&1; echo "core $?"; diff /tmp/one$$.a /tmp/one$$.b | head -20; done; done; rm -f /tmp/one$$*
