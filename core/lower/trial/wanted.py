"""TRIAL 0h: which share of the bodies that are read is ever asked for as instructions. On leaf: wanted.py COMPILER"""
import collections, os, re, shutil, subprocess, sys
compiler = os.path.abspath(sys.argv[1]); root = os.path.abspath(os.path.dirname(__file__) + "/../../.."); demo = "/scratch/derust/build-demo"
work = f"/dev/shm/derust-wanted-{os.getpid()}"; os.makedirs(work)
def run(name, words, source, home, own):
    shutil.copytree(source, f"{work}/{name}/s", symlinks=True, ignore=shutil.ignore_patterns("target", ".git"))
    out = f"{work}/{name}/lines"
    e = dict(os.environ, CARGO_NET_OFFLINE="true", CARGO_TARGET_DIR=f"{work}/{name}/t", RUSTFLAGS="", DERUST_KEEP="0", DERUST_WANTED=out, CARGO_TERM_COLOR="never")
    e.pop("DERUST_STRICT", None)
    if home: e["CARGO_HOME"] = home
    if words[0] == "cargo": e["RUSTC"] = compiler
    done = subprocess.run([*words, "--locked", "-j8"], cwd=f"{work}/{name}/s", env=e, capture_output=True, text=True, errors="replace")
    if done.returncode or not os.path.exists(out): print(name, "FAILED", done.returncode, done.stderr[-1500:]); return
    s = collections.Counter(); lines = open(out).read().splitlines(); bins = [0, collections.Counter()]
    for l in lines:
        for k, n, t in re.findall(r" (\w:[\w+]+)=(\d+)/(\d+)", l): s[k] += int(n); s[k + "/t"] += int(t)
    print(f"== {name}: {len(lines)} processes")
    for w, what in ("o", "own crates"), ("d", "of crates below"), ("s", "std"):
        r, rt = s[w + ":read"], s[w + ":read/t"]
        if r: print(f"  {what:16} read {r:6} ({rt:8} tokens) | " + " | ".join(f"{k} {s[w + ':' + k]:6} {100 * s[w + ':' + k] / r:4.0f} % ({100 * s[w + ':' + k + '/t'] / rt:3.0f} % of tokens)" for k in ("code", "inline", "const", "mention", "read+wanted")))
    shutil.rmtree(f"{work}/{name}"); sys.stdout.flush()
try:
    big, home = f"{root}/tests/bigtree", None
    run("bigtree, cargo build", ["cargo", "build"], big, None, 0); run("bigtree, cargo check", ["cargo", "check"], big, None, 0)
    run("bigtree, derust build", [compiler, "build"], big, None, 0)
    for p in "ripgrep", "ratatui":
        for w in (["cargo", "build"], ["cargo", "check"], [compiler, "build"], [compiler, "check"]): run(f"{p}, {'cargo' if w[0] == 'cargo' else 'derust'} {w[1]}", w, f"{demo}/{p}", f"{demo}/cargo-home", 0)
finally: shutil.rmtree(work, ignore_errors=True)
