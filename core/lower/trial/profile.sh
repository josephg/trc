#!/bin/bash
# TRIAL 0h, on leaf: where the pass spends its instructions, by our own functions. profile.sh CRATE [EVENT]
cd "$(dirname "$0")/../.." || exit 1
export RUSTFLAGS="-Ctarget-cpu=znver3 -Awarnings"
cargo build --release -q -p derust-lower-bench --target-dir target/lower || exit 1
B=target/lower/release/derust-lower-bench; T=$(mktemp -d); E=${2:-instructions:u}
$B /scratch/derust/joined/out $1 count 1 1 2>&1 | tail -3
perf record -q -e $E -c 100003 -o $T/p $B /scratch/derust/joined/out $1 count 1 120 2>/dev/null
echo "== by function as compiled"; perf report -i $T/p --stdio --no-inline -s sym 2>/dev/null | grep -v "^#" | grep . | head -${N:-30}
if [ -n "$HOT" ]; then perf annotate -i $T/p --stdio -l --no-source -s "$(perf report -i $T/p --stdio --no-inline -s sym 2>/dev/null | grep -oE "_R\S*$HOT\S*" | head -1)" 2>/dev/null | grep -E "^ +[0-9]+\.[0-9]+" | sort -rn | head -40; fi
echo "== by line"; perf script -i $T/p -F ip --no-inline 2>/dev/null | awk '{print $1}' > $T/ips
python3 - $T/ips $B <<'P'
import collections, subprocess, sys, re
c = collections.Counter(open(sys.argv[1]).read().split()); n = sum(c.values())
# position independent: the offset of the mapping is left out by comparing with symbols of nm
base = None
import os
maps = subprocess.run(["perf", "script", "-i", os.path.dirname(sys.argv[1]) + "/p", "--show-mmap-events"], capture_output=True, text=True).stdout
m = re.search(r"\[0x(\w+)\(0x(\w+)\) @ (?:0x)?(\w+) .*r-xp \S*derust-lower-bench", maps); start, size, off = (int(x, 16) for x in m.groups())
heads = [(int(a, 16), int(b, 16)) for a, b in re.findall(r"LOAD\s+0x(\w+)\s+0x(\w+)", subprocess.run(["readelf", "-lW", sys.argv[2]], capture_output=True, text=True).stdout)]
def there(ip): o = ip - start + off; f, v = max((h for h in heads if h[0] <= o), default=(0, 0)); return o - f + v
ips = [ip for ip in c if start <= int(ip, 16) < start + size]
out = subprocess.run(["addr2line", "-aifC", "-e", sys.argv[2]], input="\n".join(hex(there(int(ip, 16))) for ip in ips), capture_output=True, text=True).stdout.split("\n")
fn, line, i, at = collections.Counter(), collections.Counter(), 0, None
frames, all = [], []
for l in out + ["0xend"]:
    if l.startswith("0x"):
        if frames: all.append(frames)
        frames = []
    else: frames.append(l)
for ip, f in zip(ips, all):
    pairs = list(zip(f[::2], f[1::2])); own = next(((a, b) for a, b in pairs if "/lower/src/" in b), None) or next(((a, b) for a, b in pairs if "layouts.rs" in b), pairs[0])
    name = re.sub(r"<[^<>]*>", "", re.sub(r"<[^<>]*>", "", own[0])).split("::")[-1]
    file = own[1].rsplit("/", 1)[-1].split(" ")[0]
    fn[file.split(":")[0] + " " + name] += c[ip]; line[file] += c[ip]
print("own fns:"); [print(f"  {100 * k / n:5.1f} {x}") for x, k in fn.most_common(45)]
print("lines:"); [print(f"  {100 * k / n:5.1f} {x}") for x, k in line.most_common(40)]
P
rm -r $T
