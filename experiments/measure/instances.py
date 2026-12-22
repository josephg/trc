#!/usr/bin/env python3
"""instances.py DIR.. : instances per generic fn or method, from the mono items that rustc lists.
Each DIR holds one file per crate of a build, named CRATE.anything, made with a RUSTC_WRAPPER that runs
  RUSTC_BOOTSTRAP=1 rustc "$@" -Zprint-mono-items=yes > DIR/$CRATE_NAME.$$
Crates of std, closures, shims, and impls for references and tuples are left out, as are Opt and Res of minigen's
profile `real`, which stand for Option and Result."""
import collections, glob, os, re, sys
STD = ('std', 'core', 'alloc', 'hashbrown', 'proc_macro')

def close(s, i):
    d = 0
    for j in range(i, len(s)):
        if s[j] == '<': d += 1
        elif s[j] == '>' and s[j-1] != '-':
            d -= 1
            if d == 0: return j
    raise ValueError(s)

def strip(s):
    """The path without generic arguments, and whether there were any besides lifetimes."""
    if s.startswith('<'):                       # <Self as Trait>::name
        j = close(s, 0); inner, rest = s[1:j], s[j+1:]; d = 0; k = None
        for q, c in enumerate(inner):
            if c in '<([': d += 1
            elif c in '>)]' and inner[q-1:q] != '-': d -= 1
            elif d == 0 and inner.startswith(' as ', q): k = q; break
        me, a = strip(inner[:k] if k else inner); tail, b = strip(rest)
        return f'<{me}' + (f' as {strip(inner[k+4:])[0]}' if k else '') + f'>{tail}', a or b
    out, args, i = '', False, 0
    while i < len(s):
        if s[i] == '<':
            j = close(s, i); args |= bool(re.sub(r"'\w+,? ?", '', s[i+1:j]).strip()); i = j + 1; out = out.removesuffix('::')
        else: out += s[i]; i += 1
    return out, args

for d in sys.argv[1:]:
    inst, plain = collections.defaultdict(set), set()
    for f in glob.glob(d + '/*'):
        crate = os.path.basename(f).split('.')[0]
        for l in open(f, errors='replace'):
            if not l.startswith('MONO_ITEM fn ') or '{' in l: continue
            s = l[13:].split(' @@')[0]
            try: k, generic = strip(s)
            except ValueError: continue
            head = re.match(r'<?&*(?:mut )?([a-z_0-9]+)::', k)
            if head and head[1] in STD or re.match(r'<[&(\[].* as ', k) or re.match(r'<?(Opt|Res)\b', k): continue
            if not head: k = crate + '!' + k
            if generic: inst[k].add(s.replace(crate + '::', ''))
            else: plain.add(k)
    v = sorted(map(len, inst.values())); n = len(v); q = lambda p: v[int((n - 1) * p)]
    print(f'{os.path.basename(d.rstrip("/")):20} generic fns {n} instances {sum(v)} non-generic fns {len(plain)}: mean {sum(v)/n:.2f}, '
          f'one instance {100*v.count(1)//n}%, p50 {q(.5)} p75 {q(.75)} p90 {q(.9)} p95 {q(.95)} p99 {q(.99)} max {v[-1]}')
