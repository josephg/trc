#!/usr/bin/env python3
"""corenames.py MIRDIR (of mirpaths.py): which fns of core and alloc real crates call, by type and method, in fns that are not derived."""
import re, sys, glob, collections
n = collections.Counter(); crates = collections.defaultdict(set)
def strip(s):  # without generic arguments
    o, d = '', 0
    for i, c in enumerate(s):
        if c == '<': d += 1
        elif c == '>' and s[i - 1] != '-': d -= 1
        elif d == 0: o += c
    return re.sub(r'::+', '::', o)
def head(t):
    t = re.sub(r"^&(?:'\w+ )?(?:mut )?", '&', t.strip()); 
    if t.startswith('['): return '[T]' if ';' not in t else '[T; N]'
    if t.startswith('&['): return '&[T]'
    if t.startswith('{closure') or t.startswith('fn('): return 'fn'
    t = strip(t); return t.split('::')[-1]
STD = r'(?:std|core|alloc)::'
for f in glob.glob(sys.argv[1] + '/*.mir'):
    c = f.split('/')[-1]
    for body in re.split(r'\n(?=fn |const |static )', open(f).read()):
        if re.match(r'fn .*<impl at .*>::(clone|eq|ne|partial_cmp|cmp|hash|fmt|default|assert_receiver\w*)\(', body): continue # mostly derived
        for m in re.finditer(r'= (<.*|[a-zA-Z_][\w:]*.*)\((?:.*)\) -> \[', body):
            s = m[1]
            # up to the arguments: cut at the first `(` outside of <>
            d = 0
            for i, ch in enumerate(s):
                if ch == '<': d += 1
                elif ch == '>' and s[i - 1] != '-': d -= 1
                elif ch == '(' and d == 0: s = s[:i]; break
            if s.startswith('<'):
                q = re.match(r'<(.*) as (.*)>::(\w+)', s)
                if not q: continue
                tr = strip(q[2]); k = f'{tr.split("::")[-1]}::{q[3]}'
                if not re.match(STD, q[2]) and tr.split('::')[-1] not in ('Iterator', 'IntoIterator', 'Clone', 'PartialEq', 'PartialOrd', 'Ord', 'Deref', 'DerefMut', 'Index', 'IndexMut', 'From', 'Into', 'Default', 'Drop', 'Fn', 'FnMut', 'FnOnce', 'AsRef', 'Hash', 'Extend', 'Borrow', 'ToString', 'ToOwned', 'FromIterator', 'Try', 'FromResidual', 'DoubleEndedIterator', 'ExactSizeIterator', 'Add', 'Sub', 'Mul', 'AddAssign', 'Not', 'BitOr', 'BitAnd', 'TryFrom', 'TryInto', 'AsMut', 'Any', 'Error', 'Display', 'Debug', 'Write', 'Read'): continue
            else:
                k = re.sub(r"<impl (?:'?\w+ )?([^>]*)>", r'\1', s); p = strip(k).rstrip(':')
                b = re.match(r"(?:(?:std|core|alloc)::[\w:]*::)?(?:<impl )?(Option|Result|Vec|String|Box|Rc|Arc|Cell|RefCell|Ordering|NonNull|PhantomData|Range\w*|Cow|HashMap|HashSet|BTreeMap|VecDeque|Layout|Formatter|Arguments|Duration|Pin|Wrapping|NonZero|MaybeUninit|ManuallyDrop|Atomic\w+)\b", p)
                if b: k = b[1] + '::' + p.split('::')[-1]
                elif re.match(r'(?:std|core|alloc)::', p): k = '::'.join(p.split('::')[1:]).replace('::<impl ', '')
                elif 'core::' in s[:40] : k = p
                else: continue
                k = k.rstrip(':')
            n[k] += 1; crates[k].add(c)
t = sum(n.values()); a = 0
print(t, 'calls,', len(n), 'names')
for i, (k, v) in enumerate(n.most_common(int(sys.argv[2]) if len(sys.argv) > 2 else 120)):
    a += v; print(f'{i + 1:4} {k:44} {v:6} {100 * a / t:5.1f}% {len(crates[k]):3} crates')
