#!/bin/bash
# tools/ready.sh: may this work tree go onto main? Run it before each push; it takes some four minutes and ends with a clear yes or no.
#   It builds the compiler of the tree as it is, with uncommitted changes, and runs our own programs and a few real projects and
#   crates (tests/ready.txt) through the queue, with the borrow checker on. What passes on main has to pass.
#   tools/ready.sh --push      merges origin/main, tests, and pushes to main what was READY: one tree at a time, the others wait (tools/push.py)
#   tools/ready.sh --update    also writes what passes now into tests/ready.txt: when something new works, or for another choice
cd "$(dirname "$0")/.." || exit 1
q=${Q:-$HOME/src/derust/queue/bin/q}
[ "$1" != --push ] || exec python3 tools/push.py
keep=(); [ "$1" = --update ] && keep=(--keep ready-list=target/ready-list)
"$q" test --build iter --cores 7 --time 4m --limit 25m --first --name ready --tail 40 --again "${keep[@]}" -- "python3 tools/ready.py \$DERUST $1" || exit 1
[ "$1" != --update ] || { d=$(mktemp -d) && "$q" data get ready-list "$d/list" && cp "$d/list/ready.txt" tests/ready.txt && git diff --stat tests/ready.txt; }
