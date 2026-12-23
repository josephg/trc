# tools/host.sh : the Linux machine for checks and timings; sourced by leaf.sh, upstream_leaf.sh and check.sh (whose names are older than this file). DERUST_HOST=NAME takes another one.
# Everything there is under ~/src/derust (on simbox a link to /scratch/src, the fast disk). It has 8 cores, two threads each, so that anything else at work spoils a timing. Hence, on that machine:
#   ~/src/derust/quiet CMD..   runs CMD alone: timings. It waits for what is running, and nothing new starts while it waits.
#   ~/src/derust/busy CMD..    runs CMD together with two others at most: builds, tests, fuzzers. Not for hours at once: a timing has to wait until it is done, so go in portions of some minutes.
# Do not call one from within the other.
# target/tmp and target/upstream/tmp there are links to /tmp/derust, in memory (16 GB for all): the disk is no part of any timing. Clean up after yourself; a restart empties it. ~/.cache/wasmtime is a link to /tmp/derust-wasmtime: the home is on a USB stick, and wasm tests waited for it until their time was up.
host=${DERUST_HOST:-simbox}
put_locks() { ssh "$host" 'mkdir -p ~/src/derust/target /tmp/derust /tmp/derust-wasmtime && cd ~/src/derust && { [ -x quiet ] && grep -qs busy. busy || {
for k in quiet busy; do { echo "#!/bin/bash"; echo "# see tools/host.sh"; echo "d=\$HOME/src/derust/target"
[ $k = quiet ] || echo "while :; do for i in 1 2 3; do exec 7>> \$d/busy.\$i; flock -n 7 && break 2; done; sleep 1; done"
echo "exec 8>> \$d/gate.lock; flock 8; exec 9>> \$d/machine.lock; flock $([ $k = quiet ] || echo -s) 9; exec 8>&-; \"\$@\" 7>&- 9>&-"; } > $k.$$; chmod +x $k.$$; mv $k.$$ $k; done; }; }'; }
