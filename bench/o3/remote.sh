#!/bin/bash
# remote.sh [HOST] : builds this tree quickly (no link-time optimisation) on simbox or leaf; prints where the compiler is
set -e; cd "$(dirname "$0")/../.."
host=${1:-${O3_HOST:-simbox}}
case $host in simbox) at=/scratch/o3;; *) at=src/derust/target/o3;; esac
ssh $host "mkdir -p $at/wt $at/tmp"
rsync -a --delete --exclude target --exclude .git bench tools core tests docs .cargo $host:$at/wt/
ssh $host "cd $at && at=\$PWD && cd wt/core && export CARGO_TARGET_DIR=\$at/target TMPDIR=\$at/tmp CARGO_INCREMENTAL=1 && ~/src/derust/busy cargo build -q --release --config profile.release.lto=false --config profile.release.codegen-units=64 --config profile.release.opt-level=1 2>&1 | grep -E '^error' -A9 | head -60; exit \${PIPESTATUS[0]}"
