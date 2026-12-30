#!/bin/bash
# tools/land.sh BRANCH "TEXT" [OPTIONS OF `q test`] : merges BRANCH into main, if the merge passes `tools/check.py --landing` on a machine of the queue, and pushes main.
# TEXT is the message of the merge. A branch that must not change what the compiler makes: --build OLD=main:iter.
# Else a branch that changes core/ also meets rustc's tests (tools/against.py), and none may get worse, unless one of its commits says why: a line `Worse tests: REASON`.
# Nothing changes here before all has passed; if it fails, mend the branch and call this again.
set -euo pipefail

# A function, as bash reads a script while it runs: this file may change meanwhile, by the landing itself.
land() {
[ $# -ge 2 ] || { sed -n 2,5p "$0"; exit 2; }
root=$(dirname "$(git -C "$(dirname "$0")" rev-parse --path-format=absolute --git-common-dir)"); cd "$root"
branch=$(git rev-parse --verify "$1^{commit}") main=$(git rev-parse main)
[ "$(git branch --show-current)" = main ] || { echo "land.sh: $root does not have main checked out"; exit 1; }
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "land.sh: $root has changes"; exit 1; }
python3 tools/idiom.py --new "$(git merge-base main "$branch")" "$branch"
tree=$(git merge-tree --write-tree --name-only main "$branch") || { echo "$tree"; echo "land.sh: conflicts: merge main into $1 first"; exit 1; }
merge=$(git commit-tree "$tree" -p "$main" -p "$branch" -m "$2")
work=$(mktemp -d); trap 'cd "$root"; git worktree remove --force "$work"' EXIT
git worktree add --quiet --detach "$work" "$merge"
cd "$work"; q() { "$(dirname "$root")/queue/bin/q" test --first --as "landing $1" --build iter "${@:2}"; }
rustc=
if [[ " ${*:3}" != *" OLD="* ]] && ! git diff --quiet "$main" "$merge" -- core; then
  q "$1" --name "landing, rustc's tests" --build "THEIRS=$main:iter" --cores 8 --limit 20m --tail 60 -- tools/against.py & rustc=$!
fi
q "$1" --name landing --build ASSERTS=asserts --cores 12 --limit 40m "${@:3}" --data bodies,traits -- python3 tools/check.py --landing || { echo "land.sh: check.py has failed"; [ -z "$rustc" ] || wait "$rustc" || true; exit 1; }
if [ -n "$rustc" ]; then
  code=0; wait "$rustc" || code=$?
  why=$(git log --format=%B "$main..$branch" | grep '^Worse tests: ' || true)
  [ $code = 0 ] || { [ $code = 3 ] && [ -n "$why" ] && echo "allowed: $why"; } || { echo "land.sh: rustc's tests: against.py ended with $code"; exit 1; }
fi
cd "$root"
[ "$(git rev-parse main)" = "$main" ] || { echo "land.sh: main has moved meanwhile: call this again"; exit 1; }
git merge --quiet --ff-only "$merge"
git push origin main
echo "landed: $(git log -1 --format='%h %s')"
python3 tools/scoreboard.py "$merge" || echo "land.sh: it has landed, but the scoreboard is not measured: tools/scoreboard.py $merge"
}

land "$@"; exit
