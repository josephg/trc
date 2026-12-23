#!/usr/bin/env python3
"""realcore.py COMPILER [RUST] [--crate core|alloc|std] [--out DIR] [--on DIR] [--max N] [-v] : what stops the real library?
Works on a copy of RUST/library (default: the one of the installed rustc, component rust-src) in DIR, never on the original. First come rewrites (RULES): each takes a feature out of the text where that leaves the rest
as it was, and is counted. Then the compiler is asked again and again; the item at the place of an error is blanked, and counted under the reason, which is the message without its names.
If a name is missing that was blanked before, the reason is that of the first. Lines stay where they are. At the end: reasons by items and files, and what is left compiles.
`--without TEXT`: leaves out the rules with TEXT in their names (several: with | between them; `.` for all).
`--on`: where a run for core has left its library, for the others; `--flags`: more options of the compiler, such as `--extern`."""
import bisect, collections, os, re, shutil, subprocess, sys, time
os.environ['RUSTUP_AUTO_INSTALL'] = '0' # some crates have a rust-toolchain.toml: rustup would download what it names
a = sys.argv[1:]
def opt(n, d=None):
    if n not in a: return d
    i = a.index(n); v = a[i + 1]; del a[i:i + 2]; return v
crate, out, most, on, more = opt('--crate', 'core'), opt('--out'), int(opt('--max', '20000')), opt('--on'), opt('--flags', '').split(); limit = float(opt('--time', '1e9'))
verbose = '-v' in a and not a.remove('-v'); without = opt('--without', '')
cc, rust = os.path.abspath(a[0]), os.path.expanduser(a[1]) if a[1:] else subprocess.run(['rustc', '--print', 'sysroot'], stdout=subprocess.PIPE, text=True).stdout.strip() + '/lib/rustlib/src/rust'
assert out and not os.path.exists(out), '--out must name a new directory'
LEX = re.compile(r'''(?P<c>//[^\n]*|/\*(?:[^*]|\*(?!/))*\*/)|(?P<s>\b(?:b|c)?r(?P<h>#*)"(?s:.*?)"(?P=h)|(?:\b[bc])?"(?:[^"\\]|\\(?s:.))*"|(?:\bb)?'(?:[^'\\\n]|\\x..|\\u\{[^}]*\}|\\.)')|(?P<b>[()\[\]{}])|'(?=[a-zA-Z_])''')
class File:
    def __init__(s, path): s.path = path; s.text = re.sub(r'(?m)^(\s*)//[/!]', r'\1// ', open(path, encoding='utf8').read()); s.look()
    def look(s):
        """`mask`: the text with comments and strings blank. `pair`: brackets."""
        t = s.text; m = list(t); s.pair, st = {}, []
        for x in LEX.finditer(t):
            if x.lastgroup == 'b' or x.group('b'):
                c, i = x.group('b'), x.start()
                if c in '([{': st.append(i)
                elif st: o = st.pop(); s.pair[o] = i; s.pair[i] = o
            elif x.group('c') or x.group('s'):
                for i in range(x.start(), x.end()):
                    if t[i] != '\n': m[i] = ' ' if x.group('c') else '~'
        s.mask = ''.join(m); s.lines = [0] + [i + 1 for i, c in enumerate(t) if c == '\n']; s.opens = sorted(i for i in s.pair if t[i] in '([{')
    def save(s): open(s.path, 'w', encoding='utf8').write(s.text)
    def docs(s, i):
        """`i`, or where the comments above an item there start."""
        while True:
            a = s.text.rfind('\n', 0, i); b = s.text.rfind('\n', 0, max(a, 0)) + 1
            if a < 0 or s.text[a:i].strip() or not s.text[b:a].strip().startswith('//'): return i
            i = b
    def blank(s, i, j):
        i = s.docs(i)
        f = lambda t: t[:i] + re.sub(r'[^\n]', ' ', t[i:j]) + t[j:]
        s.text, s.mask = f(s.text), f(s.mask)
        for o in [o for o in s.pair if i <= o < j]: del s.pair[o]
        s.opens = [o for o in s.opens if not i <= o < j]
    def around(s, i):
        """The brackets around `i`, from the inside."""
        r, k = [], bisect.bisect_right(s.opens, i)
        for o in reversed(s.opens[:k]):
            if s.pair[o] >= i and o != i: r.append(o)
        return r
    def item(s, i):
        """The smallest item with `i`: start (with attributes), end, its first words."""
        for o in s.around(i) + [-1]:
            if o >= 0 and s.text[o] != '{': continue
            lo, hi = o + 1, s.pair[o] if o >= 0 else len(s.text)
            if o >= 0 and not re.search(r'\b(impl|trait|mod|extern)\b[^;{}]*$|=>\s*$', s.mask[max(0, o - 3000):o]): continue
            p = lo
            while p < hi:
                while p < hi and s.mask[p].isspace(): p += 1
                while (x := re.compile(r'#!\[' + A + r'\]\s*').match(s.mask, p)): p = x.end()
                q = p; eq = False
                while q < hi:
                    c = s.mask[q]
                    if c in '([{':
                        e = s.pair[q]
                        if c == '{' and s.mask[p:q].rstrip()[-1:] != '=' and not eq and not re.search(r'\buse\b[^;{}]*$', s.mask[p:q]): q = e + 1; break
                        q = e
                    elif c == '=' and s.mask[q - 1] not in '<>!=' and s.mask[q + 1] not in '=>' and not re.search(r'\b(?:trait|impl|struct|enum|union|fn)\b', s.mask[p:q]): eq = True
                    elif c == ';': q += 1; break
                    q += 1
                if q >= hi: q = hi
                if p <= i < q:
                    head = re.sub(r'#!?\[(?:[^\[\]]|\[(?:[^\[\]]|\[[^\[\]]*\])*\])*\]', ' ', s.mask[p:q])
                    m = re.search(r'\b(macro_rules!|fn|struct|enum|union|trait|impl|type|const(?!\s+(?:unsafe\s+)?(?:fn|impl|trait))|static|mod|use|macro|extern)\s*(?:mut\s+)?(<[^{;]*|[^{;(<=:]*)', head)
                    if m or o < 0 or re.match(r'\s*(?:\w+::)*\w+\s*!', head): return p, q, (m.group(1), ' '.join(m.group(2).split())[:80]) if m else ('?', head.strip()[:60])
                    break
                p = max(q, p + 1)
        return None
files = {}
def file(p):
    p = os.path.normpath(p)
    if p not in files: files[p] = File(p)
    return files[p]

# (name, pattern in the masked text, replacement; or a fn from a match to one). Applied to all files that are part of the crate.

A = r'(?:[^\[\]]|\[(?:[^\[\]]|\[[^\[\]]*\])*\])*'
def attr(n): return rf'#!?\[\s*(?:{n})\b{A}\]'
src = f'{out}/library'; root = f'{src}/{crate}/src/lib.rs'
SRC = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../core/src/')
LANGS = re.search(r'\nlangs! \{(.*?)\n\}', open(SRC + 'glob.rs').read(), re.S)
LANGS = set(re.findall(r'"(\w+)"', LANGS.group(1))) if LANGS else set()
langs = collections.Counter()
def lang(m, f):
    n = re.search(r'"(\w+)"', f.text[m.start():m.end()]); n = n.group(1) if n else '?'
    if n in LANGS: return None
    langs[n] += 1; return ''
A2 = r'\[(?:[^\[\]]|\[[^\[\]]*\])*\]'
def whole(m, f):
    """The item with this is blanked."""
    p, q, (what, name) = f.item(m.start()); n = re.match(r'\w+', name)
    if n and what not in ('impl', 'use') and not re.match('[A-Z]', n.group()): dropped.setdefault(n.group(), (RULE[0], n.group()))
    return f.docs(p), q, ''
def sizes(m, f):
    """Not for `Self` of a trait, which needs no size unless it says so, nor for associated types."""
    b = f.mask[max(0, m.start() - 300):m.start()]; b = b[max(b.rfind(c) for c in ';{}') + 1:]; d = b.count('<') - b.count('->') - (b.count('>') - b.count('->'))
    return '' if re.search(r'\b(?:trait|type)\s', b) and d <= 0 else '?Sized'
ASYNC = """use crate::future::Future; use crate::marker::Tuple;
#[lang = "async_fn_once"] pub trait AsyncFnOnce<Args: Tuple>: FnOnce<Args, Output: Future<Output = <Self as AsyncFnOnce<Args>>::Output>> { type Output; }
#[lang = "async_fn_mut"] pub trait AsyncFnMut<Args: Tuple>: AsyncFnOnce<Args> + FnMut<Args> {}
#[lang = "async_fn"] pub trait AsyncFn<Args: Tuple>: AsyncFnMut<Args> + Fn<Args> {}
impl<A: Tuple, F: ?Sized + FnOnce<A, Output: Future>> AsyncFnOnce<A> for F { type Output = <<F as FnOnce<A>>::Output as Future>::Output; }
impl<A: Tuple, F: ?Sized + FnMut<A, Output: Future>> AsyncFnMut<A> for F {}
impl<A: Tuple, F: ?Sized + Fn<A, Output: Future>> AsyncFn<A> for F {}
"""
RULES = [
    ('files with documentation', r'\binclude!\(~+\);', ''),
    ('portable-simd', r'\bmod\s+(?:core_simd|simd)\b\s*(?=[;{])', lambda m, f: None if f.path.endswith('/intrinsics/mod.rs') else whole(m, f)),
    ('lang items with another name here', attr('lang'), lambda m, f: next(('#[lang = "' + v + '"]' for k, v in dict(eq='partial_eq').items() if f'"{k}"' in f.text[m.start():m.end()]), None)),
    ('lang items that only our core has', r'\bpub\s+(?:const\s+)?(?:trait|enum)\s+(Debug|Default|Hash|Eq|Ord|IntoIterator|Result)\b', lambda m, f: f'#[lang = "{dict(IntoIterator="into_iterator", Eq="eq").get(m[1], m[1])}"] ' + m[0]),
    ('lang items that derust does not know', attr('lang'), lang),
    ('`PointeeSized` and `MetaSized` in bounds: `?Sized`', r'(?:(?<=[^:]:)|(?<=\+))\s*(?P<x>(?:marker::)?(?:PointeeSized|MetaSized)\b)', sizes),
    ('pattern types: `Option<NonZero<T>>` is not as large as `T`', r'(?<=-> Option<Self> \{\n)\s*unsafe \{ intrinsics::transmute_unchecked\(n\) \}|(?<=\n)        unsafe \{ intrinsics::transmute_unchecked\(n\) \}', 'let p = &raw const n as *const u8; let (mut i, mut z) = (0, true); while i < size_of::<T>() { if unsafe { *p.add(i) } != 0 { z = false; } i += 1; } if z { None } else { Some(unsafe { intrinsics::transmute_unchecked(n) }) }'),
    ('pattern types: impls for them', r'\bimpl<T: (?P<n>DispatchFromDyn)<U>, U> (?P=n)<pattern_type!', whole),
    ('pattern types: impls for them', r'(?:(?<=for )|(?<=\} ))pattern_type!\(\*(const|mut) T is !null\)', lambda m, f: f'fn(*{m[1]} T)'),
    ('pattern types', r'(?:\bcrate::(?:pat::)?)?\bpattern_type!\s*\(\s*([^()]*?)\s+is\s[^()]*\)', lambda m, f: f.text[m.start(1):m.end(1)]),
    ('f16, f128: their modules', r'\bmod\s+(?=(?:f16|f128|avx512fp16|avxneconvert)\s*;)|\buse self::(?=(?:avx512fp16|avxneconvert)::)', whole),
    ('f16, f128: their modules', r'(?<=\n)    f(?:16|128) => (?=\{ (?:\w+::)*\w+\(x)', lambda m, f: (m.start(), f.pair[m.end()] + 1, '')),
    ('code for processors, which needs `core::arch`', r'\btarget_arch(?=\s*=\s*~|\s*=>)', lambda m, f: 'target_none' if f.path.endswith(('/hint.rs', '/slice/ascii.rs', '/str/pattern.rs')) else None),
    ('what drops a box and what is in it', r'\bunsafe impl<#\[may_dangle\] T: \?Sized, A: Allocator> Drop for Box<T, A>', lambda m, f: '#[lang = "box_drop"] trait BoxDrop { fn whole(&mut self); } impl<T: ?Sized, A: Allocator> BoxDrop for Box<T, A> { fn whole(&mut self) { unsafe { ptr::drop_in_place(self.0.as_ptr()); Drop::drop(self); ptr::drop_in_place(&mut self.1); } } } ' + m[0]),
    ('names in backtraces: they need gimli and object, and these memchr with `core::arch`', r'\bany\(not\(backtrace_in_libstd\), feature = ~+\)', lambda m, f: 'not(backtrace_in_libstd)' if f.path.endswith('symbolize/mod.rs') else None),
    ('`AsyncFn` and its like: rustc knows what implements them, here impls say it', r'(?s)\A.*\Z', lambda m, f: ASYNC if f.path.endswith('/core/src/ops/async_function.rs') else None),
    ('`AsyncFn` and its like: rustc knows what implements them, here impls say it', r'\bimpl<[^{;]*>\s+(?=AsyncFn(?:Once|Mut)?<\w+>\s+for\s+(?:Box|SyncView)<)', lambda m, f: (m.start(), f.pair[f.mask.index('{', m.end())] + 1, '')),
    ('extern types', r'(?:\bunsafe\s+)?\bextern\s+(?:~+\s*)?\{\s*((?:#\[' + A + r'\]\s*)*(?:pub(?:\([^)]*\))?\s+)?)type\s+(\w+)\s*;\s*\}', lambda m, f: f'{m[1]}struct {m[2]};'),
]
# On wasm `core::arch` is there without vectors and atomics, and `core::simd` is not.
wasm = any('wasm' in x for x in more)
RULES = [r for r in RULES if wasm or r[0] != 'portable-simd' and not r[0].startswith('code for processors')]
if without: RULES = [r for r in RULES if not re.search(without, r[0])]
used, RULE, dropped = collections.defaultdict(lambda: [0, set()]), [''], {}
def rules(f):
    for name, pat, rep in RULES:
        n = 0; out, at = [], 0; RULE[0] = name
        for m in re.finditer(pat, f.mask):
            (i, j), new = m.span('x') if 'x' in m.re.groupindex else m.span(), rep(m, f) if callable(rep) else rep
            if isinstance(new, tuple): i, j, new = new
            if i < at: continue
            if new is None: continue
            out += [f.text[at:i], new, '\n' * (f.text.count('\n', i, j) - new.count('\n'))]; at = j; n += 1
        if n: f.text = ''.join(out) + f.text[at:]; f.look(); used[name][0] += n; used[name][1].add(f.path)

os.makedirs(out); shutil.copytree(f'{rust}/library', src, ignore=shutil.ignore_patterns('target', 'tests', 'benches', 'testsuite'), symlinks=True)
for d, _, l in [x for c in [crate] + ['backtrace'] * (crate == 'std') for x in os.walk(f'{src}/{c}/src')]:
    for n in l:
        if n.endswith('.rs'): f = file(f'{d}/{n}'); rules(f); f.save()
# `core::arch`, when a caller leaves the rule for it out: what has numbers of 16 or 128 bits goes at once.
if crate == 'core':
    RULES = [('f16, f128 in core_arch', r'\b(?!\w*(?:extract|insert|perm2|permute2|broadcast)f128)\w*(?:float16|f16|f128)\w*|\b(?:mod|use self::)\s*(?:avx512fp16|avxneconvert)\b', lambda m, f: whole(m, f) if f.item(m.start()) else None)]
    if wasm:
        there = lambda m, f: whole(m, f) if f.path.endswith('/wasm32/mod.rs') else None
        RULES += [('vectors and atomics on wasm', r'\b(?:mod|use self::)\s*(?:simd128|relaxed_simd|atomic)\b', there),
                  ('the memory of wasm', r'\bunsafe extern ~+ \{[^}]*\}', lambda m, f: 'unsafe extern "C" { #[link_name = "__memory_grow"] fn llvm_memory_grow(pages: usize) -> usize; #[link_name = "__memory_size"] fn llvm_memory_size() -> usize; }' if f.path.endswith('/wasm32/memory.rs') else None),
                  ('the memory of wasm', r'(?<=llvm_memory_grow\()MEM, |(?<=llvm_memory_size\()MEM(?=\))', '')]
    for d, _, l in os.walk(f'{src}/stdarch/crates/core_arch/src'):
        for n in l:
            if n.endswith('.rs'): f = file(f'{d}/{n}'); rules(f); f.save()
# `core::simd` likewise: what names f16 there.
if crate == 'core' and 'portable-simd' not in [r[0] for r in RULES]:
    RULES = [('f16 in portable-simd', x, '') for x in (r'\bf16 = \{[^}]*\}', r'\bunsafe impl Simd(?:Element|Cast) for f16 \{[^}]*\}', r'\bf16 \{[^}]*\},', r'\bf16,(?= f32)', r'\bpub use super::\{f16x1[^;]*;', r'\bimpl<const N: usize> Neg for Simd<f16, N>', r'\bfrom_transmute! \{ unsafe f16\w* => \w+ \}', r'\btuple!\(f16[^;]*;')]
    for d, _, l in os.walk(f'{src}/portable-simd/crates/core_simd/src'):
        for n in l:
            if n.endswith('.rs'): f = file(f'{d}/{n}'); rules(f); f.save()
if crate == 'core': f = file(f'{src}/core/src/prelude/mod.rs'); f.text += '\npub use self::rust_2024::*;\n'; f.look(); f.save(); f = file(f'{src}/core/src/lib.rs'); f.text += '\npub struct DynAny;\n'; f.look(); f.save()
shutil.copytree(src, f'{out}/before')
flags = [x for n, t in dict(char='i8', short='i16', int='i32', long='i64', longlong='i64', float='f32', double='f64').items() for x in ('--cfg', f'target_c_{n}="{t}"')] + ['--cfg', 'target_has_atomic', '--cfg', 'target_has_atomic_load_store', '--no-core', '--library', *more] if crate == 'core' else ['--library', '--image', f'{on or out}/libcore', *more]
def ask(emit=False):
    try: r = subprocess.run([cc, '--crate-type', 'lib', '--crate-name', crate, '--edition', '2024', *flags, root, '-o', f'{out}/lib{crate}'], capture_output=True, text=True, timeout=30)
    except subprocess.TimeoutExpired: return 'hangs', []
    return r.returncode, re.findall(r'error: (.*)\n --> (.*?):(\d+):(\d+)', r.stderr) or r.stderr[:500]
impls = {}
log, tops = [], collections.defaultdict(lambda: [0, 0])
NAME = re.compile(r'`[^`]*`')
def kind(msg): return msg if re.search(r'attribute|feature|derive|ABI|repr|^expected|^unexpected|^unsupported', msg) else NAME.sub('`_`', msg)
start, steps, last = time.time(), 0, None
while steps < most and time.time() - start < limit:
    code, errs = ask(); steps += 1
    if code == 0: print('compiles'); break
    if isinstance(errs, str): print('stops:', code, errs); break
    if own := [e for e in errs if e[1] == '<runtime>']: print('stops: core/src/lib/intrins.rs:', *own); break
    seen = set(); progress = False
    for msg, path, line, col in errs:
        f = file(path); i = min(f.lines[int(line) - 1] + int(col) - 1, len(f.text) - 1)
        if f.mask[i].isspace() and (path, line) in seen: continue
        it = f.item(i); w = re.compile(r'(?:[ui]128|f(?:16|32|64|128))\b').match(f.mask, i)
        if w: # an element of a list for a macro: only that
            if any(re.search(r'!\s*$', f.mask[max(0, k - 60):k]) for k in f.around(i)[:2]): it = i, w.end() + (f.mask[w.end()] == ','), ('type in a list', w[0])
        if not it: print('no item:', msg, path, line, col); continue
        p, q, (what, name) = it
        if what == 'use':
            # One name of it.
            o = q0 = i
            while o > p and f.mask[o - 1] not in '{,;' and not re.search(r'\buse\s$', f.mask[p:o]): o -= 1
            while q0 < q and f.mask[q0] not in ',;}': q0 = f.pair[q0] if f.mask[q0] == '{' else q0 + 1
            if f.mask[o - 1] in '{,': p, q = o, q0 + (f.mask[q0] == ',')
            name = ' '.join(f.mask[o:q0].split())
        if (path, p) in seen or not f.mask[p:q].strip(): continue
        seen.add((path, p)); progress = True
        why, names = kind(msg), [n for x in re.findall(r'`([^`]*)`', msg) for n in (re.findall(r'\w+', x) if 'trait bound' in msg else [x.split('::')[-1]])]
        root_ = next((dropped[n] for n in names if n in dropped), None) if re.search(r'cannot find|no (method|associated|field|function|variant)|unresolved|not found|not a member|missing: |trait bound', msg) else None
        if m := re.match(r'the trait bound `(?:&(?:mut )?|\*(?:const|mut) )?(\[?\w*).*: (\w+)[^:]*` is not', msg): root_ = impls.get((m[2], m[1])) or root_
        why, top = root_ or (why, f'{what} {name}'[:70] + ' ' + os.path.relpath(path, src))
        lines = f.text.count('\n', p, q) + 1; items = max(1, len(re.findall(r'\bfn\s+\w', f.mask[p:q])))
        log.append((why, what, name, f'{os.path.relpath(path, src)}:{line}:{col}', items, lines, msg, bool(root_), top)); tops[(top, why)][0] += 1; tops[(top, why)][1] += items
        if verbose: print(f'{steps} {time.time() - start:.0f}s {why[:70]!r} {"(follows) " if root_ else ""}{what} {name} {os.path.relpath(path, src)}:{line} fns {items} lines {lines} at {p}-{q}' + (f' [{msg}]' if root_ or '`_`' in why else ''), flush=True)
        if what == 'use':
            for n in re.findall(r'(\w+)\s*(?=$|[,}])', name): dropped.setdefault(n, (why, top))
        for n in re.findall(r'\b(?:fn|struct|enum|union|trait|type|(?<![*<(])(?<!, )const|static|mod|macro_rules!|macro)\s+(?!dyn|impl|T\b)(\w+)', f.mask[p:q]): dropped.setdefault(n, (why, top))
        if what == 'impl' and (m := re.search(r'(\w+)\s*(?:<[^{;]*?>)?\s+for\s+(?:&\s*(?:\'\w+\s+)?(?:mut\s+)?|\*(?:const|mut)\s+)?(?:\w+::)*(\[?\w*)', f.mask[p:q])): impls.setdefault((m[1], m[2]), (why, top))
        f.blank(p, q); f.save()
    if not progress: print('no progress:', errs[:3]); break
print(f'\n{steps} runs, {time.time() - start:.0f} s')
print('\nRewritten (times, files):')
for n, (k, fs) in sorted(used.items(), key=lambda x: -x[1][0]): print(f'{k:6} {len(fs):4}  {n}')
print('\nlang items:', ' '.join(f'{k}' for k in sorted(langs)))
t = collections.defaultdict(lambda: [0, 0, 0, 0, set(), ''])
for why, what, name, at, items, lines, msg, follows, top in log:
    x = t[why]; x[0] += 1; x[1] += follows; x[2] += items; x[3] += lines; x[4].add(at.split(':')[0]); x[5] = x[5] or f'{what} {name} {at}'
print('\nBlanked: items, of these because of others, fns in them, lines, files, reason, first:')
for w, x in sorted(t.items(), key=lambda x: -x[1][2]): print(f'{x[0]:5} {x[1]:5} {x[2]:6} {x[3]:7} {len(x[4]):4}  {w[:110]}  | {x[5][:120]}')
print('\nWhat pulls the most down: items, fns, what, reason:')
for (n, w), x in sorted(tops.items(), key=lambda x: -x[1][1])[:40]: print(f'{x[0]:5} {x[1]:5}  {n}  | {w[:70]}')
import json; json.dump([list(x) for x in log], open(f'{out}/log.json', 'w'), indent=0) # reason, kind, name, place, fns, lines, message, follows?, root
