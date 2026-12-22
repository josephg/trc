cd ~/src/derust/target/bn; D=src/core/target/release/derust; B=~/src/derust/target/bench; O=/dev/shm/bn.out
exec 9>~/src/derust/target/bench.lock; flock 9
echo "commit $(git -C src rev-parse --short HEAD)"; uptime
for i in 1 2 3; do taskset -c 4 $D $B/m1.rs -o $O -j 1 --time 2>&1 | cut -c1-260; done
P="taskset -c 4 perf stat -r 7 -x, "
for f in k100 m1; do echo "== $f"
for e in instructions:u,cycles:u,branches:u,branch-misses:u instructions:k,cycles:k,page-faults ex_ret_brn_ind_misp:u,ex_ret_brn_tkn:u,ic_tag_hit_miss.instruction_cache_miss:u,ic_cache_fill_l2:u,ic_cache_fill_sys:u ls_dmnd_fills_from_sys.all:u,ls_dmnd_fills_from_sys.local_l2:u,ls_dmnd_fills_from_sys.local_ccx:u,ls_dmnd_fills_from_sys.dram_io_near:u L1-dcache-loads:u,L1-dcache-load-misses:u,dTLB-load-misses:u,iTLB-load-misses:u; do $P -e $e $D $B/$f.rs -o $O -j 1 2>&1 | awk -F, '{print $3,$1,$4,$6"%"}'; done; done
echo "== topdown m1"; taskset -c 4 perf stat -r 5 -M PipelineL2 $D $B/m1.rs -o $O -j 1 2>&1 | grep -v "^$"
