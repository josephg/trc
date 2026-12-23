#!/usr/bin/env python3
"""takecore.py RUST_CHECKOUT [OUT] : writes core/src/lib/real.rs, the parts of our core that are files of the real one.
tools/takecore.plan says which files, what is left out of them, and where the text changes. A change must apply as often as it says, and a name that is left out must be there, so that another version of rust is noticed."""
import os, re, subprocess, sys
rust = os.path.expanduser(sys.argv[1]); src = rust + '/library/core/src/'; here = os.path.dirname(os.path.abspath(__file__))
commit = subprocess.run(['git', '-C', rust, 'rev-parse', 'HEAD'], capture_output=True, text=True, check=True).stdout.strip()
TOK = re.compile(r'''(?P<c>//[^\n]*|/\*(?:[^*]|\*(?!/))*\*/)|(?P<s>\b(?:b|c)?r(?P<h>\#*)"(?s:.*?)"(?P=h)|(?:\b[bc])?"(?:[^"\\]|\\(?s:.))*"|(?:\bb)?'(?:[^'\\\n]|\\x..|\\u\{[^}]*\}|\\.)')''', re.X)
def mask(t):
    """The text with strings and comments blank, so that brackets in them do not count."""
    return TOK.sub(lambda m: re.sub(r'[^\n]', ' ' if m.group('c') is not None else '~', m.group(0)), t)
def close(m, i):
    """The bracket that closes the one at `i`."""
    d = 0
    while True:
        if m[i] in '([{': d += 1
        elif m[i] in ')]}':
            d -= 1
            if d == 0: return i
        i += 1
ATTR = re.compile(r'\s*#!?\[')
# Of these attributes derust needs nothing.
IDLE = re.compile(r'\s*((un)?stable|rustc_(?!layout)\w+|must_use|doc|lint::|track_caller|diagnostic::|allow|deny|warn|expect|cfg_attr|rustfmt::|deprecated|cold|optimize|inline\(never|coverage|unstable_feature_bound)')
def attributes(t):
    m, out, at = mask(t), [], 0
    for x in re.finditer(r'#!?\[', m):
        if x.start() < at: continue
        e = close(m, x.end() - 1) + 1
        if IDLE.match(m, x.end()): out.append(t[at:x.start()]); at = e
    return ''.join(out) + t[at:]
def items(t):
    """The items in `t`: start, end, where the attributes end, where the body starts."""
    m, i, r = mask(t), 0, []
    while True:
        while i < len(m) and m[i].isspace(): i += 1
        if i >= len(m): return r
        s = i
        while (x := ATTR.match(m, i)): i = close(m, x.end() - 1) + 1
        while m[i].isspace(): i += 1
        # Up to a `;` there may be braces in these.
        h = i; whole = re.compile(r'(pub(\([^)]*\))? )?(use |const (?!fn|unsafe|trait|impl)|static |(default )?type )').match(m, h)
        while m[i] != ';' and (whole or m[i] != '{'):
            if m[i] in '([{': i = close(m, i)
            i += 1
        b = i; e = i + 1 if m[i] == ';' else close(m, i) + 1
        r.append((s, e, h, b)); i = e
NAME = re.compile(r'^(?:(?:default|const|async|unsafe|safe|extern "\w+") )*(?:fn|struct|enum|trait|type|const|static|mod|union|macro_rules!|macro) (?:mut )?(\w+)')
def title(h):
    """What an item goes by: its name, or of an impl, `use` or call of a macro the start of its text."""
    h = re.sub(r'^pub(\([^)]*\))? ', '', re.sub(r'\s+', ' ', h).strip())
    x = NAME.match(h)
    return x[1] if x else re.sub(r'^unsafe ', '', h)
def bare(n):
    """The title of an impl without its parameters."""
    if not n.startswith('impl<'): return n
    d, i = 0, 4
    while True:
        d += (n[i] == '<') - (n[i] == '>' and n[i - 1] != '-'); i += 1
        if d == 0: return 'impl' + n[i:]
def pick(t, keep, inner=False, some=False):
    """Takes out the items for which `keep(name)` is false, also those in impls; `some`: and impls in which nothing is left."""
    out = []
    for s, e, h, b in items(t):
        n = title(t[h:b]); x = t[s:e]
        if not keep(n, inner) or re.fullmatch(r'(pub(\(\w+\))? )?mod \w+', t[h:b]): continue
        if re.match(r'impl\b', n):
            l = pick(t[b + 1:e - 1], keep, True); x = t[s:b + 1] + '\n' + l + '}'
            if some and not l.strip(): continue
        out.append(x)
    return '\n'.join(out) + '\n'
def tidy(t):
    t = attributes(TOK.sub(lambda m: '' if m.group('c') is not None else m.group(0), t))
    for a, b in ((r'\bconst (unsafe )?impl\b', r'\1impl'), (r'\bconst (unsafe )?trait\b', r'\1trait'), (r'\bconst ((?:unsafe )?fn [^{;]*\[const\] (?:Fn|SliceIndex|AsRef|Into|From|PartialEq|Clone))', r'\1'), (r'\[const\] ', ''), (r'\bconst (?=(move )?\|)', ''), (r' \+ (crate::marker::)?Destruct\b', ''), (r'\binline\(always\)', 'inline'), (r'\bpub impl\(\w+\) ', 'pub '), (r'\bderive_const\(', 'derive('), (r'\bcrate::fmt::\{self, Write\}', 'crate::fmt'), (r'\bcrate::range::(?=Range)', 'crate::ops::'), (r', TrustedLen, TrustedRandomAccess, TrustedRandomAccessNoCoerce(?=\})', '')): t = re.sub(a, b, t)
    # A trait without methods with us, up to now.
    m, out, at = mask(t), [], 0
    for x in re.finditer(r'\bDebug for [^{;]*\{', m): e = close(m, x.end() - 1); out.append(t[at:x.end()]); at = e
    t = ''.join(out) + t[at:]
    return re.sub(r'\n\s*\n+', '\n', re.sub(r'[ \t]+\n', '\n', t)).strip('\n') + '\n'
def file(path, drop='', only='', change=()):
    """`drop`: what is left out; `only`: if given, what is taken, and impls are looked into whatever they are of. Names, or how titles begin (`impl Error for`), one to a line or, names, several; with a `?` behind it need not be there; with a `*`, a type with its impls. `change`: (from, to, how often or None)."""
    t = tidy(open(src + path, encoding='utf8').read())
    for a, b, n in change:
        assert t.count(a) == n or n is None and a in t, (path, a, t.count(a)); t = t.replace(a, b)
    split = lambda l: [y for x in l.strip().split('\n') if x.strip() for y in ([x.strip()] if re.match(r'(impl|use|\w+!)', x.strip()) else x.split())]
    drop, only, used = split(drop), split(only), set(); must = [d.rstrip('*') for d in drop + only if not d.endswith('?')]; gone_types = {d[:-1] for d in drop if d.endswith('*')}; drop, only = ([d.rstrip('?*') for d in l] for l in (drop, only))
    def among(n, l):
        r = [d for d in l if n == d or re.match(r'(impl|use|\w+!)', d) and (n.startswith(d) or bare(n).startswith(d))]; used.update(r); return bool(r)
    def of(n): x = re.match(r'impl (?:.* for )?(?:\w+::)*(\w+)', bare(n)); return x and x[1]
    def keep(n, inner): return not among(n, drop) and of(n) not in gone_types and (not only or among(n, only) or re.match(r'impl\b', n) and not inner)
    r = pick(t, keep, some=bool(only))
    gone = [d for d in must if d not in used]
    assert not gone, (path, 'not there', gone)
    return r
def write(name, x):
    """A module: its text, or (`pub ` or the like, text)."""
    vis, x = x if isinstance(x, tuple) else ('pub ', x)
    return f'{vis}mod {name} {{\n{x}}}\n' if name else x
exec(compile(open(here + '/takecore.plan', encoding='utf8').read(), 'takecore.plan', 'exec'))
head = f'''// From here on: parts of rust-lang/rust, library/core, commit {commit},
// written by tools/takecore.py; do not edit. Without the documentation; tools/takecore.plan says what else is changed and left out.
// Copyright (c) The Rust Project Contributors. Licensed under the Apache License, Version 2.0 <https://www.apache.org/licenses/LICENSE-2.0>
// or the MIT license <https://opensource.org/licenses/MIT>, at your option.
// The tables in `unicode_data` are made from the Unicode Character Database, (c) Unicode, Inc., Unicode License v3 <https://www.unicode.org/license.txt>.
'''
open(sys.argv[2] if len(sys.argv) > 2 else here + '/../core/src/lib/real.rs', 'w', encoding='utf8').write(head + ''.join(write(*x) for x in PLAN))
