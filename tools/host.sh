# tools/host.sh : the Linux machine for checks and timings; sourced by leaf.sh, upstream_leaf.sh and check.sh (whose names are older than this file). DERUST_HOST=NAME takes another one.
# Everything there is under ~/src/derust (on simbox a link to /scratch/src, the fast disk). It has 8 cores, two threads each, so that anything else at work spoils a timing. Hence, on that machine:
#   ~/src/derust/quiet CMD..   runs CMD alone: timings. It waits for what is running, and nothing new starts while it waits.
#   ~/src/derust/busy CMD..    runs CMD beside others as long as there are cores for all: builds, tests, fuzzers. CORES=N busy CMD: how many it uses, else that is guessed (tools/turn.py); it gets no more. Not for hours at once: a timing has to wait until it is done, so go in portions of some minutes. At most 40 % of the memory.
# Do not call one from within the other. First come, first served, both kinds in one line (target/queue there).
# target/tmp and target/upstream/tmp on simbox are links to /tmp/derust, in memory (16 GB for all): the disk is no part of any timing. On leaf they are folders on the disk, which no restart empties. Clean up after yourself; tools/tidy.py shows what is left. On simbox ~/.cache/wasmtime is a link to /tmp/derust-wasmtime: the home is on a USB stick, and wasm tests waited for it until their time was up.
# One machine for tests and fuzzers, which may be loaded beyond its cores, the other for timings and profiles alone (tools/leaf.sh, tools/creep.py). DERUST_HOST=NAME: that one for either.
# fuzzall.sh and upstream_leaf.sh ask tools/anywhere.py, like quick.py.
if [ -n "$DERUST_HOST" ]; then host=$DERUST_HOST; else case $0 in *fuzzall.sh) host=$(python3 tools/anywhere.py --fill);; *upstream_leaf.sh) host=$(python3 tools/anywhere.py);; *) host=leaf;; esac; fi
put_locks() { ssh "$host" 'mkdir -p ~/src/derust/target/queue /tmp/derust /tmp/derust-wasmtime && cd ~/src/derust && { t=$(mktemp turn.XXXXXX); cat > $t; chmod 755 $t
for k in quiet busy; do grep -qs DERUST_CACHE $k && grep -qs TURN_WEIGHT $k || { cp -p $t $k.$$ && mv $k.$$ $k; }; done; rm -f $t; }' < "$(git rev-parse --show-toplevel)/tools/turn.py"; }
