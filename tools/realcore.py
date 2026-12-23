#!/usr/bin/env python3
"""realcore.py COMPILER [RUST] [--crate core|alloc|std] [--out DIR] [--on DIR] [--max N] [-v] : what stops the real library?
Works on a copy of RUST/library (default: the one of the installed rustc, component rust-src) in DIR, never on the original. First come rewrites (RULES): each takes a feature out of the text where that leaves the rest
as it was, and is counted. Then the compiler is asked again and again; the item at the place of an error is blanked, and counted under the reason, which is the message without its names.
If a name is missing that was blanked before, the reason is that of the first. Lines stay where they are. At the end: reasons by items and files, and what is left compiles.
`--without TEXT`: leaves out the rules with TEXT in their names (several: with | between them; `.` for all).
`--on`: where a run for core has left its library, for the others; `--flags`: more options of the compiler, such as `--extern`."""
import bisect, collections, os, re, shutil, subprocess, sys, time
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
INTRINSICS = set(re.findall(r'"(\w+)"', re.search(r'INTRINSICS: [^=]*=(.*?);', open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../core/src/glob.rs')).read(), re.S).group(1)))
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
def formats(m, f):
    s = f.mask.index('{', m.start('n')); return m.start(), f.pair[s] + 1, '#[macro_export] macro_rules! ' + m['n'] + ' { ($($t:tt)*) => { { let x: $crate::fmt::Arguments<\'_> = loop {}; x } } }'
MD = 'crate::mem::ManuallyDrop'
BODIES = dict(transmute=f'{{ union U<A, B> {{ a: {MD}<A>, b: {MD}<B> }} unsafe {{ {MD}::into_inner(U::<Src, Dst> {{ a: {MD}::new(src) }}.b) }} }}')
def bits(f, hi, lo): return '{ unsafe { let p = &raw const x as *const u8; match size_of::<T>() { ' + ' '.join(f'{n} => {f}::<u{8 * n}>(*(p as *const u{8 * n})),' for n in (1, 2, 4, 8)) + f' _ => {{ let v = *(p as *const u128); let (h, l) = ((v >> 64) as u64, v as u64); if {hi} != 0 {{ {f}::<u64>({hi}) }} else {{ 64 + {f}::<u64>({lo}) }} }} }} }} }}'
for n in 'ctlz', 'ctlz_nonzero': BODIES[n] = bits('ctlz', 'h', 'l')
for n in 'cttz', 'cttz_nonzero': BODIES[n] = bits('cttz', 'l', 'h')
for n in ('transmute_unchecked',): BODIES[n] = BODIES['transmute']
BODIES['ctpop'] = bits('ctpop', 'h', 'l').replace('if h != 0 { ctpop::<u64>(h) } else { 64 + ctpop::<u64>(l) }', 'ctpop::<u64>(h) + ctpop::<u64>(l)')
# Of numbers: what they do says a trait that all types have, of which only that for numbers is worth anything.
INTS = 'unchecked_div unchecked_rem exact_div saturating_add saturating_sub add_with_overflow sub_with_overflow mul_with_overflow bswap bitreverse three_way_compare'.split()
for n in INTS: BODIES[n] = '{ <T as DerustNum>::%s(%s) }' % (n, dict(bswap='x', bitreverse='x', three_way_compare='lhs, rhss').get(n, 'a, b' if n[0] in 'ws' and '_with_' not in n else 'x, y'))
for n in 'shl', 'shr': BODIES['unchecked_' + n] = '{ <T as DerustNum>::%s(x, <U as DerustNum>::int(y)) }' % n
REPR = '{ #[repr(C)] struct Parts<D, M> { d: D, m: M } union U<A, B> { a: %s<A>, b: %s<B> } ' % (MD, MD)
BODIES.update(
    ptr_metadata=REPR + f'unsafe {{ {MD}::into_inner(U::<*const P, Parts<*const (), M>> {{ a: {MD}::new(ptr) }}.b).m }} }}',
    aggregate_raw_ptr=REPR + f'unsafe {{ {MD}::into_inner(U::<Parts<D, M>, P> {{ a: {MD}::new(Parts {{ d: data, m: meta }}) }}.b) }} }}',
    ptr_mask='{ (ptr as usize & mask) as *const T }',
    ptr_offset_from='{ (ptr as isize - base as isize) / size_of::<T>() as isize }', ptr_offset_from_unsigned='{ (ptr as usize - base as usize) / size_of::<T>() }',
    write_via_move='{ *(ptr as *mut {MD}<T>) = {MD}::new(value); }'.replace('{MD}', MD), black_box='{ dummy }',
    volatile_load='{ read_via_copy(src) }', unaligned_volatile_load='{ read_via_copy(src) }', volatile_store='{ write_via_move(dst, val); }', unaligned_volatile_store='{ write_via_move(dst, val); }',
    assert_inhabited='{ }', assert_zero_valid='{ }', assert_mem_uninitialized_valid='{ }',
    raw_eq='{ compare_bytes(a as *const T as *const u8, b as *const T as *const u8, size_of::<T>()) == 0 }',
    compare_bytes='{ let mut i = 0; while i < bytes { let (x, y) = (*offset(left, i), *offset(right, i)); if x != y { return x as i32 - y as i32; } i += 1; } 0 }',
    copy_nonoverlapping='{ let mut i = 0; while i < count { write_via_move(offset(dst, i), read_via_copy(offset(src, i))); i += 1; } }',
    copy='{ let mut i = 0; if src as usize >= dst as usize { while i < count { write_via_move(offset(dst, i), read_via_copy(offset(src, i))); i += 1; } } else { i = count; while i > 0 { i -= 1; write_via_move(offset(dst, i), read_via_copy(offset(src, i))); } } }',
    write_bytes='{ let d = dst as *mut u8; let mut i = 0; while i < count * size_of::<T>() { *offset(d, i) = val; i += 1; } }')
def num():
    sig = dict(shl='(x: Self, n: u32) -> Self', shr='(x: Self, n: u32) -> Self', int='(x: Self) -> u32', bswap='(x: Self) -> Self', bitreverse='(x: Self) -> Self', three_way_compare='(x: Self, y: Self) -> crate::cmp::Ordering')
    sig.update((n, '(x: Self, y: Self) -> ' + ('(Self, bool)' if '_with_' in n else 'Self')) for n in INTS if n not in sig)
    ops = dict(add='+', sub='-', mul='*', div='/', rem='%')
    def body(n, t):
        big, s = t[1:] == '128', t[0] == 'i'
        if n == 'int': return 'x as u32'
        if n in ('shl', 'shr'): return f'x {"<<" if n == "shl" else ">>"} n'
        if n == 'three_way_compare': return 'if x < y { crate::cmp::Ordering::Less } else if x == y { crate::cmp::Ordering::Equal } else { crate::cmp::Ordering::Greater }'
        if n in ('unchecked_div', 'unchecked_rem', 'exact_div'): return f'x {ops[n[-3:]]} y'
        if '_with_' not in n and n not in ('bswap', 'bitreverse'): return f'let (r, o) = Self::{n[-3:]}_with_overflow(x, y); if !o {{ r }} else ' + ('if y < 0 { %s::%s } else { %s::%s }' % ((t, 'MIN', t, 'MAX') if n[-3:] == 'add' else (t, 'MAX', t, 'MIN')) if s else f'{{ {t}::{"MAX" if n[-3:] == "add" else "MIN"} }}')
        if not big: return f'{n}(x, y)' if '_with_' in n else f'{n}(x)'
        if '_with_' not in n: return f'(({n}(x as u64) as u128) << 64 | {n}((x as u128 >> 64) as u64) as u128) as {t}'
        o = n[:3]; r = f'let r = wrapping_{o}(x, y); '
        return r + dict(add='(r, (x ^ r) & (y ^ r) < 0)' if s else '(r, r < x)', sub='(r, (x ^ y) & (x ^ r) < 0)' if s else '(r, x < y)', mul='(r, if x == -1 { y == i128::MIN } else { x != 0 && r / x != y })' if s else '(r, (x | y) >> 64 != 0 && x != 0 && r / x != y)')[o]
    ts = [s + n for s in 'iu' for n in ('8', '16', '32', '64', 'size', '128')]
    return '\ntrait DerustNum: Sized { ' + ' '.join(f'fn {n}{s};' for n, s in sig.items()) + ' }\nimpl<T> DerustNum for T { ' + ' '.join(f'default fn {n}{s} {{ loop {{}} }}' for n, s in sig.items()) + ' }\n' + \
        '\n'.join(f'impl DerustNum for {t} {{ ' + ' '.join(f'#[inline] fn {n}{s} {{ {body(n, t)} }}' for n, s in sig.items()) + ' }' for t in ts)
lost = set()
def intrinsic(m, f):
    """All have a body, so that what calls them stays; those that derust makes itself are named by the attribute."""
    i = m.end(); n = re.compile(r'(?s).*?\bfn\s+(\w+)').match(f.mask, i); j = n.end()
    while f.mask[j] not in '{;': j = f.pair[j] if f.mask[j] in '([' else j + 1
    if f.mask[j] == '{': return None
    if n[1] not in INTRINSICS: lost.add(n[1])
    if n[1] == 'forget': return m.start(), j + 1, 'pub const fn forget<T>(x: T) { let _ = %s::new(x); }' % MD
    return m.start(), j + 1, f.text[m.start():j] + BODIES.get(n[1], '{ loop {} }')
def whole(m, f):
    """The item with this is blanked."""
    p, q, (what, name) = f.item(m.start()); n = re.match(r'\w+', name)
    if n and what not in ('impl', 'use') and not re.match('[A-Z]', n.group()): dropped.setdefault(n.group(), (RULE[0], n.group()))
    return f.docs(p), q, ''
# Those that derust reads over stay. The others get the name of one of these: macros that take attributes must still match.
OVER = re.findall(r'"(\w+)"', re.search(r'RUSTC_IGNORED[^=]*=(.*?);', open(SRC + 'attr.rs').read(), re.S).group(1))
IGN = r"rustc_(?!(?:intrinsic|builtin_macro|specialization_trait|unsafe_specialization_marker|allow_lifetime_dependent_specialization|macro_transparency|const_stable|const_unstable|" + '|'.join(OVER) + r")\b)\w+|marker|link_section"
FEATS = set(re.findall(r'\("(\w+)", [A-Z]', re.search(r'pub const FEATS.*?\];', open(SRC + 'mac.rs').read(), re.S).group()))
def features(m, f):
    """Only those that derust knows."""
    l = [x for x in re.findall(r'\w+', m.group())[1:] if x in FEATS or x.startswith('arbitrary_self')]
    return f'#![feature({", ".join(l)})]' if l else ''
NATIVE = 'stringify|concat|line|column|file|module_path|cfg|compile_error|cfg_select|include|include_str|include_bytes|env|option_env'
SELF = r'PointeeSized|MetaSized|BikeshedGuaranteedNoDrop'
def holds(m, f):
    e = f.pair[m.end() - 1]; t = f.text[m.start():e + 1]; n = m['n']
    if n == 'FnPtr': return m.start(), e + 1, t
    if n == 'Unsize': return m.start(), e + 1, t + ' impl<T: ?Sized, U: ?Sized> Unsize<U> for T {}'
    return m.start(), e + 1, t + f' {"unsafe " if "unsafe" in m.group() else ""}impl<T: ?Sized> {n} for T {{ }}'
def sizes(m, f):
    """Not for `Self` of a trait, which needs no size unless it says so, nor for associated types."""
    b = f.mask[max(0, m.start() - 300):m.start()]; b = b[max(b.rfind(c) for c in ';{}') + 1:]; d = b.count('<') - b.count('->') - (b.count('>') - b.count('->'))
    return '' if re.search(r'\b(?:trait|type)\s', b) and d <= 0 else '?Sized'
RULES = [
    ('attributes that change nothing for a right program', r'(?:(?<=\[)|(?<=\[unsafe\())(?P<x>' + IGN + r')(?=[\s(\]=])', 'stable'),
    ('attributes that change nothing for a right program', r'#\[\s*unsafe\(\s*rustc_(?!allow_lifetime_dependent_specialization)\w+\s*\)\s*\]', ''),
    ('crate attributes', r'#!\[\s*(?:no_core|stable|needs_allocator|needs_panic_runtime|unstable_removed|default_lib_allocator)\b' + A + r'\]', ''),
    ('crate attributes', r'#!\[\s*feature\b' + A + r'\]', features),
    ('cfg_attr', r'#!?\[\s*cfg_attr\b(?!' + A + r'\bpath\b)' + A + r'\]', ''),
    ('files with documentation', r'\binclude!\(~+\);', ''),
    ('stdarch and portable-simd', r'\bmod\s+(?:core_arch|arch|core_simd|simd)\b\s*(?=[;{])', whole),
    ('lang items with another name here', attr('lang'), lambda m, f: next(('#[lang = "' + v + '"]' for k, v in dict(eq='partial_eq').items() if f'"{k}"' in f.text[m.start():m.end()]), None)),
    ('lang items that only our core has', r'\bpub\s+(?:const\s+)?(?:trait|enum)\s+(Debug|Default|Hash|Eq|Ord|IntoIterator|Result)\b', lambda m, f: f'#[lang = "{dict(IntoIterator="into_iterator", Eq="eq").get(m[1], m[1])}"] ' + m[0]),
    ('prelude_import', attr('prelude_import'), ''),
    ('lang items that derust does not know', attr('lang'), lang),
    ('macros that are built in, `use`', r'\buse\s+crate::(?:' + NATIVE + r')\s*;', whole),
    ('`const_eval_select!` calls the one for constants', r'\bconst_eval_select\(\(\$\(\$val,\)\*\), compiletime, runtime\)', 'compiletime($($val),*)'),
    ('`format_args!`, `const_format_args!`: no value', r'#\[rustc_builtin_macro\]\s*(?:#'+A2+r'\s*)*macro_rules!\s*(?P<n>(?:const_)?format_args(?:_nl)?)\s*\{(?P<b>[^;]*(?:;[^;]*)?;?\s*)\}', formats),
    ('intrinsics: a body', attr('rustc_intrinsic'), intrinsic),
    ('`panic!`, `unreachable!`: which one the edition says', r'#\[rustc_builtin_macro\((?:core_panic|unreachable)\)\]', ''),
    ('`panic!`, `unreachable!`: which one the edition says', r'\bmacro_rules!\s*(?P<n>panic|unreachable)\s*\{\s*\(\$\(\$arg:tt\)\*\)\s*=>\s*\{(?P<x>\s*)\}', lambda m, f: f' $crate::panic::{m["n"]}_2021!($($arg)*) '),
    ('`PointeeSized` and `MetaSized` in bounds: `?Sized`', r'(?:(?<=[^:]:)|(?<=\+))\s*(?P<x>(?:marker::)?(?:PointeeSized|MetaSized)\b)', sizes),
    ('pattern types: `Option<NonZero<T>>` is not as large as `T`', r'(?<=-> Option<Self> \{\n)\s*unsafe \{ intrinsics::transmute_unchecked\(n\) \}|(?<=\n)        unsafe \{ intrinsics::transmute_unchecked\(n\) \}', 'let p = &raw const n as *const u8; let (mut i, mut z) = (0, true); while i < size_of::<T>() { if unsafe { *p.add(i) } != 0 { z = false; } i += 1; } if z { None } else { Some(unsafe { intrinsics::transmute_unchecked(n) }) }'),
    ('pattern types: impls for them', r'\bimpl<T: (?P<n>DispatchFromDyn)<U>, U> (?P=n)<pattern_type!', whole),
    ('pattern types: impls for them', r'(?:(?<=for )|(?<=\} ))pattern_type!\(\*(const|mut) T is !null\)', lambda m, f: f'fn(*{m[1]} T)'),
    ('pattern types', r'(?:\bcrate::(?:pat::)?)?\bpattern_type!\s*\(\s*([^()]*?)\s+is\s[^()]*\)', lambda m, f: f.text[m.start(1):m.end(1)]),
    ('ABIs of the library (unadjusted, ..)', r'\bextern\s+(?P<s>~+)', lambda m, f: None if f.text[m.start('s'):m.end('s')] in ('"C"', '"system"', '"rust-call"') else 'extern "C"' if re.match(r'\s*\{', f.mask[m.end():]) else ''),
    ('f16, f128: their modules', r'\bmod\s+(?=(?:f16|f128)\s*;)', whole),
    ('code for processors, which needs `core::arch`: that is another repository', r'\btarget_arch(?=\s*=\s*~|\s*=>)', lambda m, f: 'target_none' if f.path.endswith(('/hint.rs', '/slice/ascii.rs', '/str/pattern.rs')) else None),
    ('trait aliases', r'\btrait\s+(\w+)(\s*<[^=;{]*>)?\s*=\s*([^;{]*);', lambda m, f: f'trait {m[1]}{m[2] or ""}: {m[3]} {{}} impl<{m[2][1:-1] + ", " if m[2] else ""}T__: ?Sized + {m[3]}> {m[1]}{m[2] or ""} for T__ {{}}'),
    ('extern types', r'(?:\bunsafe\s+)?\bextern\s+(?:~+\s*)?\{\s*((?:#\[' + A + r'\]\s*)*(?:pub(?:\([^)]*\))?\s+)?)type\s+(\w+)\s*;\s*\}', lambda m, f: f'{m[1]}struct {m[2]};'),
    ('traits that hold by themselves: impls by hand', r'\bimpl\b(?=[^{;]*?\b(?:' + SELF + r')(?:\s*<[^{;]*?>)?\s+for\b)', whole),
    ('traits that hold by themselves (PointeeSized ..)', r'\b(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?trait\s+(?P<n>' + SELF + r')\b[^;{]*\{', holds),
    ('async fns', r'\basync(?=\s+(?:unsafe\s+)?fn\b)', whole),
]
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
for d, _, l in os.walk(f'{src}/{crate}/src'):
    for n in l:
        if n.endswith('.rs'): f = file(f'{d}/{n}'); rules(f); f.save()
if crate == 'core' and any(r[0].startswith('intrinsics') for r in RULES): f = file(f'{src}/core/src/intrinsics/mod.rs'); f.text += num(); f.look(); f.save()
if crate == 'core': f = file(f'{src}/core/src/prelude/mod.rs'); f.text += '\npub use self::rust_2024::*;\n'; f.look(); f.save(); f = file(f'{src}/core/src/lib.rs'); f.text += '\npub struct DynAny;\n'; f.look(); f.save()
shutil.copytree(src, f'{out}/before')
flags = [x for n, t in dict(char='i8', short='i16', int='i32', long='i64', longlong='i64', float='f32', double='f64').items() for x in ('--cfg', f'target_c_{n}="{t}"')] + ['--cfg', 'target_has_atomic', '--cfg', 'target_has_atomic_load_store', '--no-core'] if crate == 'core' else ['--library', '--image', f'{on or out}/libcore', *more]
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
print('\nlang items:', ' '.join(f'{k}' for k in sorted(langs)), '\n\nintrinsics that derust does not know:', ' '.join(sorted(lost)))
t = collections.defaultdict(lambda: [0, 0, 0, 0, set(), ''])
for why, what, name, at, items, lines, msg, follows, top in log:
    x = t[why]; x[0] += 1; x[1] += follows; x[2] += items; x[3] += lines; x[4].add(at.split(':')[0]); x[5] = x[5] or f'{what} {name} {at}'
print('\nBlanked: items, of these because of others, fns in them, lines, files, reason, first:')
for w, x in sorted(t.items(), key=lambda x: -x[1][2]): print(f'{x[0]:5} {x[1]:5} {x[2]:6} {x[3]:7} {len(x[4]):4}  {w[:110]}  | {x[5][:120]}')
print('\nWhat pulls the most down: items, fns, what, reason:')
for (n, w), x in sorted(tops.items(), key=lambda x: -x[1][1])[:40]: print(f'{x[0]:5} {x[1]:5}  {n}  | {w[:70]}')
import json; json.dump([list(x) for x in log], open(f'{out}/log.json', 'w'), indent=0) # reason, kind, name, place, fns, lines, message, follows?, root
