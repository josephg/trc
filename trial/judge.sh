#!/bin/bash
# judge.sh [COMMIT [SET..]]: runs the programs of all.py on leaf with core/body and core/traits as COMMIT has them (a branch, too), or without
# one as they are in this work tree. The translation and the programs are always those of this work tree. It works in a clone that goes
# away, and writes nothing to the shared repository. If COMMIT has another interface, it does not build: then mend core/src/slice*.rs first.
set -e; HERE=$(cd "$(dirname "$0")/.." && pwd); Q=/Users/seph/src/derust/queue/bin/q; REV=$1; shift || true
if [ -n "$REV" ]; then
    REV=$(git -C "$HERE" rev-parse --verify "$REV^{commit}"); D=$(mktemp -d)/run; trap 'rm -rf "${D:?}"' EXIT
    git clone -q --shared "$HERE" "$D"; (cd "$HERE" && git diff --binary HEAD) | (cd "$D" && git apply --allow-empty)
    cd "$D"; git rm -rq --cached core/body core/traits; rm -rf core/body core/traits; git -C "$HERE" archive "$REV" core/body core/traits | tar x; git add -A
    (cd core && cargo metadata --offline --format-version 1 > /dev/null)
else cd "$HERE"; fi
"$Q" test --background --as "${Q_AGENT:-core-run}" --build iter --cores 8 --limit 60m --name core-programs --tail 60 -- "python3 trial/all.py $*"
