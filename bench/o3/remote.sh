#!/bin/bash
# remote.sh : builds this tree on the machine for timings, quickly (no link-time optimisation), into /scratch/o3/target/quick/derust
set -e; cd "$(dirname "$0")/../.."
bench/o3/sync.sh
rsync -a --delete --exclude target --exclude .git tests docs simbox:/scratch/o3/wt/
rsync -a .cargo simbox:/scratch/o3/wt/
ssh simbox 'cd /scratch/o3/wt/core && export CARGO_TARGET_DIR=/scratch/o3/target TMPDIR=/scratch/o3/tmp CARGO_INCREMENTAL=1 && ~/src/derust/busy cargo build -q --release --config "profile.release.lto=false" --config "profile.release.codegen-units=64" --config "profile.release.opt-level=1" 2>&1 | grep -E "^error" -A9 | head -60; exit ${PIPESTATUS[0]}'
