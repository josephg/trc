#!/bin/sh
# ui.sh : reads the bodies of all functions in rustc's tests/ui that rustc accepts, for their form alone. None may be called wrong.
set -e; cd "$(dirname "$0")"; UI=${UI:-$(python3 ../../../tools/rusttests.py | tail -1)/tests/ui}
[ -d "$UI" ] || { echo "NOT RUN: $UI is not on this machine"; exit 0; }
W=$(mktemp -d); trap 'rm -r "$W"' EXIT
# A folder of its own: judge.py may run at the same time and builds the same program with other flags.
(cd ../.. && RUSTFLAGS=-Awarnings cargo build --release -q -p derust-body-lab --target-dir target/body-ui)
awk -v d="$W" '/^==== /{f = d "/" $2; next} {print > f}' small/facts.txt
grep -rlE '^//@ *(check|build|run)-pass' "$UI" --include='*.rs' | sort > "$W/list"
../../target/body-ui/release/derust-body-lab "$W" core@0.0.0 read 20000 $(cat "$W/list")
