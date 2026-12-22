cd ~/src/derust/target/bn; D=src/core/target/release/derust; B=~/src/derust/target/bench; O=/dev/shm/bn.out
exec 9>~/src/derust/target/bench.lock; flock 9
for e in cycles:u:200003 instructions:u:500009 ex_ret_brn_misp:u:5003 ic_tag_hit_miss.instruction_cache_miss:u:10007 ls_dmnd_fills_from_sys.all:u:2003 ; do
n=${e%:*}; c=${e##*:}
taskset -c 4 perf record -q -e $n -c $c -o /dev/shm/bn.perf $D $B/m1.rs -o $O -j 1 2>/dev/null >/dev/null
echo "== $n period $c"; perf report -q -i /dev/shm/bn.perf --sort sym -F period,sym -w 14 --stdio 2>/dev/null | grep -v "^$" | sed 's/\[\.\]//'
done; rm -f /dev/shm/bn.perf /dev/shm/bn.out
