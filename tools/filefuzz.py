#!/usr/bin/env python3
"""filefuzz.py --cc COMPILER [-n COUNT] [-s SEED] [-j JOBS] [-t SECONDS] [--rustc K] [--flat] [--vis] [--gen MINIGEN] [--tmp DIR] [--keep] [-v] [files..]

Turns valid programs of one file into random trees of files that mean the same, and compares what they print with the one-file version.
Sources: `files`, by default those in tests/ (and with --gen, small programs of tools/gen: tools/gen/target/release/minigen).
  1. Runs of items move into new modules, with just the visibility they need, `use super::*` there and a `use` where they were.
  2. Things that are off are put between items and at the start of bodies: junk tokens, items without meaning, `mod` without a file,
     files that are not Rust. `#[cfg]`s that are on go to real items.
  3. Modules move into files: x.rs, x/mod.rs, `#[path]` (also on inline modules, also through `cfg_attr`), some out of a macro. Files get
     BOMs, CR LF, no line feed at the end, comments.
--flat     leaves out step 3: one file, to test only visibility and cfg.
--vis      takes away or narrows one visibility at random: COMPILER must accept and reject what rustc does (which runs every time).
--rustc K  gives every K-th tree to rustc as well (default 20; 0: never). A tree that COMPILER fails goes to rustc in any case: if rustc
           does not take it either, it is counted as `invalid`, the fault of this script.
--of A,B   programs that these fuzzers make instead of those in tests/, see made.py.
--tmp DIR: where to work; default: a directory of its own for each run, which is removed if nothing failed.
--cc rustc tests this script. A failure keeps its tree and prints how to repeat it: the seed alone decides, given the same `files`."""
import argparse, glob, os, random, re, shutil, subprocess, sys, tempfile, threading, time
from concurrent.futures import ThreadPoolExecutor
import made, rustversion  # rustc of the version that we follow

# ---- tokens: (kind, text), blanks and comments included, so that ''.join gives the text back
def tokens(s):
    out, i, n = [], 0, len(s)
    rx = re.compile(r'''(?P<w>[ \t\r\n]+|//[^\n]*)|(?P<bc>/\*)|(?P<l>b?"(?:[^"\\]|\\.)*"|b?'(?:[^'\\\n]|\\x..|\\u\{[^}]*\}|\\.)')|(?P<i>'?[A-Za-z_]\w*)|(?P<l2>[0-9]\w*)|(?P<p>->|=>|::|&&|\|\||<<|>>|.)''', re.S)
    while i < n:
        m = rx.match(s, i); k = m.lastgroup; e = m.end()
        if k == 'bc':
            d = 1
            while d: q = re.compile(r'/\*|\*/').search(s, e); d += 1 if q[0] == '/*' else -1; e = q.end()
            k = 'w'
        out.append((k[0], s[i:e])); i = e
    return out
class Toks:
    """The tokens that count (`t`: texts), their places in the text, and partners of brackets."""
    def __init__(s, text):
        s.text, s.t, s.k, s.at, s.mate = text, [], [], [], {}
        p, st = 0, []
        for k, x in tokens(text):
            if k != 'w':
                if k == 'p' and x in '([{': st.append(len(s.t))
                if k == 'p' and x in ')]}': o = st.pop(); s.mate[o] = len(s.t)
                s.t.append(x); s.k.append(k); s.at.append(p)
            p += len(x)
        s.at.append(len(text))
    def end(s, i): return s.at[i] + len(s.t[i])   # behind token i

class Item:
    """a: first token, of the attributes; v, w: the visibility is v..w; kw: the word that says what it is; e: behind the last token."""
    def __init__(s, **k): s.__dict__.update(k)
def vis(T, i):
    if T.t[i] != 'pub': return i
    return T.mate[i + 1] + 1 if T.t[i + 1] == '(' and T.t[i + 2] in ('crate', 'self', 'super', 'in') else i + 1
def attrs(T, i, e):
    while i < e and T.t[i] == '#':
        if T.t[i + 1] == '!': return i
        i = T.mate[i + 1] + 1
    return i
KINDS = {'mod', 'struct', 'enum', 'fn', 'impl', 'trait', 'const', 'static', 'type', 'use', 'extern', 'macro_rules', 'macro', 'call'}
MACROS = 'macro_rules', 'macro'
def items(T, i, e):
    """The items in the tokens i..e, which are those of a module, an impl, a trait or an `extern` block."""
    out = []
    while i < e:
        a = i
        if T.t[i] == '#' and T.t[i + 1] == '!': i = T.mate[i + 2] + 1; continue
        if T.t[i] == ';': i += 1; continue
        v = i = attrs(T, i, e); w = i = vis(T, i)
        while T.t[i] in ('unsafe', 'const', 'extern', 'async', 'default') and (T.t[i + 1] in ('fn', 'unsafe', 'extern', 'impl', 'trait', 'async') or T.t[i] == 'default' and T.t[i + 1] in ('const', 'type') or T.k[i + 1] == 'l' and T.t[i + 2] == 'fn'): i += 1 + (T.k[i + 1] == 'l')
        kw, name, body = T.t[i], None, None
        # `union` is a keyword only before a name. It has fields as a struct has.
        if kw == 'union' and T.t[i + 1] != '!': kw = 'struct'
        if kw not in KINDS: kw = 'call'
        if kw == 'macro_rules': name = T.t[i + 2]; q = i + 3
        elif kw in ('impl', 'extern'): q = i + 1
        elif kw == 'use': q = i
        elif kw == 'call':
            q = i
            while T.t[q] != '!':
                if T.t[q] in '([{;': raise ValueError('no item: ' + s_(T, i))
                q += 1
            q += 1
        else: name = T.t[i + 2] if T.t[i + 1] == 'mut' else T.t[i + 1]; q = i + 2
        while True:   # to the end
            if T.t[q] == ';': q += 1; break
            if T.t[q] == '{' and T.t[q - 1] == '!' and T.k[q - 2] == 'i' and kw != 'call': q = T.mate[q] + 1; continue   # a type by a macro
            if T.t[q] == '{':
                body = q; q = T.mate[q] + 1
                if kw in ('const', 'static', 'type', 'use'): continue
                break
            if T.t[q] in '([' and T.k[q] == 'p': q = T.mate[q]
            q += 1
        # `m! { .. }` and `macro_rules! m ( .. );` end like that too
        out.append(Item(a=a, v=v, w=w, i=i, kw=kw, name=name, body=body, e=q)); i = q
    return out
def s_(T, i): return T.text[T.at[i]:][:60]
def levels(T):
    """All modules: (first token inside, behind the last, items, path)."""
    out = []
    def go(i, e, path):
        l = items(T, i, e); out.append((i, e, l, path))
        for x in l:
            if x.kw == 'mod' and x.body: go(x.body + 1, T.mate[x.body], path + [x.name])
    go(0, len(T.t), []); return out
def edit(text, eds):
    for a, b, new in sorted(eds, key=lambda x: (x[0], x[1]), reverse=True): text = text[:a] + new + text[b:]
    return text

# ---- 1. items move into a new module
def widen(T, l, eds):
    """Items that move one module down: what was private to the old module becomes `pub(super)`."""
    def grow(at): eds.append((T.at[at], T.at[at], 'pub(super) '))
    def private(v, w): return v == w
    def fields(b, tuple_):
        i, e = b + 1, T.mate[b]
        while i < e:
            i = attrs(T, i, e)
            if i >= e: break
            if private(i, vis(T, i)): grow(i)
            d = 0
            while i < e and not (T.t[i] == ',' and d <= 0):
                if T.k[i] == 'p':
                    if T.t[i] in '([{': i = T.mate[i]
                    else: d += {'<': 1, '<<': 2, '>': -1, '>>': -2}.get(T.t[i], 0)
                i += 1
            i += 1
    for x in l:
        if x.kw == 'impl':
            d, tr = 0, False
            for q in range(x.i + 1, x.body): d += {'<': 1, '<<': 2, '>': -1, '>>': -2}.get(T.t[q], 0); tr |= T.t[q] == 'for' and d == 0 and T.t[q + 1] != '<'; 
            if not tr:
                for y in items(T, x.body + 1, T.mate[x.body]):
                    if private(y.v, y.w): grow(y.v)
        elif x.kw == 'extern':
            for y in items(T, x.body + 1, T.mate[x.body]):
                if private(y.v, y.w): grow(y.v)
        elif x.kw not in MACROS:
            if private(x.v, x.w): grow(x.v)
            if x.kw == 'struct':
                q, d = x.i + 2, 0
                while q < x.e and (d > 0 or T.t[q] not in ('(', '{')):
                    d += {'<': 1, '<<': 2, '>': -1, '>>': -2}.get(T.t[q], 0); q += 1
                    if T.t[q - 1] == 'where':
                        while T.t[q] not in ('{', ';'): q += 1
                if q < x.e and T.t[q] in ('(', '{'): fields(q, T.t[q] == '(')
def deeper(T, a, e, eds):
    """Paths in the tokens a..e that lead to the old module or above it get one more `super`."""
    mods = [(x.body, T.mate[x.body]) for _, _, l, _ in levels(T) for x in l if x.kw == 'mod' and x.body and a <= x.body < e]
    q = a
    while q < e:
        if T.t[q] in ('self', 'super') and T.t[q - 1:q] != ['::']:
            only = T.t[q - 1] == '(' and T.t[q - 2] == 'pub'; path = T.t[q + 1] == '::' or only or T.t[q - 1] == 'in'
            if path:
                d = sum(b < q < c for b, c in mods); k = T.t[q] == 'super'; r = q
                while T.t[r + 1:r + 3] == ['::', 'super']: k += 1; r += 2
                if k >= d:
                    own = T.t[q] == 'self'
                    if only: eds.append((T.at[q], T.end(q), 'super' if own else 'in super::super'))
                    elif own: eds.append((T.at[q], T.end(q), 'super'))
                    else: eds.append((T.at[q], T.at[q], 'super::'))
                q = r
        q += 1
def move(text, R, new):
    T = Toks(text); L = levels(T)
    for x in (x for _, _, l, _ in L for x in l if x.kw in MACROS):   # its paths mean something else at each use
        if any(T.t[q] in ('super', 'self') and T.t[q + 1] in ('::', ')') for q in range(x.i, x.e)): return text
    a, e, l, path = R.choice(L)
    count, leaf = {}, set()
    for x in l:
        for y in items(T, x.body + 1, T.mate[x.body]) if x.kw == 'extern' and x.body else [x]: count[y.name] = count.get(y.name, 0) + 1
        if x.kw == 'use': leaf |= {T.t[q] for q in range(x.i, x.e) if T.k[q] == 'i' and T.t[q + 1] in (',', '}', ';')}
    def ok(x):
        if x.kw in ('use', 'call') or x.name == 'main' and not path or x.name == '_' or x.kw == 'mod' and not x.body: return False
        if x.kw == 'impl' and any(y.kw == 'call' for y in items(T, x.body + 1, T.mate[x.body])): return False
        if x.kw == 'extern': return x.body and all(count[y.name] == 1 and y.name not in leaf and y.kw != 'call' for y in items(T, x.body + 1, T.mate[x.body]))
        return x.name is None or x.kw in MACROS or count[x.name] == 1 and x.name not in leaf
    at = [i for i, x in enumerate(l) if ok(x)]
    if not at: return text
    i = j = R.choice(at)
    while j + 1 < len(l) and ok(l[j + 1]) and R.random() < .75: j += 1
    run, eds = l[i:j + 1], []
    widen(T, run, eds); deeper(T, run[0].a, run[-1].e, eds)
    use = {}
    for x in run:
        for y in items(T, x.body + 1, T.mate[x.body]) if x.kw == 'extern' else [x]:
            if y.name and y.kw not in MACROS: use.setdefault(text[T.at[y.v]:T.end(y.w - 1)] if y.w > y.v else '', []).append(y.name)
    s, f = T.at[run[0].a], T.end(run[-1].e - 1)
    body = edit(text[:f], eds)[s:]
    m, ma = new(), any(x.kw in MACROS or x.kw == 'mod' and 'macro_use' in T.t[x.a:x.v] for x in run)
    names = [f'{v} use {R.choice(["", "self::"])}{m}::{{{", ".join(n)}}};'.strip() if len(n) > 1 or R.random() < .5 else f'{v} use {m}::{n[0]};'.strip() for v, n in use.items()]
    R.shuffle(names); k = R.randrange(len(names) + 1)
    inner = R.choice(['use super::*;\n', '#[allow(unused_imports)] use super::*;\n']) + body if R.random() < .7 or ma else body + '\nuse super::*;'
    return text[:s] + '\n'.join(names[:k] + ['#[macro_use] ' * (ma or R.random() < .1) + f'mod {m} {{\n{inner}\n}}'] + names[k:]) + text[f:]

# ---- 2. what is off
def junk(R, d=3):
    out = []
    for _ in range(R.randrange(1, 9)):
        r = R.random()
        if r < .25 and d: o, c = R.choice(['()', '[]', '{}']); out.append(o + junk(R, d - 1) + c)
        else: out.append(R.choice(['fn', 'mod x;', '#', '#[cfg(on)]', 'a', '::', '<', '>>', '->', '=>', ';', ';', ',', ',', '|a, b|', '!', '$x', '@', '~', "'a", "'}'", '"} // \\" {"', 'b"(("', '1.5', '0xff_u8', '..=', '...', '/* } ( */', '// } (\n', 'macro_rules! m', '"é漢"']))
    return ' '.join(out)
def gone(R, new):
    """An item for behind a `#[cfg]` that is off."""
    n = new()
    return R.choice([
        lambda: f'{n}! {{ {junk(R)} }}', lambda: f'{n}!({junk(R)});', lambda: f'macro_rules! {n} {{ ($($t:tt)*) => {{ $($t)* }} }}',
        lambda: f'mod {n};', lambda: f'#[path = "no/such/{n}.rs"] pub mod {n};', lambda: f'mod {n} {{ mod missing; #[cfg(fz_on)] mod other; fn f() {{ {n}! {{ {junk(R)} }} }} }}',
        lambda: f'fn {n}<T: Missing<u8, u8>>(x: T) -> <T as Missing>::Out where T: Other<[u8; {{ 1 + 2 }}]> {{ x.y::<Z, W>(|a, b| a, "}}")? }}', lambda: f'fn main(a: B) {{ loop {{ {n}!({junk(R)}) }} }}',
        lambda: f'struct {n}<const N: usize>([u8; {{ N }}], Map<K, (V, V)>);', lambda: f'pub struct {n} {{ a: fn(u8, u8) -> [u8; {{ 1 }}], pub(super) b: B<C, D> }}', lambda: f'enum {n} {{ A(Missing) = 1, B {{ x: Y }} }}',
        lambda: f'impl<A: B<C>> Missing<A> for [u8; {{ 3 }}] {{ type X = Y; fn {n}(self) -> ! {{ nope() }} }}', lambda: f'use missing::{{self, {n}::{{b as c, *}}}};', lambda: f'const {n}: [u8; {{ 2 }}] = {{ [1; 2] }};',
        lambda: f'static {n}: &str = "}} \\" {{";', lambda: f'extern "C" {{ fn {n}(x: Nope, _: ...); }}', lambda: f'trait {n} {{ type A: B; const C: D = {{ 1 }}; fn f() {{ }} }}', lambda: f'type {n}<X> = dyn Fn(X) -> Y;'])()
OFF = ['fz_off', 'any()', 'not(all())', 'false', 'all(fz_on, fz_off)', 'not(any(fz_off, fz_on))', 'fz = "x"', 'fz', 'all(any(), nope = "}")', 'any(fz_off, fz = "", not(fz = "v"),)']
ON = ['fz_on', 'all()', 'not(fz_off)', 'fz = "v"', 'any(fz_off, fz_on)', 'true', 'all(not(fz = "x"), fz = "v",)', 'not(any())']
FLAGS = ['--cfg', 'fz_on', '--cfg', 'fz="v"']
def off(R): p = R.choice(OFF); return f'#[cfg({p})] ' if R.random() < .7 else f'#[cfg_attr({R.choice(ON)}, cfg({p}))] ' if R.random() < .6 else f'#[cfg({R.choice(ON)})] #[allow(unused)] #[cfg({p})] '
def on(R): p = R.choice(ON); return f'#[cfg({p})] ' if R.random() < .7 else R.choice([f'#[cfg_attr({R.choice(OFF)}, cfg({R.choice(OFF)}), nope(1))] ', f'#[cfg_attr({R.choice(ON)}, cfg({p}))] '])
STMTS = ['let x: Missing<u8, u8> = nope(1, |a, b| a);', '{ return nope; }', 'loop { break 5; }', 'nope! { } }', 'if a { b } else if c { d } else { e }', 'match x { A { b, .. } | C(b) => { } _ => 1 }', 'nope();', 'let Some(x) = y else { return };', 'for i in 0..3 { nope(i) }',
    'macro_rules! p { ($($t:tt)*) => { 7 } }', 'macro_rules! nope ( () => { } );', 'nope(|a, b| a as Map<u8, u8>, 1);', 'match x { _ => 1 }?;', 'nope! { a }.b(|c, d| c);', '&raw const x;', 'union U { a: u8 }', 'fn f(a: B<{ 1 }>) -> C { }', 'use a::{b, c};', 'const X: A<{ 1 }> = { 2 };']
ARMS = ['1 => |a, b| a + b,', '1 if a < b => |a: M<B, C>, d| -> M<B, C> { d },', '1 => match x { _ => |a, b| a }.c,', 'A { a, .. } | B(a, _) => { a }', '1 => x as M<B, C>,', '1 => { a } ']
def blocks(R, new):
    """A module where blocks have items of their own, some of them only once it is known what the macros make: more modules without a name, all before the files that follow."""
    n, m = new(), new(); d = f'macro_rules! {m} {{ ($b:block) => {{ {{ {R.choice(["const fn f() -> i32", "fn f() -> i32", "use self::g as h; fn f() -> i32"])} $b f() }} }} }} '
    l = [R.choice([f'{m}!({{ 3 }})', '{ fn f() -> i32 { 1 } f() }', f'{{ const C: i32 = {m}!({{ 4 }}); C }}', f'{m}!({{ struct S(i32); S(5).0 }})', '{ 2 }']) for _ in range(R.randrange(1, 5))]
    l = [x if 'const C' not in x or 'const fn' in d else '{ 2 }' for x in l]
    return f'#[allow(unused)] mod {n} {{ {d}pub fn g() -> i32 {{ {" + ".join("(" + x + ")" for x in l)} }} pub mod {new()} {{ pub fn f() -> i32 {{ super::g() }} }} }}' + R.choice([' ', '\n'])
def cfgs(text, R, new, rate):
    T, eds = Toks(text), []
    for a, e, l, _ in levels(T):
        for x in l:
            p = T.at[x.a]
            if R.random() < rate: eds.append((p, p, off(R) + gone(R, new) + R.choice(['\n', ' '])))
            elif x.kw != 'call' and R.random() < rate: eds.append((p, p, on(R)))
            if R.random() < rate / 4: eds.append((p, p, blocks(R, new)))
            if x.kw == 'fn' and x.body and T.t[x.body + 1:x.body + 3] != ['#', '!'] and R.random() < rate:
                s = R.choice(STMTS); s = f'nope! {{ {junk(R)} }}' if s.startswith('nope!') else s
                s = f' #[cfg({R.choice(OFF)})] {s} ' if R.random() < .7 else f' match 0 {{ #[cfg({R.choice(OFF)})] {R.choice(ARMS)} {R.choice(["", on(R)])}_ => {{}} #[cfg({R.choice(OFF)})] {R.choice(ARMS)} }} '
                eds.append((T.end(x.body), T.end(x.body), s))
        if l and R.random() < rate: p = T.end(l[-1].e - 1); eds.append((p, p, '\n' + off(R) + gone(R, new)))
    return edit(text, eds)

# ---- 3. modules move into files
class Files:
    def __init__(s, R, new, rate): s.R, s.new, s.rate, s.files, s.used, s.dirs = R, new, rate, {}, {'main.rs'}, set()
    def free(s, *ps): return not any(os.path.normpath(p).lower() in s.used for p in ps)
    def take(s, *ps): s.used |= {os.path.normpath(p).lower() for p in ps}
    def write(s, path, text):
        R = s.R; b = text
        if not b.endswith('\n') and R.random() < .5: b += '\n'
        r = R.random()
        if r < .1: b += R.choice(['// the end }', '/* } */', '// {\n'])
        elif r < .25: b = b.rstrip()
        if R.random() < .1: b = b.replace('\r\n', '\n').replace('\n', '\r\n')
        b = b.encode()
        s.files[path] = b'\xef\xbb\xbf' + b if R.random() < .1 else b
    def cut(s, text, here, kids, inline, top=False):
        """`here`: directory for `#[path]`; `kids`: that for `mod x;`; inline: the text is that of an inline module."""
        R = s.R; T = Toks(text); eds = []
        l = items(T, 0, len(T.t))
        for x in l:
            if x.kw != 'mod' or not x.body: continue
            inner = text[T.end(x.body):T.at[T.mate[x.body]]]
            head, a, e = text[T.at[x.v]:T.at[x.body]].rstrip(), T.at[x.v], T.end(x.e - 1)
            if R.random() > s.rate:   # stays, maybe with a directory of its own
                d, p = os.path.join(kids, x.name), ''
                if R.random() < .15: n = R.choice([s.new(), 'fz_d/' + s.new(), '.']); p = s.path(n); d = os.path.join(here, n)
                eds.append((a, e, f'{p}{head} {{{s.cut(inner, d, d, True)}}}')); continue
            f, g = os.path.join(kids, x.name + '.rs'), os.path.join(kids, x.name, 'mod.rs')
            if R.random() < .25 or not s.free(f, g):
                n = R.choice(['', '', 'fz_d/', './', 'fz_d/../', '../', 'a b/']) + s.new() + R.choice(['.rs', '.rs', '.txt', ''])
                if n.startswith('../') and here.count('/') == 0: n = n[3:]
                p = os.path.join(here, n); s.dirs |= {here, os.path.join(here, 'fz_d')}
                if s.free(f, g) and R.random() < .3: s.take(f, g); s.files[f] = junk(R).encode() + b' }'   # a decoy
                s.take(p); d = os.path.dirname(p); s.write(p, s.cut(inner, d, d, False)); eds.append((a, e, s.path(n) + head + ';')); continue
            s.take(f, g)
            if R.random() < .5: s.write(f, s.cut(inner, kids, os.path.join(kids, x.name), False))
            else: d = os.path.join(kids, x.name); s.write(g, s.cut(inner, d, d, False))
            t = head + ';'
            # a macro may make it, if nothing depends on the order of macros
            if 'macro' not in text and 'macro' not in inner and R.random() < .3: t = f'fz_items! {{ {t} }}'
            eds.append((a, e, t))
        return edit(text, eds)
    def path(s, n):
        q = n.replace('.', '\\x2e', 1) if s.R.random() < .05 else n
        return s.R.choice([f'#[path = "{q}"] '] * 3 + [f'#[cfg_attr({s.R.choice(ON)}, path = "{q}")] ', f'#[cfg_attr({s.R.choice(OFF)}, path = "nowhere.rs")] #[cfg_attr({s.R.choice(ON)}, allow(unused), path = "{q}")] '])

def tree(src, seed, flat):
    R = random.Random(seed); c = [0]
    def new(): c[0] += 1; return f'fz{c[0]}'
    text = src.replace('\r\n', '\n')
    for _ in range(R.choice([0, 1, 1, 2, 3, 5, 8, 12])): text = move(text, R, new)
    rate = R.choice([0, 0, .05, .2, .5])
    if rate: text = cfgs(text, R, new, rate)
    F = Files(R, new, 0 if flat else R.choice([.3, .7, 1, 1]))
    if flat: F.files['main.rs'] = text.encode(); return F
    text = F.cut(text, '', '', False)
    if 'fz_items!' in text or any(b'fz_items!' in b for b in F.files.values()):
        T = Toks(text); l = items(T, 0, len(T.t)); p = T.at[l[0].a]   # behind inner attributes
        text = text[:p] + 'macro_rules! fz_items { ($($i:item)*) => { $($i)* } }\n' + text[p:]
    F.write('main.rs', text); return F
def narrow(F, R):
    """Takes away or narrows one visibility somewhere."""
    at = []
    for f, b in F.files.items():
        if f != 'main.rs' and f not in F.used and os.path.normpath(f).lower() not in F.used: continue
        try: T = Toks(b.decode())
        except Exception: continue   # a decoy
        at += [(f, T.at[i], T.end(vis(T, i) - 1), T.text) for i in range(len(T.t)) if T.t[i] == 'pub']
    if not at: return False
    f, a, e, t = R.choice(at); r = R.random()
    F.files[f] = (t[:a] + ('' if r < .7 else 'pub(self)' if r < .8 else 'pub(super)' if r < .95 else 'pub') + t[e:]).encode(); return True

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
def run(cmd, t=20, cwd=None):
    try: r = subprocess.run(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=t, cwd=cwd); return r.returncode, r.stdout, r.stderr.decode(errors='replace')
    except subprocess.TimeoutExpired: return 'timeout', b'', ''
RUSTC = ['rustc', '--edition', '2021', '-A', 'warnings', '-A', 'arithmetic_overflow', '-A', 'unconditional_panic', '-C', 'debug-assertions=on']
def build(cc, f, out, more=[]):
    c = run((RUSTC if os.path.basename(cc) == 'rustc' else [cc]) + [f, '-o', out] + FLAGS + more, 60 if cc == 'rustc' else 10)
    if c[0] != 0: return ('no', c[0], c[2])
    # On Linux abort() loses what is still in the buffer of stdout.
    r = run((['stdbuf', '-o0'] if sys.platform == 'linux' and os.path.basename(cc) == 'rustc' else []) + [out], 10); return ('runs', 101 if r[0] == -6 else r[0], r[1])
def why(c): return next((l for l in c[2].splitlines() if 'error' in l or 'panicked' in l), str(c[1])) if c[0] == 'no' else f'ends with {c[1]}, prints {c[2][:60]}'
BASE, LOCK = {}, threading.Lock()
def base(a, f):
    """(name, text, what the one-file version prints), or None if it cannot be used."""
    with LOCK: l = BASE.setdefault(f, [threading.Lock(), 0])
    with l[0]:
        if l[1] != 0: return l[1]
        s = open(f).read(); l[1] = None
        if re.search(r'\b(line|column|file|module_path)!|#\[path|size_of_val|\bmacro_rules! \w+ \{[^}]*\bmod\b', s): return None   # these depend on where they stand
        n = f'{a.tmp}/b{a.files.index(f)}'; r = build(a.cc, f, n)
        if os.path.exists(n): os.remove(n)
        if r[0] == 'runs' and r[1] in (0, 101): l[1] = os.path.relpath(f, ROOT) if f.startswith(ROOT) else f, s, r[1:]
        else: print('not used:', f, why(r))
        return l[1]
def one(a, seed):
    if time.time() > a.stop: return 'not run', ''
    R = random.Random(seed * 7919); f = R.choice(a.mods if a.mods and R.random() < .4 else a.files); b = base(a, f)
    if not b: return 'not usable', ''
    name, src, want = b
    top = f'{a.tmp}/f{seed}'; shutil.rmtree(top, ignore_errors=True)
    d = top + '/1/2/3/4/5/6/7/8'   # `../` may lead out of the tree, but not to that of another seed
    F = tree(src, seed, a.flat)
    if a.vis and not narrow(F, R): return 'nothing to narrow', ''
    for x in F.dirs: os.makedirs(os.path.join(d, x), exist_ok=True)
    for f, b in F.files.items(): p = os.path.join(d, f); os.makedirs(os.path.dirname(p), exist_ok=True); open(p, 'wb').write(b)
    f, j = d + '/main.rs', [] if a.cc == 'rustc' else ['-j', str(1 + seed % 8)]
    def done(k, m=''):
        if not a.keep and k != 'FAIL': shutil.rmtree(top, ignore_errors=True)
        return k, (f'{d}/main.rs -s {seed} (from {name}): {m}' if k == 'FAIL' else m)
    c = build(a.cc, f, d + '/a.out', j)
    if a.vis:
        r = build('rustc', f, d + '/r.out')
        if c[0] == 'no' and c[1] != 1: return done('FAIL', f'status {c[1]} {why(c)}')
        if r[0] == 'no' and not re.search(r'^error\[E0(603|616|624|451|364|365|423|532|425|433|432|412|599|659|446)\]|^error: .*(private|inaccessible|macro)', r[2], re.M): return done('invalid', why(r))
        # On wasm an abort of rustc's program loses what stdout still held.
        if c[0] == r[0] and (c[0] == 'no' or c[1:] == r[1:] or c[1] == r[1] == 101 and c[2].startswith(r[2])): return done('both reject' if c[0] == 'no' else 'both accept')
        # rustc finds the imports in `pub(in crate::a)` only if a macro made the item (SPEC 4.5); we always do.
        if c[0] == 'runs' and r[0] == 'no' and re.search(r'^error\[E0(433|578)\].*\n *--> .*\n *\|\n.*pub\(in', r[2], re.M): return done('rustc cannot tell')
        return done('FAIL', f'rustc: {why(r)}; compiler: {why(c)}')
    if c[0] == 'runs' and c[1:] == want and not (a.rustc and seed % a.rustc == 0 and a.cc != 'rustc'): return done('ok')
    if a.cc != 'rustc':
        r = build('rustc', f, d + '/r.out')
        if r[0] == 'no' or r[1:] != want: return done('invalid', why(r))
        if c[0] == 'runs' and c[1:] == want: return done('ok')
    return done('FAIL', why(c))
if __name__ == '__main__':
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter); A = ap.add_argument
    A('--cc', required=True); A('-n', type=int, default=1000); A('-s', type=int, default=1); A('-j', type=int, default=4); A('-t', type=float, default=50); A('--rustc', type=int, default=20)
    A('--flat', action='store_true'); A('--vis', action='store_true'); A('--gen'); A('--of', type=lambda x: x.split(',')); A('--tmp'); A('--keep', action='store_true'); A('-v', action='store_true'); A('files', nargs='*')
    a = ap.parse_args(); own = not a.tmp; a.tmp = a.tmp or tempfile.mkdtemp(prefix='filefuzz-'); os.makedirs(a.tmp, exist_ok=True); a.stop = time.time() + a.t
    files = a.files or a.of and made.files(a.of, a.s, a.tmp) or sorted(f for d in ('run', 'run_tier1', 'run_generics', 'run_traits', 'run_closures', 'run_drop', 'run_macros', 'spec_traits', 'spec_closures', 'spec_drop', 'spec_macros', 'spec_privacy', 'run_privacy') for f in glob.glob(f'{ROOT}/tests/{d}/*.rs'))
    if a.gen:
        for i, p in enumerate(['', '--profile generics', '--profile traits', '--profile real --closures --drop', '--profile real']):
            f = f'{a.tmp}/gen{i}.rs'; r = run([a.gen, '--lines', '300', '--seed', str(i + 1), *p.split()] , 20)
            if r[0] == 0: open(f, 'wb').write(r[1]); files.append(f)
            else: print('no program from', p, r[2][:100])
    # Few programs have modules and restricted visibilities, which is what moves can break: they get 40% of the seeds.
    a.mods = [f for f in files if re.search(r'^\s*(pub |pub\(.*\) )?mod \w+ \{|pub\(in', open(f).read(), re.M)]
    a.files, n, whys = files, {}, {}
    with ThreadPoolExecutor(a.j) as ex:
        print(len(files), 'programs', flush=True)
        for k, m in ex.map(lambda s: one(a, s), range(a.s, a.s + a.n)):
            n[k] = n.get(k, 0) + 1
            if k == 'FAIL': print(m[:400], flush=True)
            if k == 'invalid': whys[m[:90]] = whys.get(m[:90], 0) + 1
    if a.v: print('\n'.join(f'{v:5} {k}' for k, v in sorted(whys.items(), key=lambda x: -x[1])[:25]))
    print(n)
    if own and not a.keep and not n.get('FAIL'): shutil.rmtree(a.tmp, ignore_errors=True)
    sys.exit(1 if n.get('FAIL') or not n.get('ok') else 0)
