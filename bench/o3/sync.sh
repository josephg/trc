#!/bin/bash
# sync.sh : brings this tree to the machine for timings, into /scratch/o3/wt
cd "$(dirname "$0")/../.." && exec rsync -a --delete --exclude target --exclude .git bench tools core simbox:/scratch/o3/wt/
