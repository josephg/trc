#!/usr/bin/env python3
"""hashes.py COMPILER [-j LIST] [-t TARGET] [-O] FILES.. : for each target one hash over what COMPILER makes of all FILES (or directories with a main.rs). The output must be the same for every -j, and
the hash on every host. tests/run_libc, run_linux and run_freebsd are not for wasm. Fails if a file is missing or rejected, or if the compiler crashes or hangs."""
import hashlib, os, re, resource, subprocess, sys, tempfile, shlex
from concurrent.futures import ThreadPoolExecutor
os.environ['RUSTC_BOOTSTRAP'] = '1'  # some of our tests need a feature
resource.setrlimit(resource.RLIMIT_CPU, (20, resource.getrlimit(resource.RLIMIT_CPU)[1])) # for the children, which inherit it
cc, *files = sys.argv[1:]; js = '1,2,5,8'
if files and files[0] == '-j': js, files = files[1], files[2:]
ts = ['aarch64-apple-darwin', 'x86_64-unknown-linux-gnu', 'wasm32-wasip1', 'wasm32-unknown-unknown', 'x86_64-unknown-freebsd']
if files and files[0] == '-t': ts, files = [files[1]], files[2:]
opt = files[:1] == ['-O']; files = files[opt:]
if not files: sys.exit('hashes: no files')
files = [f.rstrip('/') + '/main.rs' if os.path.isdir(f) else f for f in files]
T, bad, js, files = ts, [], js.split(','), sorted(files)
with tempfile.TemporaryDirectory() as d:
    def flags(f):
        text = open(f, errors='replace').read(); l = text.partition('\n')[0]
        edition = re.search(r'(?m)^// edition: (\d+)', text)
        return (['--edition', edition[1]] if edition else []) + (shlex.split(l[10:]) if l.startswith('// flags: ') else [])
    fl = {f: ['-O'] * opt + ['-C', 'debug-assertions=on'] * (opt and '/bench/' in f) + flags(f) for f in files} # n100 uses fns that are there only with debug assertions
    def one(x):
        n, (t, f, j) = x; o = f'{d}/{n}'
        nobodys = [] if is_at_home(f, t) else ['-C', 'link-arg=' + ('--allow-undefined' if 'wasm' in t else '-Wl,-undefined,dynamic_lookup' if 'apple' in t else '-Wl,--unresolved-symbols=ignore-all')]
        try: r = subprocess.run([cc, *fl[f], *nobodys, '--target', t, '-j', j, f, '-o', o], capture_output=True, text=True, timeout=20); e = r.stderr if r.returncode else ''
        except subprocess.TimeoutExpired: r, e = None, 'hangs'
        if e or r.returncode: bad.append(f'{f} for {t} with -j {j}: {e[:300] or r.returncode}'); return ''
        h = hashlib.sha256(open(o, 'rb').read()).hexdigest(); os.unlink(o); return h
    # Has the system of `t` all that `f` declares? Else what it lacks may be missing, as nobody runs these: most tests print with `putchar`, which is nowhere in wasm without WASI.
    def is_at_home(f, t):
        own = re.search('run_(linux|freebsd)', f)
        return t != 'wasm32-unknown-unknown' and (not own or own[1] in t)
    # The assembly in run_linux is for the machine that these run on.
    def is_for(f, t):
        if 'wasm' in t: return not re.search('run_(libc|linux|freebsd)', f)
        return t.startswith('x86_64') or not ('run_linux' in f and 'asm!(' in open(f, errors='replace').read())
    jobs = [(t, f, j) for t in T for f in files if is_for(f, t) for j in js]
    with ThreadPoolExecutor(int(os.environ.get('JOBS', 4))) as ex: h = dict(zip(jobs, ex.map(one, enumerate(jobs))))
for t in T:
    fs = [f for f in files if (t, f, js[0]) in h]
    bad += [f'{f} for {t}: depends on -j' for f in fs if len({h[t, f, j] for j in js}) != 1]
    print('hash -O' if opt else 'hash', t, hashlib.sha256(''.join(f'{f} {h[t, f, js[0]]}\n' for f in fs).encode()).hexdigest()[:16], 'of', len(fs), 'files, -j', ','.join(js))
for b in bad[:8]: print('BAD', b)
sys.exit(bool(bad))
