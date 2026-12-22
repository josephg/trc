#!/usr/bin/env python3
"""realcrates.py COMPILER [NAME..] [-v] [--update] [--imports [N]] [-j JOBS] : crates of the local cargo registry as libraries, without cargo.

tests/realcrates.txt lists those that rustc compiles alone: no other crates, no build script's output, and without the features `std` and `alloc`; name, version,
and whether derust compiles it. No text of a crate is kept in the repository. Crates that the registry no longer has are skipped and counted.
  -v         the first error of each that fails, else only a summary of the errors and what is better or worse than the list
  --update   writes the results into the list
  --list     with rustc as COMPILER: makes the list anew from the newest version of each crate in the registry; what derust can do is kept
  --imports  which names of core, alloc and std the crates import that derust does not have, by the number of crates. From the text of the files that
             rustc reads, so what a `cfg` leaves out (tests, the feature `std`) counts too
"""
import collections, glob, os, re, resource, shutil, subprocess, sys, tempfile, tomllib
from concurrent.futures import ThreadPoolExecutor
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIST = os.path.join(ROOT, 'tests/realcrates.txt')
HEAD = '# Real crates that rustc compiles alone, and whether derust does: see tools/realcrates.py.\n'
REG = glob.glob(os.path.join(os.environ.get('CARGO_HOME', os.path.expanduser('~/.cargo')), 'registry/src/*'))

def where(crate):
    return next((d for r in REG for d in [os.path.join(r, crate)] if os.path.exists(d + '/Cargo.toml')), None)

def setup(d):
    """How cargo would compile the crate in `d`: options, root, environment; or None if it cannot stand alone."""
    try: t = tomllib.load(open(d + '/Cargo.toml', 'rb'))
    except (OSError, tomllib.TOMLDecodeError): return None
    lib = t.get('lib', {}); p = t.get('package', {})
    root = os.path.join(d, lib.get('path', 'src/lib.rs'))
    if lib.get('proc-macro') or not os.path.exists(root): return None
    if any(not (isinstance(v, dict) and v.get('optional')) for v in t.get('dependencies', {}).values()): return None
    feats, on, todo = t.get('features', {}), set(), ['default']
    while todo:
        x = todo.pop()
        if x in on or x in ('std', 'alloc', 'use_std') or '/' in x or ':' in x: continue
        on.add(x); todo += feats.get(x, [])
    if 'default' not in feats: on.discard('default')
    name = lib.get('name', p['name']).replace('-', '_')
    # The registry's Cargo.toml has the numbers written out.
    v = str(p['version']); n = re.match(r'(\d+)\.(\d+)\.(\d+)(?:-([^+]*))?', v)
    env = dict(CARGO_PKG_NAME=p['name'], CARGO_PKG_VERSION=v, CARGO_PKG_VERSION_MAJOR=n[1], CARGO_PKG_VERSION_MINOR=n[2], CARGO_PKG_VERSION_PATCH=n[3], CARGO_PKG_VERSION_PRE=n[4] or '', CARGO_MANIFEST_DIR=d, CARGO_CRATE_NAME=name)
    o = ['--edition', str(p.get('edition', '2015')), '--crate-type', 'lib', '--crate-name', name]
    for x in sorted(on): o += ['--cfg', f'feature="{x}"']
    return o, root, env

def limits(): resource.setrlimit(resource.RLIMIT_CPU, (20, 20))
def run(cc, d, tmp, more=()):
    """None if it compiles, else the first error and where it is."""
    s = setup(d)
    if not s: return 'cannot stand alone', ''
    o, root, env = s
    out = os.path.join(tmp, os.path.basename(d) + '.rlib')
    try: r = subprocess.run([cc, *o, *more, root, '-o', out], capture_output=True, text=True, errors='replace', timeout=60, env={**os.environ, **env}, cwd=tmp, preexec_fn=limits)
    except subprocess.TimeoutExpired: return 'more than 60 s', ''
    if os.path.exists(out): os.remove(out)
    if r.returncode == 0: return None
    l = [x for x in r.stderr.splitlines() if x.strip()]
    e = next((x for x in l if x.startswith('error')), None) or next((x for x in l if 'panicked at' in x), None) or f'exit {r.returncode}'
    w = next((x for x in l if '--> ' in x), '')
    return e[:200], w.split('--> ')[-1].replace(os.path.dirname(d) + '/', '')

def strip(s):
    """Without comments; strings stay, which a `use` does not have."""
    return re.sub(r'//[^\n]*|/\*.*?\*/', ' ', s, flags=re.S)
def tree(s, pre=()):
    """The paths in the text of a use tree."""
    s = s.strip()
    m = re.fullmatch(r'((?:(?:r#)?\w+\s*::\s*)*)\{(.*)\}', s, re.S)
    if m:
        head = pre + tuple(re.findall(r'\w+', m[1])); d, last = 0, 0
        for i, c in enumerate(m[2] + ','):
            d += (c == '{') - (c == '}')
            if c == ',' and d == 0:
                if m[2][last:i].strip(): yield from tree(m[2][last:i], head)
                last = i + 1
        return
    p = re.findall(r'\w+|\*', re.sub(r'\s+as\s+\w+$', '', s))
    if p: yield pre + tuple(p[:-1] if p[-1] == 'self' else p)
def imports(crates, cc, tmp, jobs, top):
    users = collections.defaultdict(set)
    def files(c):
        d = where(c); s = setup(d)
        f = os.path.join(tmp, c + '.d')
        subprocess.run(['rustc', *s[0], '--emit=dep-info', s[1], '-o', f], capture_output=True, env={**os.environ, **s[2]}, cwd=tmp, timeout=60)
        try: l = re.findall(r'^(\S+\.rs):$', open(f).read(), re.M)
        except OSError: l = [s[1]]
        return c, l
    with ThreadPoolExecutor(jobs) as ex:
        for c, l in ex.map(files, crates):
            for f in l:
                try: t = strip(open(f, errors='replace').read())
                except OSError: continue
                for m in re.finditer(r'\buse\s+(?:::)?((?:core|std|alloc)\b[^;]*);', t):
                    for p in tree(m[1]):
                        if len(p) > 1 and p[-1] != '*': users[p[1:]].add(c)
    # `core`, `alloc` and `std` are one here, so the name counts and not the crate it is taken from.
    def has(p):
        f = os.path.join(tmp, 'i_' + '_'.join(p) + '.rs')
        open(f, 'w').write(f'#![allow(unused_imports)]\nuse std::{"::".join(p)};\nfn main() {{}}\n')
        r = subprocess.run([cc, f, '-o', f[:-3]], capture_output=True, timeout=20, preexec_fn=limits)
        for x in (f, f[:-3]):
            if os.path.exists(x): os.remove(x)
        return p, r.returncode == 0
    with ThreadPoolExecutor(jobs) as ex: miss = [p for p, ok in ex.map(has, users) if not ok]
    miss.sort(key=lambda p: (-len(users[p]), p))
    print(f'{len(users)} names imported from the library by {len(set().union(*users.values()))} crates, {len(miss)} of them missing:')
    for p in miss[:top]: print(f'{len(users[p]):4}  {"::".join(p)}')

def main():
    a = sys.argv[1:]
    def flag(x):
        if x in a: a.remove(x); return True
        return False
    verbose, update, new = flag('-v'), flag('--update'), flag('--list')
    jobs, top = 4, None
    if '-j' in a: i = a.index('-j'); jobs = int(a[i + 1]); del a[i:i + 2]
    if '--imports' in a:
        i = a.index('--imports'); top = 100; del a[i]
        if i < len(a) and a[i].isdigit(): top = int(a.pop(i))
    if not a or a[0].startswith('-'): print(__doc__); sys.exit(2)
    cc, names = a[0] if a[0] == 'rustc' else os.path.abspath(a[0]), a[1:]
    old = {}
    if os.path.exists(LIST): old = {(n, v): s for n, v, s in (x.split() for x in open(LIST) if x.strip() and x[0] != '#')}
    tmp = tempfile.mkdtemp(prefix='realcrates')
    try:
        if new:
            best = {}
            for r in REG:
                for d in os.listdir(r):
                    m = re.fullmatch(r'(.+?)-(\d+\.\d+\.\d+.*)', d)
                    if m: best[m[1]] = max(best.get(m[1], ((), '')), (tuple(int(x) for x in re.findall(r'\d+', m[2])[:3]), m[2]))
            l = sorted((n, v[1]) for n, v in best.items())
            more = ['--cap-lints=allow', '--emit=metadata']
            with ThreadPoolExecutor(jobs) as ex: res = list(ex.map(lambda x: run(cc, where(f'{x[0]}-{x[1]}'), tmp, more), l))
            good = [x for x, e in zip(l, res) if e is None]
            open(LIST, 'w').write(HEAD + ''.join(f'{n} {v} {old.get((n, v), "no")}\n' for n, v in good))
            print(f'{len(good)} of {len(l)} crates compile alone'); return
        l = [x for x in sorted(old) if not names or x[0] in names]
        gone = [x for x in l if not where('-'.join(x))]; l = [x for x in l if x not in gone]
        if top is not None: imports(['-'.join(x) for x in l], cc, tmp, jobs, top); return
        with ThreadPoolExecutor(jobs) as ex: res = dict(zip(l, ex.map(lambda x: run(cc, where('-'.join(x)), tmp), l)))
    finally: shutil.rmtree(tmp)
    ok = sum(e is None for e in res.values())
    kinds = collections.Counter(re.sub(r'`[^`]*`', '`_`', e[0]) for e in res.values() if e)
    if verbose:
        for x, e in res.items():
            if e: print(f'{x[0]}: {e[0]}  {e[1]}')
    else:
        for k, n in kinds.most_common(15): print(f'{n:4}  {k}')
    for x, e in res.items():
        if (e is None) != (old[x] == 'ok'): print(('better: ' if e is None else 'WORSE: ') + x[0] + (f'  {e[0]}  {e[1]}' if e else ''))
    print(f'real crates: {ok} of {len(res)} compile' + (f', {len(gone)} are not in the registry any more' if gone else ''))
    if update: open(LIST, 'w').write(HEAD + ''.join(f'{n} {v} {("ok" if res[n, v] is None else "no") if (n, v) in res else s}\n' for (n, v), s in sorted(old.items())))
    sys.exit(any(e and old[x] == 'ok' for x, e in res.items()))
main()
