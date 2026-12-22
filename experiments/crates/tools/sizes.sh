cd "$1"; B=$2
S=$(rustc --print sysroot)/lib/rustlib/src/rust/library
cfgf(){ sed 's/^/--cfg /' cfg.$1 | tr '\n' ' '; echo ' --cfg feature=backtrace --cfg feature=panic-unwind'; }
T="aarch64-apple-darwin x86_64-unknown-linux-gnu wasm32-unknown-unknown"; rm -f s.* e.* n.*
echo "== source"; for t in $T; do $B toks s.$t $S/core/src/lib.rs $S/alloc/src/lib.rs $S/std/src/lib.rs $(cfgf $t); done
cat s.*.files | sort -u | awk '{n++; t+=$2; if ($1 ~ /core_arch|stdarch/) a+=$2} END {print "union", n, "files", t, "tokens, of these arch", a}'
for t in $T; do awk -v t=$t '{n+=$2; if ($1 ~ /core_arch|stdarch/) a+=$2} END {print t, n, "arch", a}' s.$t.files; done
sort s.*.files | uniq -c | awk '{n[$1]++; if ($2 ~ /core_arch|stdarch/) a[$1]+=$3; else o[$1]+=$3} END {for (i in n) print "files in", i, "targets:", n[i], "tokens arch", a[i]+0, "other", o[i]+0}'
echo "== expanded"; for t in $T; do $B toks e.$t.core core.$t.rs; $B toks n.$t.core noarch.$t.rs; done; for t in aarch64-apple-darwin wasm32-unknown-unknown; do $B toks n.$t.alloc alloc.$t.rs;  $B toks n.$t.std std.$t.rs; done
echo "== compressed"
c(){ printf "%-44s raw %9d lz4 %9d zstd3 %9d zstd19 %9d xz %9d\n" "$1" $(wc -c < $2) $(lz4 -c -9 $2 2>/dev/null| wc -c) $(zstd -3 -c $2 | wc -c) $(zstd -19 --long -c $2 | wc -c) $(xz -9e -c $2 | wc -c); }
t=aarch64-apple-darwin; w=wasm32-unknown-unknown
cat s.$t.tok > a; c "source tokens mac" a
cat n.$t.core.tok n.$t.alloc.tok n.$t.std.tok > a; c "expanded tokens mac without arch" a
cat e.$t.core.tok n.$t.alloc.tok n.$t.std.tok > a; c "expanded tokens mac with arch" a
cat n.$t.core.tok n.$t.alloc.tok n.$t.std.tok n.$w.core.tok n.$w.alloc.tok n.$w.std.tok > a; c "expanded mac + wasm, without arch" a
c "big.img (whole image, generated input)" ../img/libbig.img
