#!/bin/bash
# tools/land.sh BRANCH "TEXT" [OPTIONS OF `q test`] : merges BRANCH into main, if the merge passes `tools/check.py --landing` on a machine of the queue, and pushes main.
# TEXT is the message of the merge. A branch that must not change what the compiler makes: --build OLD=main:iter. Nothing changes here before all has passed; if it fails, mend the branch and call this again.
set -euo pipefail
[ $# -ge 2 ] || { sed -n 2,3p "$0"; exit 2; }
root=$(dirname "$(git -C "$(dirname "$0")" rev-parse --path-format=absolute --git-common-dir)"); cd "$root"
branch=$(git rev-parse --verify "$1^{commit}") main=$(git rev-parse main)
[ "$(git branch --show-current)" = main ] || { echo "land.sh: $root does not have main checked out"; exit 1; }
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "land.sh: $root has changes"; exit 1; }
python3 tools/idiom.py --new "$(git merge-base main "$branch")" "$branch"
tree=$(git merge-tree --write-tree --name-only main "$branch") || { echo "$tree"; echo "land.sh: conflicts: merge main into $1 first"; exit 1; }
merge=$(git commit-tree "$tree" -p "$main" -p "$branch" -m "$2")
work=$(mktemp -d); trap 'git worktree remove --force "$work"' EXIT
git worktree add --quiet --detach "$work" "$merge"
(cd "$work" && "$root/../queue/bin/q" test --first --as "landing $1" --name landing --build iter "${@:3}" -- python3 tools/check.py --landing)
[ "$(git rev-parse main)" = "$main" ] || { echo "land.sh: main has moved meanwhile: call this again"; exit 1; }
git merge --quiet --ff-only "$merge"
git push origin main
echo "landed: $(git log -1 --format='%h %s')"
