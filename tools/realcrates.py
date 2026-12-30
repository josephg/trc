#!/usr/bin/env python3
"""realcrates.py COMPILER [NAME..] [-v] [--update] [-j JOBS] : crates of the local cargo registry as libraries, without cargo.

Each is compiled with the real core, alloc and std, all its default features, and --cap-lints=allow, as cargo does. Those that compile are compiled again
without the cap: where rustc accepts one then and derust does not, a lint is wrong. That fails, and so does a crate that is "ok" in the list and does not compile.
tests/realcrates.txt lists those that rustc compiles alone, without other crates or a build script's output: name, version, and whether derust compiles it.
No text of a crate is kept in the repository. Crates that the registry, $CARGO_HOME/registry, does not have are skipped and counted.
  -v         the first error of each that fails, else only a summary of the errors and what is better or worse than the list
  --update   writes the results into the list
  --list     with rustc as COMPILER: makes the list anew from the newest version of each crate in the registry; what derust can do is kept
  --rust-src DIR  for derust: where the source of the real library is, if not with the rustc at hand
  --warnings  which places does only derust warn of, or only rustc, among the lints that derust has?
  -O         with optimisations, and derust checks its intermediate code (VERIFY=1): a rule that is broken there is wrong code, which nobody sees otherwise
  --trees [N]  crates that need others, up to N (6) in all, built by cargo with COMPILER, also build scripts and proc macros; rustc only answers cargo's
             questions. Those that cargo cannot have here, as they were yanked, are named and do not count. tests/realtrees.txt lists them; with --list and rustc it is made anew. Takes minutes: cargo runs once per tree
  --run      compiling is not enough: runs the examples in the documentation and the files in tests/ of the crates that compile, and compares with rustc.
             Counts only those that rustc compiles and that end well there
"""
import collections, glob, json, os, re, resource, shutil, subprocess, sys, tempfile, tomllib
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow
import scores
os.environ.pop('RUSTC_BOOTSTRAP', None) # build scripts look at it
os.environ.setdefault('DERUST_STRICT', '1')  # a crash that is caught is a crash
os.environ.setdefault('DERUST_BORROWCK', 'no')  # tests/borrowck.py has the tests of the borrow checker
os.environ['RUSTUP_AUTO_INSTALL'] = '0' # some crates have a rust-toolchain.toml: rustup would download what it names
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIST = os.path.join(ROOT, 'tests/realcrates.txt')
HEAD = '# Real crates that rustc compiles alone, and whether derust does: see tools/realcrates.py.\n'
REG = glob.glob(os.path.join(os.environ.get('CARGO_HOME', os.path.expanduser('~/.cargo')), 'registry/src/*'))

def where(crate):
    return next((d for r in REG for d in [os.path.join(r, crate)] if os.path.exists(d + '/Cargo.toml')), None)

REAL = ['--std', 'real']

def compiler(cc):
    """The command that compiles with `cc`: for derust, with the real library."""
    return [cc] if cc == 'rustc' else [cc, *REAL]

def expected_cfgs(t):
    """The options `--check-cfg` that cargo gives a package with the Cargo.toml `t`."""
    tables = [t, *t.get('target', {}).values()]
    features = t.get('features', {})
    hidden = {x[4:] for l in features.values() for x in l if x.startswith('dep:')}
    optional = {n for x in tables for kind in ('dependencies', 'build-dependencies') for n, v in x.get(kind, {}).items() if isinstance(v, dict) and v.get('optional')}
    values = ', '.join(json.dumps(x) for x in sorted({*features, *(optional - hidden)}))
    lint = t.get('lints', {}).get('rust', {}).get('unexpected_cfgs', {})
    more = lint.get('check-cfg', []) if isinstance(lint, dict) else []
    return [x for c in ('cfg(docsrs,test)', f'cfg(feature, values({values}))', *more) for x in ('--check-cfg', c)]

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
        if x in on or '/' in x or ':' in x: continue
        on.add(x); todo += feats.get(x, [])
    if 'default' not in feats: on.discard('default')
    name = lib.get('name', p['name']).replace('-', '_')
    # The registry's Cargo.toml has the numbers written out.
    v = str(p['version']); n = re.match(r'(\d+)\.(\d+)\.(\d+)(?:-([^+]*))?', v)
    env = dict(CARGO_PKG_NAME=p['name'], CARGO_PKG_VERSION=v, CARGO_PKG_VERSION_MAJOR=n[1], CARGO_PKG_VERSION_MINOR=n[2], CARGO_PKG_VERSION_PATCH=n[3], CARGO_PKG_VERSION_PRE=n[4] or '', CARGO_MANIFEST_DIR=d, CARGO_CRATE_NAME=name)
    o = ['--edition', str(p.get('edition', '2015')), '--crate-type', 'lib', '--crate-name', name]
    for x in sorted(on): o += ['--cfg', f'feature="{x}"']
    o += expected_cfgs(t)
    return o, root, env

def limits(): resource.setrlimit(resource.RLIMIT_CPU, (20, 20))
def run(cc, d, tmp, more=()):
    """None if it compiles, else the first error and where it is."""
    s = setup(d)
    if not s: return 'cannot stand alone', ''
    o, root, env = s
    out = os.path.join(tmp, os.path.basename(d) + '.rlib')
    # With the lints, which catch crashes of their own.
    if cc != 'rustc': more = ['--warnings', '--cap-lints=warn']
    try: r = subprocess.run([*compiler(cc), *o, *more, root, '-o', out], capture_output=True, text=True, errors='replace', timeout=60, env={**os.environ, **env}, cwd=tmp, preexec_fn=limits)
    except subprocess.TimeoutExpired: return 'more than 60 s', ''
    if os.path.exists(out): os.remove(out)
    if r.returncode == 0: return None
    l = [x for x in r.stderr.splitlines() if x.strip()]
    e = next((x for x in l if x.startswith('error')), None) or next((x for x in l if 'panicked at' in x), None) or f'exit {r.returncode}'
    w = next((x for x in l if '--> ' in x), '')
    return e[:200], w.split('--> ')[-1].replace(os.path.dirname(d) + '/', '')

def wrong_lints(cc, crates, tmp, jobs):
    """[(crate, error)] of those that rustc compiles with the lints that they ask for, and `cc` does not."""
    def one(crate):
        error = run(cc, where(crate), tmp)
        if error is None or run('rustc', where(crate), tmp) is not None:
            return None
        return crate, error
    with ThreadPoolExecutor(jobs) as ex:
        return [x for x in ex.map(one, crates) if x]


def places(cc, crate, tmp):
    """{(file, line): (lint or None, message)} of all that `cc` warns of in the crate. Not with -Dwarnings: then rustc stops at the first kind of them."""
    directory = where(crate)
    options, root, env = setup(directory)
    out = os.path.join(tmp, crate + '.rlib')
    how = ['--error-format=json'] if cc == 'rustc' else ['--warnings']
    try:
        done = subprocess.run([*compiler(cc), *options, *how, root, '-o', out], capture_output=True, text=True, errors='replace',
                              timeout=60, env={**os.environ, **env}, cwd=tmp, preexec_fn=limits)
    except subprocess.TimeoutExpired:
        return {}
    if os.path.exists(out):
        os.remove(out)
    found = {}
    if cc != 'rustc':
        for message, file, line in re.findall(r'(?m)^(?:error|warning): (.*)\n\s*--> (.*?):(\d+):\d+', done.stderr):
            found[file.replace(directory + '/', ''), int(line)] = None, message
        return found
    for text in done.stderr.splitlines():
        said = json.loads(text) if text.startswith('{') else {}
        lint = (said.get('code') or {}).get('code')
        for span in said.get('spans', []):
            if lint and span['is_primary']:
                found.setdefault((span['file_name'].replace(directory + '/', ''), span['line_start']), (lint, said['message']))
    return found


def compare_warnings(cc, crates, tmp, jobs, verbose):
    """Prints where only one of the two compilers warns; returns whether derust does where rustc does not."""
    with open(os.path.join(ROOT, 'core/src/lint.rs')) as f:
        ours = set(re.findall(r'(\w+) (?:ALLOW|WARN|DENY) (?:true|false)', re.search(r'lints! \{(.*?)\}', f.read(), re.S)[1]))
    with ThreadPoolExecutor(jobs) as ex:
        found = list(ex.map(lambda c: (places(cc, c, tmp), places('rustc', c, tmp)), crates))
    same, wrong, missed = 0, [], []
    for crate, (mine, theirs) in zip(crates, found):
        same += len(mine.keys() & theirs.keys())
        wrong += [(crate, place, mine[place][1]) for place in mine.keys() - theirs.keys()]
        missed += [(crate, place, theirs[place][0]) for place in theirs.keys() - mine.keys() if theirs[place][0] in ours]
    if verbose:
        for crate, (file, line), what in sorted(wrong):
            print(f'ONLY OURS: {crate}/{file}:{line}: {what}')
        for crate, (file, line), what in sorted(missed):
            print(f'only rustc: {crate}/{file}:{line}: {what}')
    for lint, n in collections.Counter(what for *_, what in missed).most_common():
        print(f'{n:5} places that only rustc names: {lint}')
    print(f'warnings in {len(crates)} crates: {same} places as with rustc, {len(wrong)} only with derust, {len(missed)} only with rustc')
    return bool(wrong)


TREES = os.path.join(ROOT, 'tests/realtrees.txt')
# rustc does not build these on our Linux machine either: the first needs libclang, the other macOS.
ONLY_ON_MAC = {'clang-sys', 'system-configuration'}
# Nor these two of the other list, as they are for macOS alone.
ALONE_ON_MAC = {'mach2', 'opener'}
WRAP = '''#!/bin/bash
case " $* " in *" -vV "*) exec rustc "$@";; esac
exec "$DERUST" $REAL "$@"
'''
def trees(cc, tmp, jobs, verbose, new, update, names, most):
    host = re.search(r'host: (\S+)', subprocess.run(['rustc', '-vV'], capture_output=True, text=True).stdout)[1]
    wrap = os.path.join(tmp, 'wrap'); open(wrap, 'w').write(WRAP); os.chmod(wrap, 0o755)
    def project(n, v):
        d = os.path.join(tmp, 'p', f'{n}-{v}'); os.makedirs(d + '/src'); open(d + '/src/lib.rs', 'w').close()
        open(d + '/Cargo.toml', 'w').write(f'[package]\nname = "zz-root"\nversion = "0.0.0"\nedition = "2021"\n[dependencies.x]\npackage = "{n}"\nversion = "={v}"\ndefault-features = false\n[workspace]\n')
        return d
    def cargo(d, *a, limit=300):
        env = {**os.environ, 'CARGO_NET_OFFLINE': 'true', 'CARGO_TERM_COLOR': 'never', 'CARGO_TARGET_DIR': os.path.join(tmp, 't'), 'RUSTFLAGS': '--cap-lints=allow', 'DERUST': cc, 'REAL': ' '.join(REAL), 'RUSTC': wrap if cc != 'rustc' else 'rustc'}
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
    good, seen, bad, absent = {}, set(), {}, []
    for x in sorted(old):
        if names and x[0] not in names: continue
        if x[0] in ONLY_ON_MAC and sys.platform != 'darwin': continue
        r = cargo(project(*x), 'build', '--keep-going', '-j', str(jobs), '--target', host)
        # A version that was yanked, or a crate that is not in the registry: cargo stops before it asks for a compiler.
        if r[0] and re.search(r'(?m)^error: (failed to select a version|no matching package|failed to download)', r[2]):
            absent.append(('-'.join(x), 'yanked' if 'is yanked' in r[2] else 'not in the registry')); continue
        good[x] = r[0] == 0
        seen |= set(re.findall(r'(?m)^\s*Compiling (\S+ v\S+)', r[2]))
        # The message of a crate comes before cargo's own about it, but those of several may mix; the path tells.
        for m in re.finditer(r'(?m)^(error.*)\n\s*--> (\S+?/registry/src/[^/]+/([^/]+)/\S+)', r[2]): bad.setdefault(m[3], (m[1][:300], m[2].split(m[3] + '/')[-1]))
        for m in re.finditer(r'could not compile `(\S+)`', r[2]):
            if not any(re.fullmatch(re.escape(m[1]) + r'-\d.*', b) for b in bad): bad[m[1]] = (next((l for l in r[2].splitlines() if l.startswith('error')), '')[:300], '')
        if r[0] and not re.search('could not compile', r[2]): bad['-'.join(x)] = (r[2].strip().splitlines()[-1][:150], '')
    if verbose:
        for b, e in sorted(bad.items()): print(f'{b}: {e[0]}  {e[1]}')
    else:
        for k, n in collections.Counter(re.sub(r'`[^`]*`', '`_`', e[0]) for e in bad.values()).most_common(15): print(f'{n:4}  {k}')
    for x, ok in good.items():
        if ok != (old[x] == 'ok'): print(('better: ' if ok else 'WORSE: ') + x[0])
    if absent: print('NOT RUN: cargo cannot have them here: ' + ', '.join(f'{x} ({why})' for x, why in absent))
    if not names and most == 6 and REAL == ['--std', 'real'] and sys.platform == 'linux': scores.tell(cc, 'trees', sum(good.values()), sum(x[0] not in ONLY_ON_MAC for x in old))
    seen = {x for x in seen if not x.startswith('zz-root ')}
    print(f'trees of real crates: {sum(good.values())} of {len(good)} build; {len(seen) - len(bad)} of the {len(seen)} crates that cargo came to')
    if update: open(TREES, 'w').write('# Real crates that need others, as cargo builds them, and whether it does with derust: see tools/realcrates.py --trees.\n' + ''.join(f'{n} {v} {("ok" if good[n, v] else "no") if (n, v) in good else s}\n' for (n, v), s in sorted(old.items())))
    return len(good) * 10 < (len(good) + len(absent)) * 9 or any(old[x] == 'ok' and not ok for x, ok in good.items())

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
            if sh([*compiler(x), *o, '--cap-lints=allow', *(['-Cdebug-assertions=on'] if k == 'r' else []), root, '-o', f'{my}/{k}/lib{name}.rlib'])[0] != 0: return c, res
        for i, (at, t) in enumerate(programs(d, name)):
            open(f'{my}/{i}.rs', 'w').write(t)
            use = lambda k: [f'{my}/{i}.rs', '--extern', f'{name}={my}/{k}/lib{name}.rlib', '-o', f'{my}/{i}{k}']
            if sh(['rustc', *ed, '--cap-lints=allow', *use('r')])[0] != 0: continue
            want = sh([f'{my}/{i}r'])
            if want[0] != 0: continue
            r = sh([*compiler(cc), *ed, '--cap-lints=allow', *use('o')])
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
    if '-O' in a: a.remove('-O'); REAL.append('-O'); os.environ['VERIFY'] = '1'
    def flag(x):
        if x in a: a.remove(x); return True
        return False
    verbose, update, new, runs, warn = flag('-v'), flag('--update'), flag('--list'), flag('--run'), flag('--warnings')
    jobs = 4
    if '-j' in a: i = a.index('-j'); jobs = int(a[i + 1]); del a[i:i + 2]
    most = None
    if '--trees' in a:
        i = a.index('--trees'); most = 6; del a[i]
        if i < len(a) and a[i].isdigit(): most = int(a.pop(i))
    if '--rust-src' in a:
        i = a.index('--rust-src'); REAL.extend(['--rust-src', os.path.abspath(a[i + 1])]); del a[i:i + 2]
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
        gone = [x for x in l if not where('-'.join(x))]; l = [x for x in l if x not in gone]
        if runs: sys.exit(run_all(['-'.join(x) for x in l], cc, tmp, jobs, verbose) != 0)
        if warn: sys.exit(compare_warnings(cc, ['-'.join(x) for x in l], tmp, jobs, verbose))
        with ThreadPoolExecutor(jobs) as ex: res = dict(zip(l, ex.map(lambda x: run(cc, where('-'.join(x)), tmp, ['--cap-lints=allow']), l)))
        # The list was made on another machine: rustc of this one, or for this system, may not compile it either.
        for x in [x for x, e in res.items() if e and old[x] == 'ok']:
            if run('rustc', where('-'.join(x)), tmp, ['--cap-lints=allow', '--emit=metadata']): del res[x]; gone.append(x)
        lints = wrong_lints(cc, ['-'.join(x) for x in l if x in res and res[x] is None], tmp, jobs)
    finally: shutil.rmtree(tmp)
    ok = sum(e is None for e in res.values())
    if not names and REAL == ['--std', 'real'] and sys.platform == 'linux': scores.tell(cc, 'crates', ok, sum(x[0] not in ALONE_ON_MAC for x in old))
    kinds = collections.Counter(re.sub(r'`[^`]*`', '`_`', e[0]) for e in res.values() if e)
    if verbose:
        for x, e in res.items():
            if e: print(f'{x[0]}: {e[0]}  {e[1]}')
    else:
        for k, n in kinds.most_common(15): print(f'{n:4}  {k}')
    for x, e in res.items():
        if (e is None) != (old[x] == 'ok'): print(('better: ' if e is None else 'WORSE: ') + x[0] + (f'  {e[0]}  {e[1]}' if e else ''))
    print(f'real crates: {ok} of {len(res)} compile' + (f', NOT RUN: {len(gone)} that are not in the registry or not for this system: {", ".join("-".join(x) for x in gone[:5])}' if gone else ''))
    for crate, e in lints: print(f'WRONG LINT: {crate}  {e[0]}  {e[1]}')
    if update: open(LIST, 'w').write(HEAD + ''.join(f'{n} {v} {("ok" if res[n, v] is None else "no") if (n, v) in res else s}\n' for (n, v), s in sorted(old.items())))
    # With most of the list missing this says nothing.
    sys.exit(len(res) * 10 < (len(res) + len(gone)) * 9 or bool(lints) or any(e and old[x] == 'ok' for x, e in res.items()))
if __name__ == '__main__': main()
