cd ~/src/derust/target/zig-targets || exit 1
sed -e 's/bench.lock/build.lock/; s/taskset -c 0-7 timeout 100/taskset -c 8-15,24-31 timeout 60/; s/for k in 1 2 3/for k in 1 2/' run.sh > run2.sh
R="bash run2.sh"; SH="-fno-llvm -fno-lld -ODebug"
$R gnu217 puts.zig -target x86_64-linux-gnu.2.17 -lc
$R musl puts.zig -target x86_64-linux-musl -lc
$R macputs puts.zig -target aarch64-macos -lc
$R macputs-self puts.zig -target aarch64-macos -lc $SH
$R wasiputs puts_wasi.zig -target wasm32-wasi -lc
$R x64-llvm work.zig -target x86_64-linux-musl -fllvm
$R wasi-llvm work.zig -target wasm32-wasi -fllvm
$R mac-llvm work.zig -target aarch64-macos -fllvm
$R a64-self work.zig -target aarch64-linux-musl $SH
$R macx64-self work.zig -target x86_64-macos $SH
$R win-self work.zig -target x86_64-windows $SH
echo ALLDONE
