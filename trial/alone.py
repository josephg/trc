#!/usr/bin/env python3
"""Which bodies are checked outside of their group, or twice: alone.py CRATE.. on leaf, with $DERUST."""
import collections, os, re, sys, tempfile, subprocess
H = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, H); import real
t = tempfile.mkdtemp(prefix="alone")
for n in sys.argv[1:]:
    c = real.Crate(t, n); print(c.expand() or "", end=""); c.compile("old"); s = c.compile("core", plain=True, core={"CORE_WHO": "1"})[2]
    ahead = re.findall(r"^SLICE ahead (\S+) (\d+)", s, re.M); alone = re.findall(r"^SLICE alone (\S+) (\d+)", s, re.M); both = set(ahead) & set(alone); m = collections.Counter(alone)
    for b in re.findall(r"^SLICE alone .*\n((?:.*\n){90})", s, re.M)[:2]: print("  ", " < ".join(x[-60:] for x in [y for y in re.findall(r"^ +\d+: (.*)", b, re.M) if "derust" in y][1:16]))
    [print("  ", x) for x in re.findall(r"^SLICE broke off (.*)", s, re.M)[:12]]
    print(f"{n}: {len(ahead)} in groups, {len(alone)} alone, {len(both)} both; most often alone {m.most_common(8)}")
subprocess.run(["rm", "-rf", t])
