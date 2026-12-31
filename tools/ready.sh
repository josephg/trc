#!/bin/bash
# tools/ready.sh: may this work tree go onto main? Run it before each push; it takes some four minutes and ends with a clear yes or no.
#   It builds the compiler of the tree as it is, with uncommitted changes, and runs our own programs and a few real projects and
#   crates (tests/ready.txt) through the queue, with the borrow checker on. What passes on main has to pass.
#   tools/ready.sh --push      merges origin/main first and pushes to main what was READY. One tree at a time does so: the others wait their
#                              turn here, so that nobody's main moves while it is tested. What is not committed is refused.
#   tools/ready.sh --update    also writes what passes now into tests/ready.txt: when something new works, or for another choice
cd "$(dirname "$0")/.." || exit 1
q=${Q:-$HOME/src/derust/queue/bin/q}
if [ "$1" = --push ]; then
    git diff --quiet HEAD || { echo "ready.sh: there are changes that are not committed"; exit 1; }
    # Held as long as this shell lives. macOS has no flock(1).
    exec 9>"${TURN:-$HOME/src/derust/queue/data/push.lock}"
    perl -e 'use Fcntl ":flock"; open(my $f, ">&=", 9) or die $!; flock($f, LOCK_EX | LOCK_NB) or do { print "waits for its turn to push\n"; flock($f, LOCK_EX) or die $! }' || exit 1
    git fetch --quiet origin main && git merge --quiet --no-edit origin/main || { echo "ready.sh: the merge with origin/main needs you"; exit 1; }
    tested=$(git rev-parse HEAD)
    tools/ready.sh || exit 1
    git push origin "$tested:main" || { echo "ready.sh: READY, but main has moved: somebody has pushed without waiting for a turn"; exit 1; }
    echo "on main: $tested"; exit 0
fi
keep=(); [ "$1" = --update ] && keep=(--keep ready-list=target/ready-list)
"$q" test --build iter --cores 7 --time 4m --limit 25m --first --name ready --tail 40 --again "${keep[@]}" -- "python3 tools/ready.py \$DERUST $1" || exit 1
[ "$1" != --update ] || { d=$(mktemp -d) && "$q" data get ready-list "$d/list" && cp "$d/list/ready.txt" tests/ready.txt && git diff --stat tests/ready.txt; }
