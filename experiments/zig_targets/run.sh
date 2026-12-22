#!/bin/bash
# usage: run.sh name src flags...  ; prints cold/warm ms and size
cd ~/src/derust/target/zig-targets || exit 1
Z=$HOME/src/derust/target/zig/master/zig
n=$1; src=$2; shift 2
mkdir -p lc out log
one(){ rm -rf lc/$n; mkdir -p lc/$n; r=$(flock $PWD/../bench.lock bash -c 's=$(date +%s%N); env -i HOME=$PWD/home ZIG_GLOBAL_CACHE_DIR=$PWD/'$G' ZIG_LOCAL_CACHE_DIR=$PWD/lc/'$n' taskset -c 0-7 timeout 100 "$@"; r=$?; e=$(date +%s%N); echo $r $(( (e-s)/1000000 )) >&3' x $Z build-exe $src "$@" -femit-bin=out/$n 3>&1 >log/$n 2>&1); echo -n " [$r]"; }
echo -n "$n:"
G=g_$n; rm -rf $G; one "$@"; echo -n " gcache=$(du -sk --apparent-size $G | cut -f1)K"
for k in 1 2 3; do one "$@"; done
echo " size=$(stat -c %s out/$n 2>/dev/null)"; case "$r" in 0*) ;; *) head -c 700 log/$n;; esac
