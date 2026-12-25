#!/usr/bin/env python3
"""only_mini.py [--mir-only] FILES.. : finds what rustc accepts but SPEC excludes, since rustc as the oracle does not.

From MIR: calls into core or std, which is what operators on references, `Option`, floats' methods and so on become,
except those SPEC 6.6 and 11.3 list. From THIR (slow on large files): implicit `&&T` to `&T` (SPEC 6.3).
Prints one line per finding; exit status 1 if there are any. Uses unstable flags, hence RUSTC_BOOTSTRAP."""
import os, re, subprocess, sys
sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../tools'))
import rustversion  # rustc of the version that we follow

ALLOWED = re.compile(r'wrapping_(add|sub|mul|neg)$|^(core|std)::ptr::(const|mut)_ptr::<impl .*>::(is_null|add|read|write)$|'
                     r'size_of(::<.*>)?$|::len$|<impl str>::as_bytes$|^<.* as Clone>::clone$|'
                     # what `for` over a range is made of
                     r'^<(std::ops::)?Range(Inclusive)?<\w+> as (Iterator|IntoIterator)>::(next|into_iter)$|^(std::ops::)?RangeInclusive::<\w+>::new$|'
                     # range indexing of arrays and slices
                     r'^<\[.*\] as (std::ops::)?Index(Mut)?<(std::ops::)?Range\w*(<usize>)?>>::index(_mut)?$')
OPERATOR = r'(Add|Sub|Mul|Div|Rem|BitAnd|BitOr|BitXor|Shl|Shr)(Assign)?|Neg|Not|Partial(Eq|Ord)|Ord|Eq|Deref(Mut)?|Index(Mut)?|From|Into|Iterator|IntoIterator|Default'

def rustc(kind, f):
    r = subprocess.run(['rustc', '--edition', '2021', '-A', 'warnings', '-Zunpretty=' + kind, f], env=dict(os.environ, RUSTC_BOOTSTRAP='1'), capture_output=True, text=True)
    if r.returncode: sys.exit(f'{f}: rejected by rustc\n{r.stderr[:500]}')
    return r.stdout

def callee(line):
    """`_3 = path::<T>(args) -> [..]`: the path."""
    m = re.match(r'\s+(?:_\d+|\(.*?\)) = (.*) -> ', line)
    if not m: return None
    s, depth = m[1], 0
    for i, c in enumerate(s):
        if c == '<': depth += 1
        elif c == '>' and s[i - 1] != '-': depth -= 1
        elif c == '(' and depth == 0: return s[:i]
    return None

def calls(f, text):
    own = set(re.findall(r'\btrait\s+(\w+)', text))
    for line in rustc('mir', f).splitlines():
        c = callee(line)
        if not c or ALLOWED.search(c): continue
        t = re.search(r' as (?:[\w:]*::)?(\w+)(?:<.*>)?>::\w+', c)
        if re.match(r'(core|std|alloc)::\w', c) or (t and t[1] not in own and re.fullmatch(OPERATOR, t[1])):
            yield 'uses ' + c

def coercions(f):
    """Borrows whose operand is dereferenced twice without anything written, other than receivers of methods."""
    stack = []  # (indent, node kind or field, span)
    span = None
    for line in rustc('thir-tree', f).splitlines():
        body = line.lstrip(' ')
        ind = len(line) - len(body)
        while stack and stack[-1][0] >= ind: stack.pop()
        if body.startswith('span: ') and stack and stack[-1][1] == 'Expr {': stack[-1][2] = body[6:]
        stack.append([ind, body, None])
        if body == 'Deref {':
            ex = [s for s in stack if s[1] == 'Expr {']
            ks = [s for s in stack if s[1] in ('Deref {', 'Borrow (')]
            if len(ks) >= 3 and [k[1] for k in ks[-3:]] == ['Borrow (', 'Deref {', 'Deref {'] and len(ex) >= 3 and ex[-1][2] == ex[-2][2] == ex[-3][2]:
                # In a method call `from_hir_call` is false, and the receiver comes first.
                yield ex[-1][2], stack

def main():
    args = sys.argv[1:]
    mir_only = '--mir-only' in args
    bad = 0
    for f in (a for a in args if a != '--mir-only'):
        found = sorted(set(calls(f, open(f).read())))
        if not mir_only:
            src = open(f).read().split('\n')
            for span, _ in coercions(f):
                l, c1, l2, c2 = map(int, re.search(r':(\d+):(\d+): (\d+):(\d+)', span).groups())
                rest = src[l2 - 1][c2 - 1:]
                if not rest.startswith('.'):  # else a receiver or a field access
                    found.append(f'line {l}: `{src[l - 1][c1 - 1:c2 - 1]}` is dereferenced implicitly')
        for x in dict.fromkeys(found): print(f'{f}: {x}')
        bad += len(found)
    sys.exit(bad > 0)
main()
