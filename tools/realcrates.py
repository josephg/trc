#!/usr/bin/env python3
"""realcrates.py COMPILER [NAME..] [-v] [--update] [--imports [N]] [-j JOBS] : crates of the local cargo registry as libraries, without cargo.

tests/realcrates.txt lists those that rustc compiles alone, without other crates, a build script's output, and the features `std` and `alloc`: name, version,
and whether derust compiles it. No text of a crate is kept in the repository. Crates that the registry no longer has are skipped and counted.
  -v         the first error of each that fails, else only a summary of the errors and what is better or worse than the list
  --update   writes the results into the list
  --list     with rustc as COMPILER: makes the list anew from the newest version of each crate in the registry; what derust can do is kept
  --imports  which names of core, alloc and std the crates import that derust does not have, by the number of crates. From the text of the files that
             rustc reads, so what a `cfg` leaves out (tests, the feature `std`) counts too
  --lacks    the same by areas of the library, also for paths, macros and names of the prelude: what crates need that derust lacks, and how many crates
             have all they name when the areas are added one after the other, always the one that helps most
  --std      with all default features, also `std` and `alloc`: what most programs ask for. Nothing is compared with the list
  --trees [N]  crates that need others, up to N (6) in all, built by cargo with COMPILER for the target; rustc makes build scripts, proc macros and what those
             need. tests/realtrees.txt lists them; with --list and rustc it is made anew. Takes minutes: cargo runs once per tree
  --run      compiling is not enough: runs the examples in the documentation and the files in tests/ of the crates that compile, and compares with rustc.
             Counts only those that rustc compiles and that end well there
"""
import collections, glob, os, re, resource, shutil, subprocess, sys, tempfile, tomllib
from concurrent.futures import ThreadPoolExecutor
os.environ['RUSTUP_AUTO_INSTALL'] = '0' # some crates have a rust-toolchain.toml: rustup would download what it names
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIST = os.path.join(ROOT, 'tests/realcrates.txt')
HEAD = '# Real crates that rustc compiles alone, and whether derust does: see tools/realcrates.py.\n'
REG = glob.glob(os.path.join(os.environ.get('CARGO_HOME', os.path.expanduser('~/.cargo')), 'registry/src/*'))

def where(crate):
    return next((d for r in REG for d in [os.path.join(r, crate)] if os.path.exists(d + '/Cargo.toml')), None)

STD = False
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
        if x in on or x in ('std', 'alloc', 'use_std') and not STD or '/' in x or ':' in x: continue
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

PRELUDE = {**{x: ('vec', x) for x in ('Vec', 'vec!')}, **{x: ('string', x) for x in ('String', 'ToString')}, 'Box': ('boxed', 'Box'), 'ToOwned': ('borrow', 'ToOwned'),
    'format!': ('fmt', 'format!'), 'write!': ('fmt', 'write!'), 'writeln!': ('fmt', 'writeln!'), 'format_args!': ('fmt', 'format_args!'),
    **{x: ('io', x) for x in ('println!', 'print!', 'eprintln!', 'eprint!', 'dbg!')}, 'asm!': ('arch', 'asm!'), 'async': ('async', 'async'), 'thread_local!': ('thread', 'thread_local!')}
def lacks(crates, cc, tmp, jobs, verbose):
    need = collections.defaultdict(set)
    def files(c):
        s = setup(where(c)); f = os.path.join(tmp, c + '.d')
        subprocess.run(['rustc', *s[0], '--emit=dep-info', s[1], '-o', f], capture_output=True, env={**os.environ, **s[2]}, cwd=tmp, timeout=60)
        try: return c, re.findall(r'^(\S+\.rs):$', open(f).read(), re.M)
        except OSError: return c, [s[1]]
    with ThreadPoolExecutor(jobs) as ex: l = list(ex.map(files, crates))
    for c, fs in l:
        for f in fs:
            try: t = open(f, errors='replace').read()
            except OSError: continue
            t = re.sub(r'"(?:[^"\\]|\\.)*"', '""', strip(t))
            # Modules of tests, up to the end of the file.
            t = re.split(r'#\[cfg\(test\)\]\s*(?:pub )?mod \w+ \{', t)[0]
            for m in re.finditer(r'\buse\s+(?:::)?((?:core|std|alloc)\b[^;]*);', t):
                for p in tree(m[1]):
                    if len(p) > 1: need[c].add(p[1:-1] if p[-1] == '*' else p[1:])
            for m in re.finditer(r'\b(?:core|std|alloc)((?:::\w+)+)\b(?!!)', re.sub(r'\buse\s[^;]*;', '', t)):
                p = tuple(m[1][2:].split('::')); i = next((i for i, x in enumerate(p) if x[0].isupper()), len(p) - 1); need[c].add(p[:i + 1])
            for w in re.findall(r'(?<!macro_rules! )(?<![\w:])(?:\w+!|Vec|String|ToString|ToOwned|Box|async)(?=\W)', t):
                if w in PRELUDE: need[c].add(PRELUDE[w])
    for x in need.values(): x.discard(())
    def has(p):
        n = p[-1]
        call = {'write!': 'use std::fmt::Write; fn f(w: &mut dyn Write) -> std::fmt::Result { write!(w, "") }', 'writeln!': 'use std::fmt::Write; fn f(w: &mut dyn Write) -> std::fmt::Result { writeln!(w) }',
                'thread_local!': 'thread_local! { static X: u8 = 1; }', 'asm!': 'use std::arch::asm; fn f() { unsafe { asm!("nop"); } }', 'dbg!': 'fn f() { dbg!(1); }', 'async': 'async fn f() {}'}
        use = '#![allow(unused)]\n' + (call[n] + ' fn main() {}\n' if n in call else f'fn main() {{ {n}(""); }}\n' if n[-1] == '!' else f'use std::{"::".join(p)};\nfn main() {{}}\n')
        def ok(c, k):
            f = os.path.join(tmp, f'l{k}_' + '_'.join(p).replace('!', '') + '.rs'); open(f, 'w').write(use)
            r = subprocess.run([c, '--edition', '2021', f, '-o', f[:-3], *(['--emit=metadata'] if k == 'r' else [])], capture_output=True, timeout=30, preexec_fn=limits)
            return r.returncode == 0
        # Of other systems, unstable, or no name at all: rustc does not have it either.
        return p, ok(cc, 'o') or p[-1][-1] != '!' and not ok('rustc', 'r')
    with ThreadPoolExecutor(jobs) as ex: miss = {p for p, ok in ex.map(has, set().union(*need.values())) if not ok}
    area = lambda p: 'fmt' if p[0] in ('format', 'write') else p[0]
    left = {c: {area(p) for p in need[c] & miss} for c in crates}
    n = collections.Counter(a for x in left.values() for a in x)
    names = collections.defaultdict(collections.Counter)
    for c in crates:
        for p in need[c] & miss: names[area(p)]['::'.join(p[1:]) or p[0]] += 1
    print(f'{len(crates)} crates; {sum(not x for x in left.values())} name nothing that is missing\narea: crates that need it, crates that lack nothing more when it is added after those above')
    have = set()
    while n.keys() - have:
        # The one that completes most crates; then the one that most need.
        a = max(sorted(n.keys() - have), key=lambda a: (sum(bool(x) and x <= have | {a} for x in left.values()), n[a]))
        have.add(a)
        print(f'{a:16} {n[a]:4} {sum(x <= have for x in left.values()):4}  ' + ', '.join(f'{k} {v}' for k, v in names[a].most_common(None if verbose else 8)))

TREES = os.path.join(ROOT, 'tests/realtrees.txt')
WRAP = '''#!/bin/bash
case " $* " in *" --print"*|*" -vV "*|*"--crate-name ___"*) ;; *" --target "*) exec "$DERUST" "$@";; esac
exec rustc "$@"
'''
def trees(cc, tmp, jobs, verbose, new, update, names, most):
    host = re.search(r'host: (\S+)', subprocess.run(['rustc', '-vV'], capture_output=True, text=True).stdout)[1]
    wrap = os.path.join(tmp, 'wrap'); open(wrap, 'w').write(WRAP); os.chmod(wrap, 0o755)
    def project(n, v):
        d = os.path.join(tmp, 'p', f'{n}-{v}'); os.makedirs(d + '/src'); open(d + '/src/lib.rs', 'w').close()
        open(d + '/Cargo.toml', 'w').write(f'[package]\nname = "zz-root"\nversion = "0.0.0"\nedition = "2021"\n[dependencies.x]\npackage = "{n}"\nversion = "={v}"\ndefault-features = false\n[workspace]\n')
        return d
    def cargo(d, *a, limit=300):
        env = {**os.environ, 'CARGO_NET_OFFLINE': 'true', 'CARGO_TERM_COLOR': 'never', 'CARGO_TARGET_DIR': os.path.join(tmp, 't'), 'RUSTFLAGS': '--cap-lints=allow', 'DERUST': cc, 'RUSTC': wrap if cc != 'rustc' else 'rustc'}
        env.pop('RUSTC_WRAPPER', None)
        try: r = subprocess.run(['cargo', *a], capture_output=True, text=True, errors='replace', cwd=d, env=env, timeout=limit, stdin=subprocess.DEVNULL)
        except subprocess.TimeoutExpired: return 1, '', 'error: more than 300 s'
        return r.returncode, r.stdout, r.stderr
    if new:
        best = {}
        for r in REG:
            for d in os.listdir(r):
                m = re.fullmatch(r'(.+?)-(\d+\.\d+\.\d+.*)', d)
                if m: best[m[1]] = max(best.get(m[1], ((), '')), (tuple(int(x) for x in re.findall(r'\d+', m[2])[:3]), m[2]))
        def size(x):
            d = project(*x); r = cargo(d, 'tree', '--prefix', 'none', '--no-dedupe', '-e', 'normal,build', '--target', host)
            return x, len({l.split(' (')[0] for l in r[1].splitlines() if l.strip()}) - 1 if r[0] == 0 else 0
        with ThreadPoolExecutor(jobs) as ex: l = [x for x, n in ex.map(size, sorted((n, v[1]) for n, v in best.items())) if 1 < n <= most]
        print(f'{len(l)} trees of 2 to {most} crates', flush=True)
        good = [x for x in l if cargo(os.path.join(tmp, 'p', '-'.join(x)), 'check', '-j', str(jobs), '--target', host)[0] == 0]
        open(TREES, 'w').write('# Real crates that need others, as cargo builds them, and whether it does with derust: see tools/realcrates.py --trees.\n' + ''.join(f'{n} {v} no\n' for n, v in good))
        print(f'{len(good)} of them compile'); return
    old = {(n, v): s for n, v, s in (x.split() for x in open(TREES) if x[0] != '#')}
    good, seen, bad = {}, set(), {}
    for x in sorted(old):
        if names and x[0] not in names: continue
        r = cargo(project(*x), 'build', '--keep-going', '-j', str(jobs), '--target', host)
        good[x] = r[0] == 0
        seen |= set(re.findall(r'(?m)^\s*Compiling (\S+ v\S+)', r[2]))
        # The message of a crate comes before cargo's own about it, but those of several may mix; the path tells.
        for m in re.finditer(r'(?m)^(error.*)\n\s*--> (\S+?/registry/src/[^/]+/([^/]+)/\S+)', r[2]): bad.setdefault(m[3], (m[1][:150], m[2].split(m[3] + '/')[-1]))
        for m in re.finditer(r'could not compile `(\S+)`', r[2]):
            if not any(re.fullmatch(re.escape(m[1]) + r'-\d.*', b) for b in bad): bad[m[1]] = (next((l for l in r[2].splitlines() if l.startswith('error')), '')[:150], '')
        if r[0] and not re.search('could not compile', r[2]): bad['-'.join(x)] = (r[2].strip().splitlines()[-1][:150], '')
    if verbose:
        for b, e in sorted(bad.items()): print(f'{b}: {e[0]}  {e[1]}')
    else:
        for k, n in collections.Counter(re.sub(r'`[^`]*`', '`_`', e[0]) for e in bad.values()).most_common(15): print(f'{n:4}  {k}')
    for x, ok in good.items():
        if ok != (old[x] == 'ok'): print(('better: ' if ok else 'WORSE: ') + x[0])
    seen = {x for x in seen if not x.startswith('zz-root ')}
    print(f'trees of real crates: {sum(good.values())} of {len(good)} build; {len(seen) - len(bad)} of the {len(seen)} crates that cargo came to')
    if update: open(TREES, 'w').write('# Real crates that need others, as cargo builds them, and whether it does with derust: see tools/realcrates.py --trees.\n' + ''.join(f'{n} {v} {("ok" if good[n, v] else "no") if (n, v) in good else s}\n' for (n, v), s in sorted(old.items())))
    return any(old[x] == 'ok' and not ok for x, ok in good.items())

def programs(d, name):
    """What the crate in `d` has to run: where it is, and its text."""
    for f in sorted(glob.glob(d + '/src/**/*.rs', recursive=True)):
        try: t = open(f).read()
        except (OSError, UnicodeDecodeError): continue
        code, tags = None, ''
        for n, l in enumerate(t.splitlines(), 1):
            m = re.match(r'\s*//[/!] ?(.*)$', l)
            if not m: code = None; continue
            if re.match(r'\s*(```|~~~)', m[1]):
                if code is None: code, tags, at = [], m[1].strip(' `~'), n; continue
                if not re.search(r'ignore|no_run|compile_fail|text|should_panic|toml|console|bash|\bsh\b|\bc\b|plain|none|asm|edition', tags):
                    s = '\n'.join(re.sub(r'^(\s*)##', r'\1#', x) if re.match(r'\s*##', x) else re.sub(r'^\s*#( |$)', '', x) for x in code)
                    head = '\n'.join(re.findall(r'(?m)^\s*#!\[.*\]\s*$', s)); s = re.sub(r'(?m)^\s*#!\[.*\]\s*$', '', s)
                    if not re.search(r'extern crate ' + name, s) and name in s: head += f'\nextern crate {name};'
                    yield f'{f[len(d) + 1:]}:{at}', head + '\n' + (s if re.search(r'\bfn main\b', s) else f'fn main() {{ {s}\n}}')
                code = None
            elif code is not None: code.append(m[1])
    for f in sorted(glob.glob(d + '/tests/*.rs')):
        try: t = open(f).read()
        except (OSError, UnicodeDecodeError): continue
        # Without the harness: a `main` that calls all tests of the file.
        names = re.findall(r'(?m)^#\[test\]\s*\n(?:#\[(?!should_panic|ignore)[^\n]*\]\s*\n)*(?:pub )?fn (\w+)\(\)', t)
        if names: yield f[len(d) + 1:], re.sub(r'#\[test\]', '', t) + '\nfn main() { ' + ' '.join(f'{n}();' for n in names) + ' }\n'
def run_all(crates, cc, tmp, jobs, verbose):
    def one(c):
        d = where(c); s = setup(d); res = []
        if not s: return c, res
        o, root, env = s; name = o[o.index('--crate-name') + 1]; ed = o[:2]
        my = os.path.join(tmp, c); os.mkdir(my)
        def sh(cmd):
            try: r = subprocess.run(cmd, capture_output=True, text=True, errors='replace', timeout=60, env={**os.environ, **env}, cwd=my, preexec_fn=limits, stdin=subprocess.DEVNULL)
            except subprocess.TimeoutExpired: return 'hangs', '', ''
            return r.returncode, r.stdout, r.stderr
        for k, x in (('r', 'rustc'), ('o', cc)):
            os.mkdir(f'{my}/{k}')
            if sh([x, *o, *(['--cap-lints=allow', '-Cdebug-assertions=on'] if k == 'r' else []), root, '-o', f'{my}/{k}/lib{name}.rlib'])[0] != 0: return c, res
        for i, (at, t) in enumerate(programs(d, name)):
            open(f'{my}/{i}.rs', 'w').write(t)
            use = lambda k: [f'{my}/{i}.rs', '--extern', f'{name}={my}/{k}/lib{name}.rlib', '-o', f'{my}/{i}{k}']
            if sh(['rustc', *ed, '--cap-lints=allow', *use('r')])[0] != 0: continue
            want = sh([f'{my}/{i}r'])
            if want[0] != 0: continue
            r = sh([cc, *ed, *use('o')])
            if r[0] != 0: e = next((l for l in r[2].splitlines() if l.startswith('error')), f'exit {r[0]}'); res.append(('late', at, e[:150])); continue
            got = sh([f'{my}/{i}o']); res.append(('ok', at, '') if got[:2] == want[:2] else ('WRONG', at, f'exit {got[0]}, output {got[1][:80]!r}, not {want[1][:80]!r}'))
        return c, res
    with ThreadPoolExecutor(jobs) as ex: res = list(ex.map(one, crates))
    n = collections.Counter(x[0] for _, l in res for x in l)
    for c, l in res:
        for k, at, e in l:
            if k == 'WRONG' or verbose and k != 'ok': print(f'{k}: {c}/{at}  {e}')
    print(f'programs of real crates: {n["ok"]} run as with rustc, {n["WRONG"]} differ, {n["late"]} do not compile yet; from {sum(any(x[0] == "ok" for x in l) for _, l in res)} crates')
    return n['WRONG']

def main():
    a = sys.argv[1:]
    def flag(x):
        if x in a: a.remove(x); return True
        return False
    verbose, update, new, runs, lack, std = flag('-v'), flag('--update'), flag('--list'), flag('--run'), flag('--lacks'), flag('--std')
    global STD; STD = std
    jobs, top = 4, None
    if '-j' in a: i = a.index('-j'); jobs = int(a[i + 1]); del a[i:i + 2]
    most = None
    if '--trees' in a:
        i = a.index('--trees'); most = 6; del a[i]
        if i < len(a) and a[i].isdigit(): most = int(a.pop(i))
    if '--imports' in a:
        i = a.index('--imports'); top = 100; del a[i]
        if i < len(a) and a[i].isdigit(): top = int(a.pop(i))
    if not a or a[0].startswith('-'): print(__doc__); sys.exit(2)
    cc, names = a[0] if a[0] == 'rustc' else os.path.abspath(a[0]), a[1:]
    old = {}
    if os.path.exists(LIST): old = {(n, v): s for n, v, s in (x.split() for x in open(LIST) if x.strip() and x[0] != '#')}
    tmp = tempfile.mkdtemp(prefix='realcrates')
    try:
        if most: sys.exit(bool(trees(cc, tmp, jobs, verbose, new, update, names, most)))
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
        if STD:
            # Some need another crate then.
            with ThreadPoolExecutor(jobs) as ex: l = [x for x, e in zip(l, ex.map(lambda x: run('rustc', where('-'.join(x)) or '', tmp, ['--cap-lints=allow', '--emit=metadata']), l)) if e is None]
        gone = [x for x in l if not where('-'.join(x))]; l = [x for x in l if x not in gone]
        if top is not None: imports(['-'.join(x) for x in l], cc, tmp, jobs, top); return
        if lack: lacks(['-'.join(x) for x in l], cc, tmp, jobs, verbose); return
        if runs: sys.exit(run_all(['-'.join(x) for x in l], cc, tmp, jobs, verbose) != 0)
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
        if not STD and (e is None) != (old[x] == 'ok'): print(('better: ' if e is None else 'WORSE: ') + x[0] + (f'  {e[0]}  {e[1]}' if e else ''))
    print(f'real crates: {ok} of {len(res)} compile' + (f', {len(gone)} are not in the registry any more' if gone else ''))
    if STD: return
    if update: open(LIST, 'w').write(HEAD + ''.join(f'{n} {v} {("ok" if res[n, v] is None else "no") if (n, v) in res else s}\n' for (n, v), s in sorted(old.items())))
    sys.exit(any(e and old[x] == 'ok' for x, e in res.items()))
main()
