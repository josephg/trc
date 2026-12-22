cd ~/src/derust/target/zig-targets || exit 1
Z=$HOME/src/derust/target/zig/master/zig; D=$PWD
for d in sema x86_64-linux aarch64-linux wasm core; do
 s=$(date +%s); (cd ../zig/src && env -i HOME=$D/home PATH=/usr/bin:/bin ZIG_GLOBAL_CACHE_DIR=$D/g_dev flock ../../build.lock taskset -c 8-15,24-31 nice timeout 500 $Z build --cache-dir $D/lc_dev --prefix $D/dev_$d -Ddev=$d -Dno-lib -Doptimize=fast -Dstrip -Dversion-string=0.18.0-dev.1936+475c4cee8 > $D/log/dev_$d 2>&1); echo "$d rc=$? $(( $(date +%s)-s ))s $(stat -c %s dev_$d/bin/zig)"; size dev_$d/bin/zig | tail -1; done
echo DEVDONE
