# tools/host.sh : the Linux machine for checks and timings; sourced by leaf.sh, upstream_leaf.sh and check.sh (whose names are older than this file). DERUST_HOST=NAME takes another one.
# Everything there is under ~/src/derust (on simbox a link to /scratch/src, the fast disk). It has 8 cores, two threads each, so that anything else at work spoils a timing. Hence, on that machine:
#   ~/src/derust/quiet CMD..   runs CMD alone: timings. It waits for what is running, and nothing new starts while it waits.
#   ~/src/derust/busy CMD..    runs CMD together with others: builds, tests, fuzzers. Not for hours at once: a timing has to wait until it is done, so go in portions of some minutes.
# Do not call one from within the other.
# target/tmp and target/upstream/tmp there are links to /tmp/derust, in memory (16 GB for all): the disk is no part of any timing. Clean up after yourself; a restart empties it.
host=${DERUST_HOST:-simbox}
put_locks() { ssh "$host" 'mkdir -p ~/src/derust/target /tmp/derust && cd ~/src/derust && { [ -x quiet ] && [ -x busy ] || {
for k in quiet busy; do s=$([ $k = busy ] && echo -s); printf "%s\n" "#!/bin/bash" "# see tools/host.sh" "d=\$HOME/src/derust/target; exec 8>> \$d/gate.lock; flock 8; exec 9>> \$d/machine.lock; flock $s 9; exec 8>&-; \"\$@\" 9>&-" > $k.new; chmod +x $k.new; mv $k.new $k; done; }; }'; }
