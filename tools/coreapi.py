#!/usr/bin/env python3
"""tools/coreapi.py DERUST DOCS [-v] [-u] : which public items of the real core does ours not have? Counts per module; with -v the names.
DOCS is the directory `share/doc/rust/html/core` of a toolchain (component rust-docs) of the version that takecore.py takes from.
For each item and method that is stable there it compiles a program that names it, and looks whether derust says that there is no such thing. -u: unstable ones too.
With -t also the impls of traits: is there one for the types in the header?"""
import html, os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
opts = [a for a in sys.argv[1:] if a[0] == '-']; cc, docs = [a for a in sys.argv[1:] if a[0] != '-']
UNST = 'nightly-only experimental API'
SKIP = ('core_arch', 'core_simd', 'arch', 'simd', 'intrinsics', 'contracts', 'autodiff', 'offload', 'prelude')
PRIM = {'slice': '[T]', 'array': '[T; N]', 'pointer': '*const T', 'reference': '&T', 'unit': '()', 'never': '!', 'fn': 'fn()', 'tuple': '(T,)'}
def text(h):
    """The code of a header, with paths instead of names where there is a link to an item of core."""
    h = re.sub(r'<div class="docblock.*?</div>|<span class="since.*?</span>|<a class="src.*?</a>|<a [^>]*class="anchor".*?</a>', '', h, flags=re.S)
    h = re.sub(r'<a class="(?:struct|enum|trait|union|type)"[^>]*title="\w+ (core::[\w:]+)"[^>]*>[^<]*</a>', r'\1', h)
    return re.sub(r'\s+', ' ', html.unescape(re.sub(r'<[^>]+>', '', h))).replace('core::marker::PointeeSized', '?Sized').strip()
def balanced(s, i):
    d = 0
    for j in range(i, len(s)):
        if s[j] == '<': d += 1
        elif s[j] == '>' and s[j - 1] not in '-=': d -= 1
        if d == 0: return j + 1
def header(h):
    """(generics, trait or '', type, where) of `impl<..> T for X where ..`."""
    h = re.sub(r'^(unsafe |const )*impl', '', h.strip()); g = ''
    if h.startswith('<'): e = balanced(h, 0); g, h = h[:e], h[e:]
    h, _, w = h.partition(' where '); h = re.sub(r'\[const\] |\bconst (?=core::)', '', h)
    d = 0
    for m in re.finditer(r'->|=>|[<>(\[\])]| for (?!<)', h):
        if m[0] in ('<', '(', '['): d += 1
        elif m[0] in ('>', ')', ']'): d -= 1
        elif m[0] == ' for ' and d == 0: return g, h[:m.start()].strip(), h[m.end():].strip(), w
    return g, '', h.strip(), w
def pages():
    for d, ds, fs in os.walk(docs):
        ds.sort(); m = os.path.relpath(d, docs).replace('/', '::'); m = '' if m == '.' else m
        if m.split('::')[0] in SKIP: ds[:] = []; continue
        for f in sorted(fs):
            x = re.match(r'(struct|enum|union|trait|fn|macro|constant|static|type|primitive)\.(\w+)\.html$', f)
            if x: yield m, x[1], x[2], open(f'{d}/{f}').read()
probes, seen = [], set() # (module, what, program)
def add(mod, what, prog):
    if (mod, what) not in seen: seen.add((mod, what)); probes.append((mod, what, '#![allow(unused)]\n' + prog))
def old(chunk): return UNST not in chunk or '-u' in opts
for mod, kind, name, t in pages():
    if '<p>Redirecting' in t[:900] or 'http-equiv="refresh"' in t[:900]: continue
    path = '::'.join(filter(None, ['core', mod, name])); top = t[:t.find('id="implementations"')] if 'id="implementations"' in t else t
    head = re.split(r'<h2 id="(?:variants|fields|required|provided|implementors|foreign|trait-impl)', top)[0]
    if not old(head.split('<section id="method')[0]): continue
    where = mod or ('primitive' if kind == 'primitive' else 'core')
    if kind != 'primitive' : add(where, f'{kind} {name}', f'use {path} as _X; fn main() {{}}')
    # Parts: impls and what is in them, in the order of the page.
    main = re.search(r'<section id="main-content".*', t, re.S); t = main[0] if main else t
    cuts = [m.start() for m in re.finditer(r'<section id="(?:impl-|method\.|tymethod\.|associatedconstant\.|variant\.)|<h2 id="|<div id="(?:trait-implementations|synthetic|blanket|implementors)[\w-]*list"', t)] + [len(t)]
    part, imp = '', None
    tr = kind == 'trait' and re.search(r'pub (?:const )?(?:unsafe )?(?:auto )?trait \w+(<)?', text(t[t.find('<pre class="rust item-decl"'):][:20000]))
    n = 0
    if tr and tr[1]:
        d = text(t[t.find('<pre class="rust item-decl"'):][:20000]); i = d.index('trait ' + name) + 6 + len(name); d = d[i + 1:balanced(d, i) - 1]
        n = sum(1 for x in re.split(r',(?![^<(]*[>)])', d) if x.strip() and '=' not in x and not x.strip().startswith("'"))
    for a, b in zip(cuts, cuts[1:]):
        c = t[a:b]; m = re.match(r'<(section|h2|div) id="([^"]*)"', c)
        if m[1] != 'section': part = m[2]; imp = None; continue
        i = m[2]
        if i.startswith('impl-'):
            h = re.search(r'<h3 class="code-header">(.*?)</h3>', c, re.S); imp = header(text(h[1])) if h else None
            if '-t' in opts and imp and imp[1] and imp[1][0] != '!' and part.startswith('trait-impl') and old(c) and ' + ' not in imp[1]:
                g, tt, ty, w = imp; short = lambda s: re.sub(r'core::(?:\w+::)*', '', s)
                add(where, f'impl {short(tt)} for {short(ty)}', f"fn need<X: ?Sized + {tt}>() {{}} fn p{g}() {'where ' + w if w else ''} {{ need::<{ty}>() }} fn main() {{}}".replace("'_", "'static"))
            continue
        what, nm = i.split('.', 1); nm = re.sub(r'-\d+$', '', nm)
        if not old(c): continue
        if tr and part in ('required-methods', 'provided-methods', 'required-associated-consts', 'provided-associated-consts', 'required-associated-consts-list'):
            xs = [f'X{k}' for k in range(n)]
            add(where, f'{name}::{nm}', f"fn p<{''.join(x + ', ' for x in xs)}Y: {path}{'<' + ', '.join(xs) + '>' if xs else ''}>() {{ let _ = <Y as {path}{'<' + ', '.join(xs) + '>' if xs else ''}>::{nm}; }} fn main() {{}}")
        elif part == 'implementations' and imp and not imp[1]:
            g, _, ty, w = imp
            add(where, f'{name}::{nm}', f"fn p{g}() {'where ' + w if w else ''} {{ let _ = <{ty}>::{nm}; }} fn main() {{}}".replace("'_", "'static"))
        elif what == 'variant': add(where, f'{name}::{nm}', f'use {path}::{nm} as _X; fn main() {{}}')
NO = re.compile(r"cannot find|no function|no method|no associated|not found|unresolved|could not find|no variant|there is no|has no|no `\w+` in")
tmp = tempfile.mkdtemp()
def run(k):
    p = f'{tmp}/{k % 4}_{k}'; open(p + '.rs', 'w').write(probes[k][2])
    r = subprocess.run([cc, '--std', 'own', '--edition', '2024', p + '.rs', '-o', p], capture_output=True, text=True, timeout=20); os.remove(p + '.rs')
    if os.path.exists(p): os.remove(p)
    if r.returncode == 0: return None
    e = r.stderr.split('\n')[0]; return ('no' if NO.search(e) or probes[k][1].startswith('impl ') and 'is not satisfied' in e else 'yes' if 'type annotations needed' in e or 'is not satisfied' in e else '?'), e
with ThreadPoolExecutor(4) as ex: res = list(ex.map(run, range(len(probes))))
os.rmdir(tmp)
by = {}
for (mod, what, prog), r in zip(probes, res):
    x = by.setdefault(mod, [0, [], []]); x[0] += 1
    if r and r[0] != 'yes': x[1 if r[0] == 'no' else 2].append((what, r[1], prog))
print(f'{"module":28}{"stable" if "-u" not in opts else "all":>7}{"absent":>8}{"unclear":>9}')
for mod, (n, no, q) in sorted(by.items(), key=lambda x: -len(x[1][1])): print(f'{mod:28}{n:7}{len(no):8}{len(q):9}')
print(f'{"":28}{len(probes):7}{sum(len(x[1]) for x in by.values()):8}{sum(len(x[2]) for x in by.values()):9}')
if '-v' in opts:
    for mod, (n, no, q) in sorted(by.items()):
        if no: print(f'\n{mod}: ' + ', '.join(w for w, _, _ in no))
if '-q' in opts:
    for mod, (n, no, q) in sorted(by.items()):
        for w, e, p in q: print(f'? {mod} {w}: {e}\n    {p.splitlines()[1][:200]}')
