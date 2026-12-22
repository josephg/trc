#!/usr/bin/env python3
# mircount.py DIR : counts in the MIR written by mirpaths.py which operators, `for`, `?`, indexing and derefs are builtin and which call a trait.
import re, sys, glob, os, collections
D = sys.argv[1]; REG = glob.glob(os.path.expanduser('~/.cargo/registry/src/*/'))[0]
C = collections.Counter; T = collections.defaultdict(C); S = {}
INT = r'(?:[iu](?:8|16|32|64|128|size)|bool|char)'
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mirpaths
def line(crate, path, n):
    if path not in S:
        try: S[path] = open(path, errors='replace').read().split('\n')
        except OSError: S[path] = []
    l = S[path]; return l[n - 1] if n <= len(l) else ''
def split(s): # top-level commas
    out, d, a = [], 0, 0
    for i, c in enumerate(s):
        if c in '<([': d += 1
        elif c in ')]' or c == '>' and s[i - 1] != '-': d -= 1
        elif c == ',' and d == 0: out.append(s[a:i].strip()); a = i + 1
    return out + [s[a:].strip()]
def kind(t):
    t = re.sub(r"'\w+ ?|'\{erased\} ?", '', t); r = 0
    while t.startswith('&'): t = t[1:].removeprefix('mut ').strip(); r += 1
    if re.fullmatch(INT, t): k = 'int'
    elif re.fullmatch(r'f(16|32|64|128)', t): k = 'float'
    elif re.fullmatch(r'str|String|(alloc::string::)?String', t): k = 'str/String'
    elif t.startswith('['): k = 'slice' if ';' not in t else 'array'
    elif re.fullmatch(r'[A-Z]\w?|Self|<.* as .*>::\w+', t): k = 'parameter'
    elif t.startswith('('): k = 'tuple'
    else: k = re.sub(r'<.*', '', t).split('::')[-1]; k = k if k in ('Option', 'Result', 'Vec', 'Box', 'Arc', 'Rc', 'Range', 'RangeInclusive', 'RangeFrom', 'HashMap', 'Iter', 'IterMut', 'IntoIter', 'Enumerate', 'Rev', 'Zip', 'Map', 'Chars', 'Ordering', 'Ref', 'RefMut', 'Cow', 'Cloned', 'Copied', 'Drain') else 'other type'
    if k in ('Range', 'RangeInclusive', 'Rev') and re.search(r'<' + INT + '>', t): k += ' of ints'
    return ('&' if r else '') + k
fns = derived = 0
for f in sorted(glob.glob(D + '/*.mir')):
    crate = os.path.basename(f)[:-4]; der = False
    try: root = mirpaths.src(crate.replace('_', '-') if crate != 'str_indices' else crate)
    except ValueError: root = ''
    for l in open(f, errors='replace'):
        if l.startswith(('fn ', 'const ', 'static ', 'promoted', 'alloc')):
            m = re.search(r'<impl at (\S+?):(\d+):(\d+):', l); der = False
            if m: der = 'derive' in (s := line(crate, m[1], int(m[2]))) or bool(re.fullmatch(r'\s*[\w:, )\]]+', s) and '{' not in s)
            if l.startswith('fn '): fns += 1; derived += der
            continue
        if der or l[0] != ' ': continue
        m = re.match(r'\s+(?:assert\((?:!?)(?:move|copy) \S+ "(\w+ \w+)|.*? = (\w+)\((?:copy|move|const) |.*? = <(.*)> *::(\w+)(?:::<.*?>)?\()', l)
        if 'index out of bounds' in l: T['index']['builtin, checked'] += 1
        m = re.match(r'\s+\S+(?:: \S+)? = (\w+)\((?:copy|move|const) ', l) or re.match(r'\s+.*? = (Eq|Ne|Lt|Le|Gt|Ge|AddWithOverflow|SubWithOverflow|MulWithOverflow|Div|Rem|Shl|Shr|BitAnd|BitOr|BitXor|Neg|Not)\(', l)
        if m:
            o = m[1]
            if o in ('AddWithOverflow', 'SubWithOverflow', 'MulWithOverflow', 'Add', 'Sub', 'Mul', 'Div', 'Rem', 'Shl', 'Shr', 'BitAnd', 'BitOr', 'BitXor'): T['arithmetic']['builtin'] += 1
            elif o in ('Eq', 'Ne', 'Lt', 'Le', 'Gt', 'Ge'): T['comparison']['builtin'] += 1
            elif o in ('Neg', 'Not'): T['neg, not']['builtin'] += 1
            continue
        m = re.match(r'\s+.*? = <(.*)>::(\w+)(?:::<.*>)?\(', l)
        if not m: continue
        s, meth = m[1], m[2]; d = 0; at = None
        for i, c in enumerate(s):
            if c in '<([': d += 1
            elif c in ')]' or c == '>' and s[i - 1] != '-': d -= 1
            elif d == 0 and s.startswith(' as ', i): at = i
        if at is None: continue
        me, tr = s[:at], s[at + 4:]; head = re.sub(r'<.*', '', tr).split('::')[-1]
        if head in ('Add', 'Sub', 'Mul', 'Div', 'Rem', 'Shl', 'Shr', 'BitAnd', 'BitOr', 'BitXor'): T['arithmetic']['trait: ' + kind(me)] += 1
        elif re.fullmatch('(Add|Sub|Mul|Div|Rem|Shl|Shr|BitAnd|BitOr|BitXor)Assign', head): T['arithmetic']['trait, assign: ' + kind(me)] += 1
        elif head in ('Neg', 'Not'): T['neg, not']['trait: ' + kind(me)] += 1
        elif head in ('PartialEq', 'PartialOrd') and meth in ('eq', 'ne', 'lt', 'le', 'gt', 'ge'): T['comparison']['trait: ' + kind(me)] += 1
        elif head in ('Index', 'IndexMut'):
            i = split(tr[tr.index('<') + 1:-1])[0] if '<' in tr else ''
            T['index']['trait: ' + kind(me) + '[' + ('range' if 'Range' in i else 'usize' if i == 'usize' else 'other') + ']'] += 1
        elif head == 'IntoIterator' and meth == 'into_iter': T['for / into_iter']['' + kind(me)] += 1
        elif head == 'Iterator' and meth == 'next': T['next']['' + kind(me)] += 1
        elif head in ('Deref', 'DerefMut'): T['deref']['' + kind(me)] += 1
        elif head == 'Try' and meth == 'branch': T['?']['' + kind(me)] += 1
        elif head == 'FromResidual':
            e1 = split(me[me.index('<') + 1:-1]) if '<' in me else ['']; inner = tr[tr.index('<') + 1:-1] if '<' in tr else ''
            e2 = split(inner[inner.index('<') + 1:-1]) if '<' in inner else ['']
            T['? error']['same type' if e1[-1] == e2[-1] or me.startswith(('Option', 'std::option')) else 'From'] += 1
        elif head == 'Clone' and meth == 'clone': T['clone']['' + kind(me)] += 1
        elif head in ('From', 'Into'): T['from, into']['' + head] += 1
print(f'{fns} fns, {derived} of them out of derives (left out)')
for k, c in T.items():
    n = sum(c.values()); print(f'\n{k}: {n}, {1000 * n / (fns - derived):.0f} per 1000 fns')
    print('  ' + ' | '.join(f'{a} {100 * b / n:.1f}%' for a, b in c.most_common(16)))
