#!/usr/bin/env python3
"""drops.py FILES.. | --corpus DIR : how much is dropped, per 1000 code lines, counted in rustc's MIR (docs/SPEC.md 13.5).

FILES are single-file programs; they are compiled here. For --corpus, DIR is a cargo project that depends on the crates
of CRATES and was built with
  RUSTC_BOOTSTRAP=1 RUSTFLAGS="--emit=mir -Cpanic=abort -Zmir-opt-level=0" cargo build --offline
The MIR is taken after drop elaboration and without unwinding, so a drop is counted once for each place in the code
where it may run, and not at all for values that are moved on every path. Generic fns count once. Types are known to
need dropping if a local of that type is dropped anywhere in the crate; "owned" counts locals of these types."""
import collections, glob, os, re, subprocess, sys, tempfile

CRATES = 'regex_syntax regex_automata clap_builder petgraph gimli goblin indexmap serde_json syn ruzstd wasmparser toml_edit sqlparser ropey jiff h2'.split()
COLUMNS = [('terms', 'drops'), ('fns', 'fns with one'), ('vars', 'variables dropped'), ('params', 'parameters dropped'), ('temps', 'temporaries dropped'),
           ('ownvars', 'owned variables'), ('ownparams', 'owned parameters'), ('moves', 'moves of owned'), ('impls', 'Drop impls'), ('closures', 'closures')]

def code_lines(s):
    s = re.sub(r'(?m)^\s*(//.*)?\n', '', s)
    return s.count('\n'), len(re.findall(r'\bDrop for\b', s))

def crate_lines(d):
    n = impls = 0
    for r, _, fs in os.walk(d + '/src'):
        if 'test' in os.path.basename(r) or 'unicode_tables' in r: continue
        for f in fs:
            if not f.endswith('.rs') or f.startswith('test'): continue
            s = open(os.path.join(r, f)).read()
            if 'generated' in s[:300]: continue
            a, b = code_lines(re.split(r'\n#\[cfg\((?:all\()?test', s)[0])
            n += a; impls += b
    return n, impls

def types(body):
    h = body.split('\n')[0]
    h = h[h.index('('):].rsplit(' -> ', 1)[0]
    ps = re.split(r'(?:^\(|, )(_\d+): ', h[:-1] if h.endswith(')') else h)[1:]
    t = dict(zip(ps[::2], ps[1::2]))
    t.update(re.findall(r'let (?:mut )?(_\d+): (.*);', body))
    return t

def count(mir):
    k, needs = collections.Counter(), set()
    bodies = [b.split('\n}\n')[0] for b in re.split(r'(?m)^(?=fn )', mir)[1:]]
    for b in bodies:
        ty = types(b)
        needs.update(ty[x] for x in re.findall(r'drop\((_\d+)\) -> ', b) if x in ty)
    for b in bodies:
        head, ty = b.split('\n')[0], types(b)
        args = {x for x in ty if re.search(r'[(, ]%s: ' % x, head)}
        named = set(re.findall(r'debug \S+ => (_\d+);', b)) - args
        dropped = [re.search(r'_\d+', x)[0] for x in re.findall(r'drop\((.*?)\) -> ', b)]
        k['terms'] += len(dropped)
        d = set(dropped)
        k['fns'] += bool(d)
        k['vars'] += len(d & named); k['params'] += len(d & args); k['temps'] += len(d - named - args)
        k['ownvars'] += sum(ty.get(x) in needs for x in named)
        k['ownparams'] += sum(ty.get(x) in needs for x in args)
        k['moves'] += sum(ty.get(x) in needs for x in re.findall(r'move (_\d+)\b', b))
        k['closures'] += '{closure#' in head
    return k

def row(name, k):
    print(f'{name[-24:]:24} {k["lines"]:7}', *(f'{1000 * k[c] / k["lines"]:{len(t)}.2f}' for c, t in COLUMNS), sep='  ')

def main():
    a = sys.argv[1:]
    print(f'{"per 1000 code lines":24} {"lines":>7}', *(t for _, t in COLUMNS), sep='  ')
    total = collections.Counter()
    if a[0] == '--corpus':
        lock = open(a[1] + '/Cargo.lock').read()
        for c in CRATES:
            m = glob.glob(f'{a[1]}/target/debug/**/{c}-*.mir', recursive=True)
            v = re.search(r'name = "%s"\nversion = "([^"]+)"' % c.replace('_', '[-_]'), lock)
            src = v and [d for n in (c, c.replace('_', '-')) for d in glob.glob(os.path.expanduser(f'~/.cargo/registry/src/*/{n}-{v[1]}'))]
            if not m or not src: sys.exit(f'{c}: not built')
            k = count(open(m[0]).read())
            k['lines'], k['impls'] = crate_lines(src[0])
            row(c, k); total += k
    else:
        for f in a:
            with tempfile.TemporaryDirectory() as t:
                subprocess.run(['rustc', '--edition', '2021', '-A', 'warnings', '--emit=mir', '-Cpanic=abort', '-Zmir-opt-level=0', f, '-o', t + '/m'],
                               check=True, env=dict(os.environ, RUSTC_BOOTSTRAP='1'))
                k = count(open(t + '/m').read())
            k['lines'], k['impls'] = code_lines(open(f).read())
            row(f, k); total += k
    row('all', total)
main()
