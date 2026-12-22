#!/usr/bin/env python3
"""realcore.py COMPILER [RUST] [--crate core|alloc] [--out DIR] [--max N] [-v] : what stops the real library?
Works on a copy of RUST/library (default ~/3rdparty/rust) in DIR, never on the original. First come rewrites (RULES): each takes a feature out of the text where that leaves the rest
as it was, and is counted. Then the compiler is asked again and again; the item at the place of an error is blanked, and counted under the reason, which is the message without its names.
If a name is missing that was blanked before, the reason is that of the first. Lines stay where they are. At the end: reasons by items and files, and what is left compiles."""
import bisect, collections, os, re, shutil, subprocess, sys, time
a = sys.argv[1:]
def opt(n, d=None):
    if n not in a: return d
    i = a.index(n); v = a[i + 1]; del a[i:i + 2]; return v
crate, out, most = opt('--crate', 'core'), opt('--out'), int(opt('--max', '20000')); limit = float(opt('--time', '1e9'))
verbose = '-v' in a and not a.remove('-v')
cc, rust = os.path.abspath(a[0]), os.path.expanduser((a[1:] + ['~/3rdparty/rust'])[0])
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
LANGS = re.search(r'\nlangs! \{(.*?)\n\}', open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../core/src/glob.rs')).read(), re.S)
LANGS = set(re.findall(r'"(\w+)"', LANGS.group(1))) if LANGS else set()
langs, intrinsics = collections.Counter(), collections.OrderedDict()
def lang(m, f):
    n = re.search(r'"(\w+)"', f.text[m.start():m.end()]); n = n.group(1) if n else '?'
    if n in LANGS: return None
    langs[n] += 1; return ''
def intrinsic(m, f):
    i = m.end(); n = re.compile(r'(?s).*?\bfn\s+(\w+)').match(f.mask, i); j = n.end()
    while f.mask[j] not in '{;': j = f.pair[j] if f.mask[j] in '([' else j + 1
    intrinsics[n.group(1)] = f.path; return m.start(), j + 1, f.text[i:j] + ('{ loop {} }' if f.mask[j] == ';' else '{')
def macro2(m, f):
    """`macro n(..) {..}` and `macro n { (..) => {..}, .. }` by macro_rules."""
    o = m.end() - 1; e = f.pair.get(o); t = f.text
    if e is None: return None
    n = m.group('n')
    export, back = '#[macro_export] ', '' if f.path == root else f' pub use {n};'
    if t[o] != '{': b = f.mask.index('{', e); return m.start(), f.pair[b] + 1, f'{export}macro_rules! {n} {{ {t[o:e + 1]} => {t[b:f.pair[b] + 1]} }}{back}'
    out, i, k = [], o + 1, 0
    while i < e:
        c = f.mask[i]
        if c in '([{': out.append(t[i:f.pair[i] + 1]); i = f.pair[i] + 1; continue
        out.append(';' if c == ',' else t[i]); i += 1
    return m.start(), e + 1, f'{export}macro_rules! {n} {{' + ''.join(out) + '}' + back
def whole(m, f):
    """The item with this is blanked."""
    p, q, (what, name) = f.item(m.start()); n = re.match(r'\w+', name)
    if n and what not in ('impl', 'use') and not re.match('[A-Z]', n.group()): dropped.setdefault(n.group(), (RULE[0], n.group()))
    return f.docs(p), q, ''
# Those that derust reads over stay. The others get the name of one of these: macros that take attributes must still match.
IGN = r"rustc_(?!intrinsic\b|builtin_macro|clean|const_stable\b|const_unstable\b|deprecated_safe_2024|diagnostic_item|dummy|no_mir_inline|on_unimplemented|promotable)\w+|marker|unstable_feature_bound|register_tool|lint::\w+|link_section"
BUILTIN = r'(?:Copy|Clone|Drop|Fn|FnMut|FnOnce|Sized)'
def use(m, f):
    """`use` without the traits that derust knows by name."""
    o = m.group(); t = re.sub(r'(?<=[{,\s])(?:\w+::)?' + BUILTIN + r'\s*(?:,|(?=\}))', '', o)
    t = re.sub(r'(?:pub(?:\([^)]*\))?\s+)?use\s+(?:\w+::)*' + BUILTIN + r'\s*;', '', t)
    return f.text[m.start():m.end()] if t == o else t
def raw(m, f):
    x = re.match(r'(b?)r(#*)"(.*)"\2$', f.text[m.start():m.end()], re.S)
    return x and x.group(1) + '"' + x.group(3).replace('\\', '\\\\').replace('"', '\\"') + '"'
NATIVE = 'stringify|concat|line|column|file|module_path|cfg|compile_error|cfg_select'
SELF = r'Send|Sync|Unpin|UnsafeUnpin|Freeze|UnwindSafe|RefUnwindSafe|Pointee|PointeeSized|MetaSized|Tuple|DiscriminantKind|Destruct|FnPtr|BikeshedGuaranteedNoDrop|Unsize|UnsizedConstParamTy|ConstParamTy_'
def holds(m, f):
    e = f.pair[m.end() - 1]; t = f.text[m.start():e + 1]; n = m['n']
    ty = {'Pointee': 'type Metadata = ();', 'DiscriminantKind': 'type Discriminant = isize;'}.get(n, '')
    if n == 'FnPtr': return m.start(), e + 1, t
    if n == 'Unsize': return m.start(), e + 1, t + ' impl<T: ?Sized, U: ?Sized> Unsize<U> for T {}'
    return m.start(), e + 1, t + f' {"unsafe " if "unsafe" in m.group() else ""}impl<T: ?Sized> {n} for T {{ {ty} }}'
RULES = [
    ('raw strings', r'~+(?<!^)', raw),
    ('attributes that change nothing for a right program', r'(?:(?<=\[)|(?<=\[unsafe\())(?P<x>' + IGN + r')(?=[\s(\]=])', 'stable'),
    ('attributes that change nothing for a right program', r'#\[\s*unsafe\(\s*rustc_\w+\s*\)\s*\]', ''),
    ('crate attributes', r'#!\[\s*(?:feature|no_core|stable)\b' + A + r'\]', ''),
    ('cfg_attr', r'#!?\[\s*cfg_attr\b(?!' + A + r'\bpath\b)' + A + r'\]', ''),
    ('files with documentation', r'\binclude!\(~+\);', ''),
    ('stdarch and portable-simd', r'\bmod\s+(?:core_arch|arch|core_simd|simd)\b\s*(?=[;{])', whole),
    ('extern crate self as core', r'extern crate self as core;', ''),
    ('extern crate self as core', r'(?<![\w:$])(?:::)?core(?=::)', 'crate'),
    ('lang items with another name here', attr('lang'), lambda m, f: next(('#[lang = "' + v + '"]' for k, v in dict(partial_eq='eq', eq='Eq', debug='Debug').items() if f'"{k}"' in f.text[m.start():m.end()]), None)),
    ('lang items that only our core has', r'\bpub\s+(?:const\s+)?(?:trait|enum)\s+(Default|Hash|Ord|IntoIterator|Result)\b', lambda m, f: f'#[lang = "{dict(IntoIterator="into_iterator").get(m[1], m[1])}"] ' + m[0]),
    ('prelude_import', attr('prelude_import'), ''),
    ('lang items that derust does not know', attr('lang'), lang),
    ('derive_const', r'(?P<x>\bderive_const)\b', 'derive'),
    ('macros that are built in, by path', r'\b(?:crate|core)::(?=(?:' + NATIVE + r')!)', ''),
    ('macros that are built in, `use`', r'\buse\s+crate::(?:' + NATIVE + r')\s*;', whole),
    ('macros that are built in, as items', attr('rustc_builtin_macro'), whole),
    ('intrinsics', attr('rustc_intrinsic'), intrinsic),
    ('const traits: `const trait`, `impl const`, `const impl`', r'\bconst(?=\s+(?:unsafe\s+)?(?:auto\s+)?(?:trait|impl)\b)|(?<=\bimpl)\s+const\b|(?<=>)\s*const(?=\s+[\w:!&(\[*]+[^;{}=()]*\bfor\b)', ' '),
    ('const traits: `[const] Trait`', r'\[const\]', ''),
    ('safe fn, safe static', r'\bsafe(?=\s+(?:fn|static)\b)', ''),
    ('macros 2.0: `macro`', r'\b(?:pub(?:\([^)]*\))?\s+)?macro\s+(?P<n>\w+)\s*[({]', macro2),
    ('traits that derust knows by name: definition', r'\btrait\s+(?=' + BUILTIN + r'\b)', whole),
    ('traits that derust knows by name: `use`', r'(?:\bpub(?:\([^)]*\))?\s+)?\buse\s[^;]*\b' + BUILTIN + r'\b[^;]*;', use),
    ('traits that derust knows by name: paths', r'\b(?:(?:crate|core|super)::)?(?:marker|ops|clone|function)::(?=' + BUILTIN + r'\b(?!\s*;))', ''),
    ('`?Sized` for associated types', r'\btype\s+\w+(?P<x>\s*:\s*\?\s*Sized)\s*[;=]', ''),
    ('`?Sized` for associated types', r'\btype\s+\w+\s*:[^;=]*?(?P<x>\+\s*\?\s*Sized)\s*[;=]', ''),
    ('pattern types', r'(?:\bcrate::pat::)?\bpattern_type!\s*\(\s*([^()]*?)\s+is\s[^()]*\)', lambda m, f: f.text[m.start(1):m.end(1)]),
    ('ABIs of the library (rust-call, unadjusted, ..)', r'\bextern\s+(?P<s>~+)', lambda m, f: None if f.text[m.start('s'):m.end('s')] in ('"C"', '"system"') else 'extern "C"' if re.match(r'\s*\{', f.mask[m.end():]) else ''),
    ('f16, f128: their modules', r'\bmod\s+(?=(?:f16|f128)\s*;)', whole),
    ('trait aliases', r'\btrait\s+(\w+)(\s*<[^=;{]*>)?\s*=\s*([^;{]*);', lambda m, f: f'trait {m[1]}{m[2] or ""}: {m[3]} {{}}'),
    ('extern types', r'(?:\bunsafe\s+)?\bextern\s+(?:~+\s*)?\{\s*((?:#\[' + A + r'\]\s*)*(?:pub(?:\([^)]*\))?\s+)?)type\s+(\w+)\s*;\s*\}', lambda m, f: f'{m[1]}struct {m[2]};'),
    ('traits that hold by themselves: impls by hand', r'\bimpl\b(?=[^{;]*?\b(?:' + SELF + r')(?:\s*<[^{;]*?>)?\s+for\b)', whole),
    ('traits that hold by themselves (auto traits, Pointee, Tuple ..)', r'\b(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?trait\s+(?P<n>' + SELF + r')\b[^;{]*\{', holds),
    ('`clone_from` in impls of the built-in `Clone`', r'\bfn\s+clone_from\s*(?=\(&mut self)', whole),
    ('lifetimes of associated types', r"\btype\s+\w+(?P<x>\s*<\s*'[^>]*>)\s*[:=;]", ''),
    ('lifetimes of associated types', r"(?:::|<|,\s)(?:Searcher|CallRefFuture|View|ViewMut|Reified)(?P<x><'\w+>)", ''),
    ('async fns', r'\basync(?=\s+(?:unsafe\s+)?fn\b)', whole),
    ('dyn: read as a struct `DynAny`', r"\bdyn\s+(?:for\s*<[^>]*>\s*)?(?:[\w:]+(?:<(?:[^<>]|<[^<>]*>)*>)?(?:\([^()]*\)(?:\s*->\s*[&\w:]+(?:<[^<>]*>)?)?)?)(?:\s*\+\s*(?:'\w+|[\w:]+(?!\w*!)))*", 'crate::DynAny'),
    ('bounds of `Pointee::Metadata`, `Discriminant`', r'\btype\s+(?:Metadata|Discriminant)\s*(?P<x>:[^;]*);', ': Copy'),
    ('unions, read as structs', r'\bunion(?=\s+\w+\s*[<{])', 'struct'),
    ('auto traits', r'\bauto\s+(?=trait\b)', ''),
    ('negative impls', r'\bimpl\b(?=[^{;]*?\s!\s*\w[^{;]*\bfor\b)', whole),
    ('specialization: `default` items', r'\bdefault\s+(?=(?:unsafe\s+|const\s+)*(?:fn|type)\b)', ''),
    ('impl restriction, final fns', r'(?<=\s)impl\s*\((?:crate|self|super|in[^)]*)\)\s+(?=(?:unsafe\s+)?trait)|\bfinal\s+(?=(?:unsafe |const )*fn)', ''),
]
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
for d, _, l in os.walk(f'{src}/{crate}/src'):
    for n in l:
        if n.endswith('.rs'): f = file(f'{d}/{n}'); rules(f); f.save()
if crate == 'core': f = file(f'{src}/core/src/prelude/mod.rs'); f.text += '\npub use self::rust_2024::*;\n'; f.look(); f.save(); f = file(f'{src}/core/src/lib.rs'); f.text += '\npub struct DynAny;\n'; f.look(); f.save()
flags = [x for n, t in dict(char='i8', short='i16', int='i32', long='i64', longlong='i64', float='f32', double='f64').items() for x in ('--cfg', f'target_c_{n}="{t}"')] + ['--no-core'] if crate == 'core' else ['--image', f'{out}/libcore']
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
        if verbose: print(f'{steps} {time.time() - start:.0f}s {why[:70]!r} {"(follows) " if root_ else ""}{what} {name} {os.path.relpath(path, src)}:{line} fns {items} lines {lines}' + (f' [{msg}]' if root_ or '`_`' in why else ''), flush=True)
        if what == 'use':
            for n in re.findall(r'(\w+)\s*(?=$|[,}])', name): dropped.setdefault(n, (why, top))
        for n in re.findall(r'\b(?:fn|struct|enum|union|trait|type|(?<![*<(])(?<!, )const|static|mod|macro_rules!|macro)\s+(?!dyn|impl|T\b)(\w+)', f.mask[p:q]): dropped.setdefault(n, (why, top))
        if what == 'impl' and (m := re.search(r'(\w+)\s*(?:<[^{;]*?>)?\s+for\s+(?:&\s*(?:\'\w+\s+)?(?:mut\s+)?|\*(?:const|mut)\s+)?(?:\w+::)*(\[?\w*)', f.mask[p:q])): impls.setdefault((m[1], m[2]), (why, top))
        f.blank(p, q); f.save()
    if not progress: print('no progress:', errs[:3]); break
print(f'\n{steps} runs, {time.time() - start:.0f} s')
print('\nRewritten (times, files):')
for n, (k, fs) in sorted(used.items(), key=lambda x: -x[1][0]): print(f'{k:6} {len(fs):4}  {n}')
print('\nlang items:', ' '.join(f'{k}' for k in sorted(langs)), '\n\nintrinsics:', ' '.join(sorted(intrinsics)))
t = collections.defaultdict(lambda: [0, 0, 0, 0, set(), ''])
for why, what, name, at, items, lines, msg, follows, top in log:
    x = t[why]; x[0] += 1; x[1] += follows; x[2] += items; x[3] += lines; x[4].add(at.split(':')[0]); x[5] = x[5] or f'{what} {name} {at}'
print('\nBlanked: items, of these because of others, fns in them, lines, files, reason, first:')
for w, x in sorted(t.items(), key=lambda x: -x[1][2]): print(f'{x[0]:5} {x[1]:5} {x[2]:6} {x[3]:7} {len(x[4]):4}  {w[:110]}  | {x[5][:120]}')
print('\nWhat pulls the most down: items, fns, what, reason:')
for (n, w), x in sorted(tops.items(), key=lambda x: -x[1][1])[:40]: print(f'{x[0]:5} {x[1]:5}  {n}  | {w[:70]}')
import json; json.dump([list(x) for x in log], open(f'{out}/log.json', 'w'), indent=0) # reason, kind, name, place, fns, lines, message, follows?, root
