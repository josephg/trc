#!/usr/bin/env python3
"""regfuzz.py --cc COMPILER [--flags=OPTIONS_FOR_IT] [-n PROGRAMS] [-s SEED] [-b PROGRAMS_IN_A_FILE] [-j JOBS] [-t TARGET,..] [--save DIR | --expect DIR] [--reduce SEED] [--show SEED]
Random programs that press the register allocator and the addresses that wait: 128 bits, wide pointers and structs in arrays, by variable index;
references and locals that change inside arguments, indices and operators; many live values, floats among them; divisions and shifts by variables; copies
of structs and calls with 0 to 12 arguments between; loops and blocks that `break` with a value. Nothing panics and `usize` only counts, so that one
answer, that of rustc (where release differs from debug, there is a note), holds for all targets.
Many programs go into one file, each a module: rustc is what takes the time. What rustc rejects is left out and counted.
--layers: other programs, of small fns in layers. The lowest search through a fn pointer or compute, those above hand their `Option`, `Result` or pair on with `?`, `map`, `map_or`, `match`
and the like, set one or two variables on some ways, go over slices with loops that end early, and count in small numbers and in arrays that change between two reads. What `-O` makes of the
lower ones, a choice without a jump for instance, is taken in by those above. (`--reduce` is not for these.)
--passes: each file also with each single optimisation switched off (`-C opt=-NAME`): one often covers up what another one does wrong. rustc is asked once.
--save DIR keeps the answers, --expect DIR takes them from there instead of asking rustc (the same -s, -n and -b): for a Mac without load.
--reduce SEED[:FN] cuts the program down as long as COMPILER still gets it wrong. `--cc rustc` compares rustc with optimisations to rustc without."""
import argparse, hashlib, os, random, re, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow
INTS = ['u8', 'i8', 'u16', 'i16', 'u32', 'i32', 'u64', 'i64', 'u128', 'i128']; FLS = ['f32', 'f64']; NUM = INTS + FLS
def bits(t): return int(t[1:])
# Other types: ('A', T, N) array, ('R', T) reference, ('L', T) slice of 4 or more, ('Q', T) and ('K', T) the same for 'static, ('S', I) struct,
# ('T', T..) tuple, ('O', T) Option. Whatever is a `P` is a raw pointer to an array that changes.
class N:
    """A piece of the program: its type, or 's' for statements, and strings and other pieces."""
    __slots__ = 't', 'p'
    def __init__(s, t, *p): s.t = t; s.p = list(p)
    def __str__(s): return ''.join(map(str, s.p))
class Gen:
    def __init__(s, seed):
        s.r = random.Random(seed); s.n = 0; s.statics = {}; s.out = []; s.structs = []; s.cache = {}
        r = s.r
        for i in range(r.randint(2, 4)): s.structs.append([s.ftype(i) for _ in range(r.choice([1, 2, 2, 3, 3, 4, 5, 6, 8]))])
        s.helpers = [([('R', r.choice([s.st(), s.scalar()])) if j < 2 and r.random() < .5 else s.ptype() for j in range(k)], s.rtype()) for k in [0, 1, 2, 2, 3, 3, 4, 5, 6, 7, 8, 9, 10, 12]]
        s.fns = [s.fn(i) for i in range(6)]
    def id(s, p): s.n += 1; return f'{p}{s.n}'
    def scalar(s): return s.r.choice(['u64', 'u64', 'u128', 'u128', 'i128', 'f64', 'f64', 'f32', 'u8', 'i8', 'u16', 'i16', 'u32', 'i32', 'i64', 'bool'])
    def ftype(s, i):
        k = s.r.random()
        if k < .6: return s.scalar()
        if k < .7: return ('A', s.scalar(), s.r.choice([4, 4, 8]))
        if k < .78: return ('K', s.r.choice(['u64', 'u8', 'u128']))
        if k < .84: return ('T', *(s.scalar() for _ in range(s.r.randint(2, 3))))
        if k < .9: return ('O', s.r.choice(['u128', 'u32', 'f64', ('Q', 'u64')]))
        return ('S', s.r.randrange(i)) if i else ('Q', s.scalar())
    def st(s): return ('S', s.r.randrange(len(s.structs)))
    def ptype(s):
        k = s.r.random(); r = s.r
        if k < .5: return s.scalar()
        if k < .62: return s.st()
        if k < .74: return ('R', s.st() if r.random() < .6 else s.scalar())
        if k < .84: return ('L', r.choice([s.st(), s.scalar(), ('K', 'u64'), ('Q', s.st())]))
        if k < .9: return ('T', s.scalar(), s.scalar())
        return r.choice([('A', s.scalar(), 4), ('O', 'u128'), ('O', 'u32'), ('R', ('A', s.st(), 4))])
    def rtype(s): return s.r.choice([s.scalar(), s.scalar(), s.scalar(), s.st(), ('Q', s.scalar()), ('K', 'u64'), ('T', s.scalar(), s.scalar()), ('O', 'u128')])
    def name(s, t):
        if isinstance(t, str): return t
        k = t[0]
        if k == 'A': return f'[{s.name(t[1])}; {t[2]}]'
        if k == 'S': return f'S{t[1]}'
        if k == 'T': return '(' + ', '.join(map(s.name, t[1:])) + ')'
        if k == 'O': return f'Option<{s.name(t[1])}>'
        if k == 'P': return f'*mut {s.name(t[1])}'
        a = "'static" if k in 'QK' else "'a"
        return f'&{a} [{s.name(t[1])}]' if k in 'LK' else f'&{a} {s.name(t[1])}'
    # ---- values without variables
    def lit(s, t):
        r = s.r
        if t == 'bool': return r.choice(['true', 'false'])
        if t in FLS: return r.choice(['0.0', '1.0', '2.5', '0.1', '(-3.0)', '1e9', '(-0.5)', '7.25']).replace(')', t + ')') if 0 else f'({r.choice(["0.0", "1.0", "2.5", "0.1", "-3.0", "1e9", "-0.5", "7.25"])} as {t})'
        w = bits(t); k = r.random(); v = r.randint(0, 9) if k < .5 else r.getrandbits(r.randint(1, w))
        if t[0] == 'i': v -= (v >> w - 1) << w
        return f'({v}{t})' if v < 0 else f'{v}{t}'
    def const(s, t):
        """A constant of any type, for statics."""
        if isinstance(t, str): return s.lit(t)
        k = t[0]
        if k == 'A': return '[' + ', '.join(s.const(t[1]) for _ in range(t[2])) + ']'
        if k == 'S': return f'S{t[1]} {{ ' + ', '.join(f'f{i}: {s.const(u)}' for i, u in enumerate(s.structs[t[1]])) + ' }'
        if k == 'T': return '(' + ', '.join(map(s.const, t[1:])) + ')'
        if k == 'O': return f'None::<{s.name(t[1])}>' if s.r.random() < .3 else f'Some({s.const(t[1])})'
        g = s.static(t[1]); return f'&{g}' if k in 'KL' else f'&{g}[{s.r.randrange(8)}]'
    def static(s, t):
        if t not in s.statics: s.statics[t] = None; v = s.const(('A', t, 8)); s.statics[t] = (f'G{len(s.out)}', v); s.out.append(f'static G{len(s.out)}: [{s.name(t)}; 8] = {v};')
        return s.statics[t][0]
    def of(s, t, h, k=0):
        """A value of type t out of the u64 `h`."""
        x = f'{h}.rotate_left({k % 64})'
        if t == 'bool': return f'{x} & 1 == 1'
        if t in ('u128', 'i128'): return f'(({x} as u128) << 64 | !{h} as u128) as {t}'
        if isinstance(t, str): return f'({x} >> 40) as {t}' if t in FLS else f'{x} as {t}'
        c = t[0]
        if c == 'S': return f'S{t[1]} {{ ' + ', '.join(f'f{i}: {s.of(u, h, k * 5 + i * 7 + 3)}' for i, u in enumerate(s.structs[t[1]])) + ' }'
        if c == 'T': return '(' + ', '.join(s.of(u, h, k * 5 + i * 9 + 1) for i, u in enumerate(t[1:])) + ')'
        if c == 'A': return '[' + ', '.join(s.of(t[1], h, k * 3 + i * 11) for i in range(t[2])) + ']'
        if c == 'O': return f'if {x} & 3 == 0 {{ None }} else {{ Some({s.of(t[1], h, k + 1)}) }}'
        g = s.static(t[1]); return f'&{g}[({x} & 3) as usize..]' if c in 'KL' else f'&{g}[({x} & 7) as usize]'
    def mix(s, t, x):
        """Statements that mix the value of the place x into `h`."""
        if t in FLS: return f'h = mix(h, bits({x} as f64)); '
        if t in ('u128', 'i128'): return f'h = mix(mix(h, {x} as u64), ({x} >> 64) as u64); '
        if isinstance(t, str): return f'h = mix(h, {x} as u64); '
        k = t[0]
        if k == 'S': return ''.join(s.mix(u, f'{x}.f{i}') for i, u in enumerate(s.structs[t[1]]))
        if k == 'T': return ''.join(s.mix(u, f'{x}.{i}') for i, u in enumerate(t[1:]))
        if k == 'A': i = s.id('i'); return f'let mut {i} = 0; while {i} < {t[2]} {{ {s.mix(t[1], f"{x}[{i}]")}{i} += 1; }} '
        if k == 'O': v = s.id('o'); return f'if let Some({v}) = {x} {{ {s.mix(t[1], v)}}} else {{ h = mix(h, 5); }} '
        if k in 'KL': return f'h = mix(h, {x}.len() as u64); ' + s.mix(t[1], f'{x}[0]') + s.mix(t[1], f'{x}[3]')
        return s.mix(t[1], f'(*{x})')
    # ---- places
    def paths(s, T, t, d=4):
        """All ways from a value of type T to a t: lists of steps."""
        key = (T, t, d)
        if key in s.cache: return s.cache[key]
        o = []; same = T == t or isinstance(T, tuple) and (T[0], t[0]) in (('Q', 'R'), ('K', 'L')) and T[1] == t[1]
        if same: o.append(())
        if d and isinstance(T, tuple):
            k = T[0]
            if k == 'S': c = [(f'.f{i}', u) for i, u in enumerate(s.structs[T[1]])]
            elif k == 'T': c = [(f'.{i}', u) for i, u in enumerate(T[1:])]
            elif k == 'A': c = [(T[2] - 1, T[1])]
            elif k in 'LK': c = [(3, T[1])]
            elif k in 'RQP': c = [('*', T[1])]
            else: c = []
            for st, u in c: o += [(st, *q) for q in s.paths(u, t, d - 1)]
        s.cache[key] = o[:60]; return s.cache[key]
    def place(s, t, d, write=False, ref=False):
        """A place of type t, or None. `ref`: one that a reference may last to."""
        r = s.r; c = []
        for v, T, m, dep in s.vars:
            for q in s.paths(T, t):
                if v == s.no and len(q) < 2: continue
                deref = isinstance(T, tuple) and T[0] in 'RQLK'
                if write and not ((T[0] == 'P' or m) and s.owned(T, q)): continue
                if ref and not (T[0] != 'P' and (deref or not m and dep == 0)): continue
                c.append((v, T, q, m))
        if not c: return None
        c = [x for x in c if x[0] == s.want] or c
        v, T, q, m = r.choice(c); e = [v]
        s.uses.add(v)
        for x in q:
            if x == '*': e = ['(*', *e, ')']
            elif isinstance(x, int):
                # The index may change what it is an index into: what lies between is read after it.
                if d > 0 and m and r.random() < .12: e = [*e, '[({ ', *s.change([v], r.choice(INTS), d - 1), f' }} & {x}) as usize]']
                else: e = [*e, '[', s.index(x, d - 1), ']']
            else: e = [*e, x]
        return N(t, *e)
    def owned(s, T, q):
        if T[0] == 'P': T = T[1]; q = q[1:]
        for x in q:
            if T[0] in 'RQLK': return False
            T = s.structs[T[1]][int(x[2:])] if T[0] == 'S' else T[1 + int(x[1:])] if T[0] == 'T' else T[1]
        return True
    def index(s, m, d):
        r = s.r
        if r.random() < .2 or s.left <= 0: return N('usize', str(r.randint(0, m)))
        i = [v for v, T, _, _ in s.vars if T == 'usize']
        if i and r.random() < .4: return N('usize', r.choice(i), f' & {m}')
        return N('usize', '(', s.ex(r.choice(['u64', 'u32', 'u8', 'i64', 'u128']), d), f' & {m}) as usize')
    # ---- expressions
    def ex(s, t, d, arg=False):
        r = s.r; s.left -= 1
        if d <= 0 or s.left <= 0:
            p = s.place(t, 0) if r.random() < .8 else None
            if not p and t in NUM and r.random() < .7: u = r.choice(NUM); p = s.place(u, 0); p = p and N(t, '(', p, f' as {t})')
            return p or s.simple(t)
        k = r.random()
        if t in NUM and r.random() < .12: # many values wait for the last one
            n = r.randint(4, 10); return N(t, *(y for _ in range(n) for y in ('(', s.ex(t, d - 2), r.choice([' + ', ' * ', ' - ']) if t in FLS else r.choice([' ^ ', ' | ', ' & ', ' ^ ']))), s.ex(t, d - 1), ')' * n)
        if k < .28:
            p = s.place(t, d)
            if p: return p
        if s.flat and k < .53: k = r.uniform(.53, 1)
        if k < .36: return s.block(t, d)
        if k < .41: return N(t, 'if ', s.ex('bool', d - 1), ' { ', s.ex(t, d - 1), ' } else { ', s.ex(t, d - 1), ' }') if arg else N(t, '(if ', s.ex('bool', d - 1), ' { ', s.ex(t, d - 1), ' } else { ', s.ex(t, d - 1), ' })')
        if k < .53:
            c = [i for i, h in enumerate(s.helpers) if h[1] == t or isinstance(t, tuple) and (h[1][0], t[0]) in (('Q', 'R'), ('K', 'L')) and h[1][1] == t[1]]
            if c: i = r.choice(c); return N(t, *s.call(i, d))
        if isinstance(t, tuple):
            c = t[0]
            if c == 'S':
                f = s.structs[t[1]]
                if len(f) > 1 and r.random() < .4:
                    i = r.sample(range(len(f)), r.randint(1, len(f) - 1)); p = s.place(t, d)
                    if p: return N(t, f'S{t[1]} {{ ', *(y for j in i for y in (f'f{j}: ', s.ex(f[j], d - 1), ', ')), '..', p, ' }')
                return N(t, f'S{t[1]} {{ ', *(y for j, u in enumerate(f) for y in (f'f{j}: ', s.ex(u, d - 1), ', ')), '}')
            if c == 'T': return N(t, '(', *s.args(t[1:], d, set()), ')')
            if c == 'A': return N(t, '[', s.ex(t[1], d - 1), f'; {t[2]}]') if r.random() < .3 else N(t, '[', *s.args([t[1]] * t[2], d, set()), ']')
            if c == 'O': return N(t, 'Some(', s.ex(t[1], d - 1), ')')
            if c == 'R':
                p = s.place(t[1], d, ref=True)
                if p: return N(t, '&', p)
                return N(t, '&{ ', s.ex(t[1], d - 1), ' }') if arg else s.simple(t)
            if c == 'L':
                p = s.place(('A', t[1], 8), d, ref=True)
                if p: return N(t, '&', p, '[', s.index(3, d), '..]')
                p = s.place(('A', t[1], 4), d, ref=True)
                if p: return N(t, '&', p, '[..]')
            return s.simple(t)
        if t == 'bool':
            if k < .85:
                u = r.choice(NUM + ['u128', 'i128', s.st(), ('O', 'u128'), ('T', 'u128', 'f64')]); op = r.choice(['==', '!=', '<', '>', '<=', '>=']) if isinstance(u, str) else r.choice(['==', '!='])
                s.uses, old = set(), s.uses; p = s.ex(u, d - 1); c = [v for v, _, m, _ in s.vars if m and v in s.uses]; s.uses |= old
                if c and r.random() < .5: q = N(u, '({ ', *s.change(c, u, d), ' })')
                else: q = s.ex(u, d - 1)
                return N(t, '(', p, f' {op} ', q, ')')
            if k < .9: return N(t, '!', s.ex(t, d - 1))
            return N(t, '(', s.ex(t, d - 1), r.choice([' && ', ' || ', ' & ', ' ^ ']), s.ex(t, d - 1), ')')
        if k < .62: u = r.choice(NUM + ([] if t in FLS else ['bool'])); return N(t, '(', s.ex(u, d - 1), f' as {t})')
        a = b = None
        if t in ('u128', 'i128') and r.random() < .4: a, b = s.place(t, 1), s.place(t, 1) # the addresses of both wait
        a, b = a or s.ex(t, d - 1), b or s.ex(t, d - 1)
        if t in FLS: return N(t, '(', a, r.choice([' + ', ' - ', ' * ', ' / ']), b, ')') if k < .95 else N(t, '(-', a, ')')
        w = bits(t)
        if k < .7: return N(t, '(', a, r.choice([' / ', ' % ']), '(', b, f' | 1{t}))') if t[0] == 'u' else N(t, '((', a, ' >> 1u32)', r.choice([' / ', ' % ']), '(', b, f' | 1{t}))')
        if k < .78: u = r.choice(['u32', 'u8', 'u64', t]); return N(t, '(', a, r.choice([' << ', ' >> ']), '(', s.ex(u, d - 1), f' & {w - 1}))')
        if k < .8: return N(t, a, r.choice(['.rotate_left(', '.rotate_right(']), s.ex('u32', d - 1), ')')
        if k < .86: return N(t, '((', a, ' >> 2u32)', r.choice([' + ', ' + ', ' - ']) if t[0] == 'i' else ' + ', '(', b, ' >> 2u32))')
        if k < .93: return N(t, a, r.choice(['.wrapping_add(', '.wrapping_sub(', '.wrapping_mul(']), b, ')')
        return N(t, '(', a, r.choice([' & ', ' | ', ' ^ ']), b, ')')
    def simple(s, t):
        if isinstance(t, tuple) and t[0] in 'RQLK': g = s.static(t[1]); return N(t, f'&{g}[{s.r.randint(0, 3)}..]' if t[0] in 'LK' else f'&{g}[{s.r.randint(0, 7)}]')
        return N(t, s.const(t))
    def call(s, i, d):
        ps = s.helpers[i][0]
        if s.r.random() < .4 and ps and ps[0][0] == 'R' and ps[0][1][0] == 'S':
            u = s.uses; s.uses = set(); p = s.place(ps[0][1], d, ref=True); mine = s.uses; s.uses = u | mine
            if p: return [p, f'.m{i}(', *s.args(ps[1:], d, mine), ')']
        return [f'g{i}(', *s.args(ps, d, set()), ')']
    def change(s, hot, t, d):
        """One of the variables `hot` changes, then a value of type t: mostly without calls and jumps, which would save what waits."""
        old = s.hot, s.flat; s.hot = hot; s.flat = s.flat or s.r.random() < .7; o = [s.assign(d - 1) or '', s.ex(t, d - 1)]; s.hot, s.flat = old; return o
    def args(s, ts, d, hot):
        """Values one after the other. What a later one changes is often what an earlier one refers to."""
        o = []; gone = set() # up to three references that addresses wait on, each changed later in an argument of its own
        w = [v for v, T, m, _ in s.vars if m and T[0] in 'RL']; w = s.r.sample(w, min(len(w), s.r.randint(1, 3))) if s.r.random() < .7 else []
        for t in ts:
            s.want = next((v for v in w if v not in hot), None); u = s.uses; s.uses = set(); c = [v for v, _, m, _ in s.vars if m and v in hot]
            if c and s.want is None and s.r.random() < .7 or c and s.r.random() < .4:
                x = s.r.choice([v for v in c if v in w and v not in gone] or c); gone.add(x); o += ['{ ', *s.change([x], t, d), ' }, ']
            else: o += [s.ex(t, d - 1, True), ', ']
            if t[0] in 'RLSA' and not isinstance(t, str): hot = hot | s.uses
            s.uses |= u
        s.want = None; return o
    def block(s, t, d):
        """A block with statements, often one that changes a variable while the values around it wait."""
        r = s.r; n = len(s.vars); s.depth += 1; k = r.random()
        if k < .4: a = s.assign(d - 1); e = N(t, '{ ', a or '', s.ex(t, d - 1), ' }')
        elif k < .6: a = [s.stmt(d - 1) for _ in range(r.randint(1, 2))]; e = N(t, '{ ', *a, s.ex(t, d - 1), ' }')
        elif k < .8: l = s.id("'l"); a = s.assign(d - 1); e = N(t, f'{l}: {{ if ', s.ex('bool', d - 1), f' {{ break {l} ', s.ex(t, d - 1), '; } ', a or '', s.ex(t, d - 1), ' }')
        else: i = s.id('n'); a = s.assign(d - 1); e = N(t, f'{{ let mut {i} = 0; loop {{ {i} += 1; ', a or '', 'if ', s.ex('bool', d - 1), f' || {i} > {r.randint(0, 3)} {{ break ', s.ex(t, d - 1), '; } } }')
        s.depth -= 1; del s.vars[n:]; return N(t, '(', e, ')')
    # ---- statements
    def assign(s, d):
        """A variable gets a new value: often a reference."""
        r = s.r; c = [(v, T) for v, T, m, dep in s.vars if m and T != 'usize']
        w = [x for x in c if x[1][0] in 'RL']
        if not c: return None
        if s.hot and r.random() < .9: c = w = [x for x in c if x[0] in s.hot] or c
        v, T = r.choice(w if w and r.random() < .6 else c); old, s.no = s.no, v; e = s.ex(T, d); s.no = old; return N('s', f'{v} = ', e, '; ')
    def inner(s, n, d):
        """A statement of a block that knows the first n variables, on its own."""
        v = s.vars; s.vars = v[:n]; e = s.stmt(d - 1); s.vars = v; return N('s', '{ ', e, '} ')
    def stmt(s, d):
        r = s.r; k = r.random()
        if s.left <= 0: return N('s', '')
        if k < .3:
            T = r.choice([s.ptype(), s.scalar()]); e = s.ex(T, d); v = s.id('v'); m = r.random() < .6; s.vars.append((v, T, m, s.depth)); return N('s', f'let {"mut " if m else ""}{v}: {s.name(T).replace(chr(39) + "a ", "")} = ', e, '; ')
        if k < .5: return s.assign(d) or N('s', '')
        if k < .8:
            t = r.choice([s.scalar(), s.scalar(), s.st(), ('K', 'u64')]); p = s.place(t, d, write=True)
            if not p: return N('s', '')
            if t in INTS and r.random() < .7:
                k = r.random()
                if k < .6: return N('s', p, r.choice([' ^= ', ' |= ', ' &= ']), s.ex(t, d), '; ')
                if k < .8: return N('s', p, r.choice([' /= ', ' %= ']) if t[0] == 'u' else ' ^= ', '(', s.ex(t, d), f' | 1{t}); ')
                return N('s', p, r.choice([' <<= ', ' >>= ']), '(', s.ex(r.choice(['u32', 'u8', t]), d), f' & {bits(t) - 1}); ')
            if t in FLS and r.random() < .7: return N('s', p, r.choice([' += ', ' -= ', ' *= ']), s.ex(t, d), '; ')
            return N('s', p, ' = ', s.ex(t, d), '; ')
        n = len(s.vars); s.depth += 1
        if k < .87: e = N('s', 'if ', s.ex('bool', d - 1), ' { ', s.inner(n, d), s.inner(n, d), '} else { ', s.inner(n, d), '} ')
        elif k < .94:
            i = s.id('i'); s.vars.append((i, 'usize', False, s.depth)); e = N('s', f'let mut {i} = 0usize; while {i} < {r.randint(1, 4)} {{ ', *(s.stmt(d - 1) for _ in range(r.randint(1, 3))), f'{i} += 1; }} ')
        else:
            v = s.id('w'); u = r.choice(['u128', 'u32']); x = s.ex(('O', u), d - 1); s.vars.append((v, u, False, s.depth)); e = N('s', 'match ', N(('O', u), '(', x, ')'), f' {{ Some({v}) => {{ ', s.inner(n + 1, d), '} None => { ', s.inner(n, d), '} } ')
        s.depth -= 1; del s.vars[n:]; return e
    def fn(s, i):
        r = s.r; s.uses = set(); s.hot = []; s.want = s.no = None; s.depth = 0; lean = r.random() < .4; s.left = r.choice([12, 20, 30] if lean else [40, 80, 150, 250]); s.flat = lean and r.random() < .7
        ps = [s.ptype() for _ in range(r.randint(1, 7))] + ['u64', 'u32']; r.shuffle(ps)
        s.vars = [(f'p{j}', T, r.random() < .5, 0) for j, T in enumerate(ps)]; b = []
        head = f"#[inline(never)] unsafe fn f{i}<'a>(" + ', '.join(f'{v}: {s.name(T)}' for v, T, m, _ in s.vars) + ') -> u64 { ' + ''.join(f'let mut {v} = {v}; ' for v, _, m, _ in s.vars if m)
        for _ in range(r.randint(1, 3)):
            T = ('A', r.choice([s.st(), s.st(), 'u128', ('K', 'u64'), s.scalar(), ('T', 'u128', 'u64'), 'u128', ('Q', s.st()), ('Q', s.st())]), r.choice([4, 8])); v = s.id('a')
            b.append(N('s', f'let mut {v}: {s.name(T)} = ', N(T, s.arr(T)), '; '))
            if r.random() < .6: s.vars.append((v + 'p', ('P', T), False, 0)); b.append(N('k', f'let {v}p = &raw mut {v}; '))
            else: s.vars.append((v, T, r.random() < .5, 0))
        for _ in range(r.randint(0, 3)): # references that change
            v, T = r.choice([(v, T) for v, T, m, _ in s.vars if T[0] in 'ALRT'] or [(None, None)]); T = T and r.choice([('R', s.st()), ('L', T[1]) if T[0] in 'AL' else ('R', s.st()), ('R', s.scalar())])
            if T: v = s.id('o'); e = s.ex(T, 2); s.vars.append((v, T, True, 0)); b.append(N('s', f"let mut {v}: {s.name(T).replace(chr(39) + 'a ', '')} = ", e, '; '))
        for _ in range(0 if lean else r.randint(1, 5)): b.append(s.stmt(r.randint(2, 4)))
        for _ in range(r.randint(0, 3)): # two halves of each side, and up to two addresses
            t = r.choice(['u128', 'i128']); p, q = s.place(t, 1, write=True), s.place(t, 1)
            if p and q: b.append(N('s', p, r.choice([' ^= ', ' |= ', ' &= ', ' = !']), q, '; '))
        if lean: # one call: where a value waits too, all is copied first, and few addresses wait
            for _ in range(r.randint(1, 2)): i = r.choice([i for i, (q, _) in enumerate(s.helpers) if q and q[0][0] == 'R'] or [5]); v = s.id('v'); T = s.helpers[i][1]; b.append(N('s', f'let {v} = ', N(T, *s.call(i, 3)), '; ')); s.vars.append((v, T, False, 0))
        t = s.scalar(); e = s.ex(t, r.randint(2, 5)); tail = [N('s', s.mix(t, 'e'))]
        for v, T, _, dep in s.vars:
            if dep == 0 and r.random() < .7: tail.append(N('s', s.mix(T[1], f'(*{v})') if T[0] == 'P' else s.mix(T, v)))
        return head, b + [N('s', f'let e: {t} = ', e, '; '), 'let mut h = 1u64; ', *tail], 'h }', ps
    def arr(s, T):
        i = s.r.choice([v for v, u, _, _ in s.vars if u == 'u64'])
        if s.r.random() < .3: return f'*&{s.static(T[1])}' if T[2] == 8 else '[' + ', '.join(f'{s.static(T[1])}[{k}]' for k in range(4)) + ']'
        return '[' + ', '.join(s.of(T[1], f'({i} ^ {k * 77})', k) for k in range(T[2])) + ']'
    def text(s, fns=None, only=None):
        r = random.Random(1); f = []; m = []
        for i, (ps, t) in enumerate(s.helpers):
            q = ', '.join(f'x{j}: {s.name(T)}' for j, T in enumerate(ps))
            b = 'let mut h = %du64; ' % (i + 3) + ''.join(s.mix(T, f'x{j}') for j, T in enumerate(ps)) + s.of(t, 'h', i)
            f.append(f"#[inline(never)] fn g{i}<'a>({q}) -> {s.name(t)} {{ {b} }}")
            if ps and ps[0][0] == 'R' and ps[0][1][0] == 'S': f.append(f"impl S{ps[0][1][1]} {{ #[inline(never)] fn m{i}<'a>(&'a self, {q.split(', ', 1)[1] if len(ps) > 1 else ''}) -> {s.name(t)} {{ g{i}(self, {', '.join(f'x{j}' for j in range(1, len(ps)))}) }} }}")
        for i, (h, b, e, ps) in enumerate(fns or s.fns):
            if only is not None and i != only: continue
            f.append(h + ''.join(map(str, b)) + e)
            for k in range(3): m.append(f'h64(unsafe {{ f{i}({", ".join(s.of(T, f"mix({k * 3}, {j})", j) for j, T in enumerate(ps))}) }}); nl(10);')
        for i, x in enumerate(s.structs): f.append(f'#[derive(Clone, Copy, PartialEq)] struct S{i} {{ ' + ', '.join(f'f{j}: {s.name(T)}' for j, T in enumerate(x)) + ' }')
        return '\n'.join(s.out + f) + '\npub fn main() { ' + ' '.join(m) + ' }\n'
class Layers:
    """The programs of `--layers`: fns `l: &[u8], a: usize, b: usize`, each of which calls those before it."""
    TYPES = {'n': 'usize', 'o': 'Option<usize>', 'e': 'Result<usize, u8>', 'p': '(usize, usize)', 'q': '(usize, Option<usize>)', 'b': 'bool',
             'w': 'W<Box<[usize; 9]>>', 'v': 'W<usize>'}
    GIVEN = [(0, 0), (3, 1), (13, 101)]

    SMALL = ['u8', 'i8', 'u16', 'i16', 'u32', 'i32']

    def __init__(self, seed):
        self.r, self.made, self.names = random.Random(seed), [], 0
        self.generic = 0  # how many of the fns `g0`.. there are
        self.steps = []  # fns `s0`.. that `merged` calls
        self.arrays = []  # those of the body that is made
        self.in_loop = False  # then nothing is called that may loop itself: twelve layers of that would never end

    def pick(self, *ways):
        return self.r.choice(ways)

    def name(self):
        self.names += 1
        return f'v{self.names}'

    def search(self):
        """The body of a fn of the lowest layer, that gives an `Option<usize>`."""
        call = self.pick('look(a as u8, s, e)', 'with(|s, e| look(b as u8, s, e), s, e)')
        found = self.pick(f'{call}?', f'match {call} {{ None => return None, Some(p) => p }}', f'if let Some(p) = {call} {{ p }} else {{ return None }}')
        far = self.pick('far(p, s)', 'p as usize - s as usize', 'unsafe { p.offset_from(s) } as usize')
        whole = [f'let p = {found}; Some({far})', f'{call}.map(|p| {far})', f'let p = {call}; if p.is_none() {{ return None; }} let p = p.unwrap(); Some({far})']
        return f'let l = &l[a.min(l.len())..]; let s = l.as_ptr(); let e = unsafe {{ s.add(l.len()) }}; {self.pick(*whole)}'

    def number(self, d, known):
        r = self.r
        if d <= 0 or r.random() < .3:
            return r.choice(known + ['a', 'b', 'l.len()', f'{r.choice([0, 1, 2, 7, 31])}usize'])
        x, y = (lambda: self.number(d - 1, known)), self.name()
        o = lambda: self.value('o', d - 1, known)
        k = r.random()
        if k < .3:
            return f'({self.small(r.choice(self.SMALL), d - 1, known)} as usize)'
        if k > .93:
            return self.told_twice(d, known)
        if k < .38 and self.arrays:
            return f'({r.choice(self.arrays)}[{x()} & 7] as usize)'
        if not self.in_loop:
            if k < .5:
                return self.over_slice(d, known)
            if .58 <= k < .66:
                return self.pick(self.same_slice, self.merged, self.in_order, self.in_memory, self.in_memory)(known)
            if k < .58 and self.generic:
                return f'g{r.randrange(self.generic)}::<{self.pick("u8", "u16", "i32", "u64")}>(l, {x()}, {x()}).up()'
        return self.pick(
            lambda: f'{x()}.{self.pick("wrapping_add", "wrapping_sub", "wrapping_mul")}({x()})', lambda: f'({x()} {self.pick("&", "|", "^")} {x()})', lambda: f'{x()}.{self.pick("min", "max")}({x()})',
            lambda: f'{o()}.map_or({x()}, |{y}| {self.number(d - 1, known + [y])})', lambda: f'{o()}.unwrap_or({x()})', lambda: f'(match {o()} {{ Some({y}) => {self.number(d - 1, known + [y])}, None => {x()} }})',
            lambda: f'{self.value("w", d - 1, known)}.0[{self.r.randrange(9)}]', lambda: f'{self.value("v", d - 1, known)}.0',
            lambda: f'(if {self.test(d - 1, known)} {{ {x()} }} else {{ {x()} }})', lambda: f'{self.value("p", d - 1, known)}.{self.pick(0, 1)}', lambda: f'({self.value("e", d - 1, known)}).unwrap_or_else(|{y}| {y} as usize)')()

    def small(self, t, d, known):
        """A number of the small type `t`, whose bits above that must never be seen."""
        n = lambda: f'({self.number(d - 1, known)} as {t})'
        if d <= 0 or self.r.random() < .2:
            return n()
        x = lambda: self.small(t, d - 1, known)
        bits = int(t[1:]) - 1
        other = self.r.choice(self.SMALL)
        by = f'(({self.number(d - 1, known)}) & {bits})'
        return self.pick(
            f'{x()}.{self.pick("wrapping_add", "wrapping_sub", "wrapping_mul")}({x()})', f'({x()} {self.pick("&", "|", "^")} {x()})', f'({x()} {self.pick("<<", ">>")} {by})',
            f'({self.small(other, d - 1, known)} as {t})', f'{x()}.wrapping_{self.pick("div", "rem")}({x()} | 1)', f'{x()}.rotate_{self.pick("left", "right")}({by} as u32)', f'{x()}.wrapping_neg()', f'(!{x()})',
            f'{x()}.checked_{self.pick("add", "sub", "mul")}({x()}).unwrap_or({n()})', f'{x()}.saturating_{self.pick("add", "sub")}({x()})', f'{x()}.{self.pick("min", "max")}({x()})',
            f'(if {x()} {self.pick("<", "<=", "==", "!=")} {x()} {{ {x()} }} else {{ {x()} }})', f'({x()}.{self.pick("count_ones", "leading_zeros", "trailing_zeros")}() as {t})')

    def part(self, known):
        """A part of `l` that is there."""
        x, y = (f'({self.number(1, known)}).min(l.len())' for _ in range(2))
        u, v = self.name(), self.name()
        return self.pick('l', f'&l[{x}..]', f'&l[..{x}]', f'{{ let ({u}, {v}) = ({x}, {y}); &l[{u}.min({v})..{u}.max({v})] }}', f'l.split_at({x}).{self.pick(0, 1)}', f'l.get({x}..{y}).unwrap_or(&[])')

    def over_slice(self, d, known):
        """A number that iterators find."""
        self.in_loop = True
        c = self.name()
        inner = lambda: self.number(1, known + [c])
        l = f'({self.part(known)}).iter(){self.pick("", ".rev()", ".skip(1)", ".take(5)")}.map(|{c}| *{c} as usize)'
        found = self.pick(f'{l}.filter(|{c}| {{ let {c} = *{c}; {self.test(1, known + [c])} }}).count()', f'{l}.fold({self.number(1, known)}, |s, {c}| s.wrapping_mul(3) ^ {inner()})', f'{l}.position(|{c}| {self.test(1, known + [c])}).unwrap_or({self.number(0, known)})',
                          f'{l}.map(|{c}| {inner()}).max().unwrap_or(1)', f'{l}.take_while(|{c}| {{ let {c} = *{c}; {self.test(1, known + [c])} }}).last().unwrap_or(2)', f'({self.part(known)}).windows(2).filter(|w| w[0] < w[1]).count()',
                          f'({self.part(known)}).chunks(3).map(|c| c[0] as usize ^ c.len()).fold(0, |s, x| s << 1 ^ x)', f'{l}.zip(l.iter()).filter(|({c}, x)| *{c} > **x as usize).count()')
        self.in_loop = False
        return found

    def told_twice(self, d, known):
        """A number from the outcome of a test, maybe its opposite, that decides about something and is a number itself."""
        b, x, y = self.name(), self.name(), self.name()
        n = lambda: self.number(d - 2, known)
        compared = f'(if {x} & 3 == {y} & 3 {{ {x}.cmp(&{y}) }} else {{ {self.pick(f"(({y} & 3) as f64).partial_cmp(&(({x} & 3) as f64)).unwrap()", f"({y} & 3).cmp(&({x} & 3))")} }}) {self.pick("==", "!=")} std::cmp::Ordering::{self.pick("Less", "Greater", "Equal")}'
        asked = self.pick(compared, compared, f'{x} < {y}', f'{x} & 7 == {y} & 7 || {x} < 9')
        used = [f'{b} as usize', f'!{b} as usize * 2', f'(if {b} {{ {x} }} else {{ {y} }})', f'(if !{b} {{ {x} }} else {{ 11 }})', f'({b} as u8 + 7) as usize']
        self.r.shuffle(used)
        return f'({{ let ({x}, {y}) = ({n()}, {n()}); let {b} = {self.pick("!", "")}({asked}); {" ^ ".join(used[:self.r.randint(2, 4)])} }})'

    # Total orders of an `E`, with a float or without.
    ORDERS = ['if x.0 == y.0 { x.1.cmp(&y.1) } else { y.0.partial_cmp(&x.0).unwrap() }', 'if x.0 != y.0 { x.0.partial_cmp(&y.0).unwrap() } else { y.1.cmp(&x.1) }', 'x.0.total_cmp(&y.0).then(x.1.cmp(&y.1))',
              'x.1.cmp(&y.1).then_with(|| y.0.partial_cmp(&x.0).unwrap())', '(x.1 & 7, x.0 as i32).cmp(&(y.1 & 7, y.0 as i32)).then(x.1.cmp(&y.1))', 'match x.0.partial_cmp(&y.0) { Some(Equal) | None => x.1.cmp(&y.1), Some(o) => o }']

    def elements(self, known, most):
        """An iterator over a few `E`."""
        i = self.name()
        return f'(0..{self.r.randint(0, most)}usize).map(|{i}| E((({i} * {self.r.choice([3, 5, 7])} ^ {self.number(0, known)}) % {self.r.randint(1, 4)}) as f64, {i}.wrapping_mul(37) % 19))'

    def merged(self, known):
        """A number from steps through two halves, as a sort merges them: pointers move on by the outcome of a comparison, and a fn hands them back."""
        k = len(self.steps)
        uses = [f'l = l.wrapping_add({self.pick("first", "!first")} as usize & 1);', f'r = r.wrapping_add({self.pick("first", "!first")} as usize);', 'if first { n ^= 5; } else { n += 3; }', 'n += first as usize;']
        self.r.shuffle(uses)
        uses = ' '.join(uses[:self.r.randint(2, 5)])
        said = self.pick('==', '==', '!=')
        self.steps.append(f'#[inline(always)] unsafe fn s{k}<L: FnMut(&E, &E) -> bool>(mut l: *const E, mut r: *const E, mut n: usize, f: &mut L) -> (*const E, *const E, usize) {{ unsafe {{ let first = {self.pick("!", "!", "")}f(&*r, &*l); '
                          f'let from = if {self.pick("", "!")}first {{ l }} else {{ r }}; n = n.wrapping_add((*from).1){self.pick("", " ^ (*l).1", ".wrapping_mul(31) ^ (*r).1")}; {uses} (l, r, n) }} }}\n'
                          f'#[inline(never)] unsafe fn m{k}<L: FnMut(&E, &E) -> bool>(v: &[E], f: &mut L) -> usize {{ unsafe {{ let half = v.len() / 2; let (mut l, mut r, mut n) = (v.as_ptr(), v.as_ptr().add(half), 0); for _ in 0..half {{ (l, r, n) = s{k}(l, r, n, f); }} n }} }}\n'
                          f'{self.pick("#[inline(always)] ", "")}fn b{k}(x: &E, y: &E) -> bool {{ use std::cmp::Ordering::*; ({self.r.choice(self.ORDERS)}) {said} {self.pick("Less", "Greater")} }}')
        call = f'&mut {self.pick("|x: &E, y: &E| ", "|x, y| ")}b{k}(x, y)'
        return f'({{ let v: Vec<E> = {self.elements(known, 12)}.collect(); (unsafe {{ m{k}(&v, {call}) }}) & 0xffff }})'

    def in_memory(self, known):
        """A number from a fn whose slice, as a parameter or a variable, has its address taken: then it lies in memory. Beside it small values are copied."""
        k, r = len(self.steps), self.r
        part = lambda: self.pick('b"other one"', '&v[v.len() / 2..]', '&v[..v.len().min(y & 7)]', 'w', '&v[(x & 3).min(v.len())..]')
        test = lambda: self.pick('x > y', 'x & 1 == 0', 'v.len() > 3', 'y & 3 != 1')
        does = [f'if {test()} {{ v = {part()}; }}', f'v = {part()};', 'cut(&mut v);', 'held(&v);', 'n = n.wrapping_mul(31) ^ v.len();', 'n = n.wrapping_mul(31) ^ length(&v);', f'let a = S1({self.pick("x", "y", "n")}); let b = a; held(&a); held(&b); n ^= b.0;',
                f'let a = (x as u32, {self.pick("y", "n")} as u8); let b = a; held(&a); held(&b); n ^= b.0 as usize ^ (b.1 as usize) << 9;', 'n = n.wrapping_mul(7) ^ v.first().map_or(300, |x| *x as usize);', f'if {test()} {{ let to = {part()}; let o = std::mem::replace(&mut v, to); n ^= o.len(); held(&o); }}',
                'let f = |i: usize| v.get(i).map_or(77, |x| *x as usize); n ^= f(x & 7); held(&f);', 'for i in 0..y & 3 { if v.len() > i { cut(&mut v); } n = n.wrapping_mul(3) ^ v.len(); }']
        body = [r.choice(does) for _ in range(r.randint(2, 5))]
        # Mostly a small copy, a new value, and both as a parameter: these are what other passes look at.
        body += [x for x in (does[6], does[r.randrange(2)]) if r.random() < .75]
        r.shuffle(body)
        body = ' '.join(body)
        param, begin = self.pick(("mut v: &'l [u8]", ''), ("mut v: &'l [u8]", ''), ("mut v: &'l [u8]", ''), ("w0: &'l [u8]", 'let mut v = w0; '))
        self.steps.append(f'{self.pick("#[inline(never)] ", "#[inline(never)] ", "")}fn s{k}<\'l>({param}, w: &\'l [u8], x: usize, y: usize) -> usize {{ {begin}let mut n = 1usize; {body} n.wrapping_mul(31) ^ v.len() ^ length(&v) << 5 }}')
        return f'(s{k}({self.part(known)}, l, {self.number(0, known)}, {self.number(0, known)}) & 0xffff)'

    def in_order(self, known):
        """A number from what the library sorts and searches by an order."""
        order = self.r.choice(self.ORDERS)
        sort = self.pick(f'v.sort_by(|x, y| {order});', f'v.sort_unstable_by(|x, y| {order});', f'v.sort_by(|y, x| {order});', f'let k = v.len() / 2; if k > 0 {{ v.select_nth_unstable_by(k, |x, y| {order}); v[..k].sort_by(|x, y| {order}); }}')
        find = self.pick('0usize', f'v.iter().max_by(|x, y| {order}).map_or(1, |x| x.1)', f'v.iter().min_by(|x, y| {order}).map_or(1, |x| x.1)', f'v.binary_search_by(|x| {{ let y = &E(1.0, 9); {order} }}).unwrap_or_else(|i| i + 100)', 'v.partition_point(|x| x.0 < 1.0)')
        return f'({{ use std::cmp::Ordering::*; let mut v: Vec<E> = {self.elements(known, 45)}.collect(); {sort} v.iter().fold({find}, |n, x| n.wrapping_mul(31) ^ x.1 ^ x.0 as usize) & 0xffff }})'

    def same_slice(self, known):
        """A number from several loops over the same slice, which is empty at first: each gives a reference to an element, or `None`."""
        self.in_loop = True
        s, i, sum_ = self.name(), self.name(), self.name()
        better = lambda: self.pick('if x > y { y } else { x }', 'if x < y { y } else { x }', 'match x.cmp(y) { std::cmp::Ordering::Greater => y, _ => x }', 'match y.cmp(x) { std::cmp::Ordering::Greater => y, _ => x }')
        one = lambda: self.pick(f'{s}.iter().min()', f'{s}.iter().max()', f'{s}.iter().reduce(|x, y| {better()})', f'{s}.iter().fold(None, |x: Option<&u8>, y| match x {{ Some(x) => Some({better()}), None => Some(y) }})',
                                f'{s}.iter().rev().max()', f'{s}.iter().min_by_key(|x| **x ^ 5)', f'{s}.iter().max_by(|x, y| y.cmp(x))', f'{s}.iter().skip(1).min()', f'{s}.first()', f'{s}.iter().find(|x| **x as usize == {self.number(0, known)})')
        rounds = []
        for _ in range(self.r.randint(1, 3)):
            x, y = one(), one()
            rounds.append(self.pick(f'if {x} != {y} {{ {sum_} ^= {i} + 1; }}', f'if {x}.copied() == {y}.copied() {{ {sum_} += 3; }}', f'let (x, y) = ({x}, {y}); {sum_} = {sum_}.wrapping_mul(31) ^ x.map_or(5, |x| *x as usize) ^ y.map_or(9, |y| *y as usize);',
                                    f'if let (Some(x), Some(y)) = ({x}, {y}) {{ {sum_} = {sum_} * 2 ^ (*x as usize + *y as usize); }}', f'{sum_} ^= match {x} {{ Some(x) => *x as usize, None => match {y} {{ Some(_) => 1000, None => 7 }} }};'))
        part = self.part(known)
        self.in_loop = False
        body = f'let {s} = &all[..{i}]; {" ".join(rounds)}'
        return f'({{ let all = {self.pick("", "&")}({part}){self.pick("", ".to_vec()")}; let mut {sum_} = 0usize; for {i} in 0..=all.len().min(5) {{ {body} }} {sum_} & 0xffff }})'

    def changes(self, sums, known, t):
        """What happens in a round of a loop: `sums` and arrays change, and it may go on at once, end, or leave the fn."""
        l = []
        for _ in range(self.r.randint(1, 4)):
            k = self.r.random()
            if k < .35:
                l.append(f'{self.r.choice(sums)} = {self.number(2, known + sums)};')
            elif k < .6 and self.arrays:
                a = self.r.choice(self.arrays)
                l.append(self.pick(f'{a}[{self.number(1, known + sums)} & 7] = {self.small("u16", 2, known + sums)};', f'{a}.swap({self.number(0, known)} & 7, {self.number(0, sums)} & 7);', f'let n = {self.number(1, known + sums)}; stir(&mut {a}, n);'))
            elif k < .75:
                l.append(f'if {self.test(1, known + sums)} {{ {self.r.choice(sums)} = {self.number(1, known + sums)}; {self.pick("continue", "break", "")} }}')
            elif k < .82:
                out = {'o': 'None', 'n': sums[0], 'b': 'false', 'e': 'Err(b as u8)', 'p': f'({sums[0]}, 1)', 'v': f'W({sums[0]})'}.get(t)
                l.append(f'if {self.test(1, known + sums)} {{ return {out}; }}' if out else '')
            else:
                l.append(f'{self.r.choice(sums)} {self.pick("^=", "|=", "&=")} {self.number(1, known + sums)};')
        return ' '.join(l)

    def loop(self, known, t):
        """Statements with a loop, and what they leave for those after them."""
        u, v, i, c = (self.name() for _ in range(4))
        start = f'let (mut {u}, mut {v}) = ({self.number(1, known)}, {self.number(0, known)});'
        end = f'({self.number(1, known)} & 15)'
        part = self.part(known)
        self.in_loop = True
        # What is the same in each round, and is computed in each.
        same = f'let {self.name()} = {self.number(2, known)};' if self.r.random() < .4 else ''
        round_ = same + ' ' + self.changes([u, v], known + [i] + ([c] if c else []), t)
        head = self.pick(f'for ({i}, {c}) in ({part}).iter().enumerate() {{ let {c} = *{c} as usize;', f'for {i} in 0..{end} {{ let {c} = {i} ^ 5;', f'let mut {i} = 0; while {i} < {end} {{ {i} += 1; let {c} = {i} << 1;', f'let mut {i} = {end}; let {c} = {i}; while {i} != 0 {{ {i} -= 1;')
        self.in_loop = False
        return f'{start} {head} {round_} }}', [u, v]

    def test(self, d, known):
        o = self.value('o', d - 1, known)
        x = [self.number(d - 1, known) for _ in range(4)]
        if self.r.random() < .25:
            s = self.r.choice(self.SMALL)
            return f'{self.small(s, 1, known)} {self.pick("<", "==", ">=")} {self.small(s, 1, known)}'
        return self.pick(f'{x[0]} {self.pick("<", "==", "!=", ">=")} {x[1]}', f'{o}.is_some()', f'{o}.is_none()', f'({x[0]} < {x[1]} && {x[2]} != {x[3]})', f'l.get({x[0]}) == Some(&(b as u8))')

    def value(self, t, d, known):
        """An expression of type `t`, one of `TYPES`; `known`: variables that are numbers."""
        if t == 'n':
            return self.number(d, known)
        if t == 'b':
            return self.test(d, known)
        x, y = (lambda: self.number(d - 1, known)), self.name()
        lower = [i for i, of in enumerate(self.made) if of == t]
        if lower and self.r.random() < .75 and not self.in_loop:
            return f'c{self.r.choice(lower)}(l, {x()}, {x()})'
        o = lambda: self.value('o', d - 1, known) if d > 0 else f'Some({x()})'
        if t == 'p':
            return f'({x()}, {x()})'
        # What generic fns make: they do not know whether that comes in registers.
        if t == 'w':
            return self.pick(f'in_box([{x()}; 9])', f'wrap(boxed([{x()}; 9]))', f'{{ let mut w = in_box([{x()}; 9]); w.0[2] = {x()}; w }}')
        if t == 'v':
            return self.pick(f'wrap({x()})', f'W({x()})', f'W(made({x()}))')
        if t == 'q':
            return f'({x()}, {o()})'
        if t == 'e':
            return self.pick(f'{o()}.ok_or(b as u8)', f'(if {self.test(d - 1, known)} {{ Ok({x()}) }} else {{ Err(a as u8) }})')
        within = lambda: self.number(d - 1, known + [y])
        return self.pick(lambda: f'Some({x()})', lambda: f'{o()}.map(|{y}| {within()})', lambda: f'{o()}.and_then(|{y}| if {self.test(d - 1, known + [y])} {{ Some({within()}) }} else {{ None }})',
                         lambda: f'(if {self.test(d - 1, known)} {{ {o()} }} else {{ None }})', lambda: f'{o()}.or({o()})', lambda: f'{o()}.filter(|{y}| *{y} != {x()})')()

    def body(self, t):
        """Statements that may leave with `?` or set some variables on some ways, then the value."""
        known, l, self.arrays = [], [], []
        if self.r.random() < .4:
            a = self.name()
            l.append(f'let mut {a} = [{self.small("u16", 1, known)}; 8]; {a}[b & 7] = {self.small("u16", 1, known)};')
            self.arrays = [a]
        for _ in range(self.r.randint(0, 3)):
            u, v = self.name(), self.name()
            k = self.r.random()
            if self.r.random() < .4:
                text, more = self.loop(known, t)
                l.append(text)
                known += more
            elif k < .3 and t in 'oe':
                l.append(f'let {u} = {self.value(t, 2, known)}?;')
                known += [u]
            elif k < .5 and t == 'o':
                l.append(f'let Some({u}) = {self.value("o", 2, known)} else {{ return None }};')
                known += [u]
            elif k < .8:
                sets = lambda: ' '.join(self.r.sample([f'{u} = {self.number(1, known)};', f'{v} = {self.number(1, known)};'], self.r.randint(0, 2)))
                y = self.name()
                way = self.pick(f'if {self.test(1, known)} {{ {sets()} }} else {{ {sets()} }}', f'if let Some({y}) = {self.value("o", 1, known)} {{ {u} = {y}; {sets()} }} else {{ {sets()} }}')
                l.append(f'let (mut {u}, mut {v}) = ({self.number(1, known)}, {self.number(0, known)}); {way}')
                known += [u, v]
            else:
                l.append(f'let ({u}, {v}) = {self.value("p", 2, known)};')
                known += [u, v]
        l.append(self.value(t, 3, known))
        self.arrays = []
        return ' '.join(l)

    def text(self):
        fns = []
        for i in range(12):
            t = 'o' if i < 2 else self.r.choice('nooeepqbwwv')
            body = self.search() if i < 2 or t == 'o' and self.r.random() < .3 else self.body(t)
            self.made.append(t)
            how = self.pick('', '', '#[inline] ', '#[inline(always)] ', '#[inline(never)] ' if i > 3 else '')
            fns.append(f'{how}fn c{i}(l: &[u8], a: usize, b: usize) -> {self.TYPES[t]} {{ {body} }}')
            if i % 4 == 3:
                x, y = self.number(2, []), self.number(2, [])
                ways = self.pick(f'T::down({x}).add(T::down({y}))', f'let mut s = T::down({x}); for c in l {{ s = s.add(T::down(*c as usize)); if s.up() == b {{ break; }} }} s', f'if T::down({x}).up() < T::down({y}).up() {{ T::down(a) }} else {{ T::down(b).add(T::down(1)) }}')
                fns.append(f'{self.pick("", "#[inline] ")}fn g{self.generic}<T: Num>(l: &[u8], a: usize, b: usize) -> T {{ {ways} }}')
                self.generic += 1
        calls = []
        for i in range(6):
            t = self.r.choice('nope')
            fns.append(f'struct K{i}<\'a> {{ l: &\'a [u8], last: {self.TYPES[t]}, sum: usize }}\nimpl K{i}<\'_> {{ #[inline(never)] fn step(&mut self, a: usize, b: usize) -> bool {{ let l = self.l; let x = {self.value(t, 3, [])}; '
                       f'self.last = x; self.sum = self.sum.wrapping_mul(31).wrapping_add({self.number(2, [])}); {self.test(2, [])} }} }}')
            start = {'n': '0', 'o': 'None', 'p': '(0, 0)', 'e': 'Err(0)'}[t]
            for a, b in self.GIVEN:
                # Bytes that are found and some that are not, from several places.
                calls.append(f'{{ let mut k = K{i} {{ l: b"one\\x01two\\x03three\\x0de", last: {start}, sum: {i} }}; let mut h = {a}u64; for i in 0..6usize {{ let r = k.step((i * 3 + {a}) % 17, [{b}, 1, 3, 13, 101, 9][i]); '
                             f'h = mix(h, k.sum as u64 ^ r as u64); h = mix(h, {self.hashed(t)}); }} h64(h); nl(10); }}')
        return '\n'.join([self.LOWEST, *self.steps, *fns]) + '\npub fn main() { ' + ' '.join(calls) + ' }\n'

    @staticmethod
    def hashed(t):
        return {'n': 'k.last as u64', 'o': 'k.last.map_or(5, |x| x as u64 ^ 9)', 'p': '(k.last.0 as u64) << 32 ^ k.last.1 as u64', 'e': 'match k.last { Ok(x) => x as u64, Err(e) => !(e as u64) }'}[t]

    LOWEST = '''type Look = fn(u8, *const u8, *const u8) -> Option<*const u8>;
fn after(b: u8, s: *const u8, e: *const u8) -> Option<*const u8> { let mut p = s; while p < e { if unsafe { *p } == b { return Some(p); } p = unsafe { p.add(1) }; } None }
fn look(b: u8, s: *const u8, e: *const u8) -> Option<*const u8> { let f = std::hint::black_box(after as Look); f(b, s, e) }
fn with(mut f: impl FnMut(*const u8, *const u8) -> Option<*const u8>, s: *const u8, e: *const u8) -> Option<*const u8> { f(s, e) }
trait Num: Copy { fn up(self) -> usize; fn down(n: usize) -> Self; fn add(self, o: Self) -> Self; }
macro_rules! nums { ($($t:ident)*) => { $(impl Num for $t { fn up(self) -> usize { self as usize } fn down(n: usize) -> Self { n as $t } fn add(self, o: Self) -> Self { self.wrapping_add(o) } })* } }
nums! { u8 u16 i32 u64 }
fn stir(m: &mut [u16], n: usize) { let k = m.len(); m[n % k] = m[(n >> 3) % k].wrapping_add(n as u16); }
#[derive(Clone, Copy, Debug)] struct E(f64, usize);
struct W<T>(T);
#[derive(Clone, Copy)] struct S1(usize);
#[inline(never)] fn held<T>(x: &T) { std::hint::black_box(x); }
#[inline(never)] fn length(x: &&[u8]) -> usize { x.len() }
#[inline(never)] fn cut(x: &mut &[u8]) { if let Some((_, l)) = x.split_first() { *x = l; } }
#[inline(never)] fn made<T>(t: T) -> T { t }
#[inline(never)] fn boxed<T>(t: T) -> Box<T> { Box::new(t) }
fn wrap<T>(t: T) -> W<T> { W(made(t)) }
fn in_box<T>(t: T) -> W<Box<T>> { W(boxed(t)) }
fn far(p: *const u8, s: *const u8) -> usize { unsafe { usize::try_from(p.offset_from(s)).unwrap_unchecked() } }'''


PRE = '''extern "C" { fn putchar(c: i32) -> i32; }
fn h64(v: u64) { let mut i = 60; loop { let d = (v >> i) as u32 & 15; unsafe { putchar(if d < 10 { 48 + d as i32 } else { 87 + d as i32 }); } if i == 0 { break; } i -= 4; } }
fn nl(c: i32) { unsafe { putchar(c); } }
fn mix(a: u64, b: u64) -> u64 { (a ^ b).wrapping_mul(0x9e3779b97f4a7c15).rotate_left(23) }
fn bits(v: f64) -> u64 { if v == v { unsafe { *(&v as *const f64 as *const u64) } } else { 7 } }
'''
LINES = 18 # of output, for one program
def join(ps): return PRE + ''.join(f'mod p{s} {{ use super::*;\n{x}}}\n' for s, x in ps) + 'fn main() { ' + ' '.join(f'p{s}::main();' for s, _ in ps) + ' }\n'
def sh(*c, t=20): 
    try: return subprocess.run(['bash', '-c', f'ulimit -t {t}; exec "$@"', 'sh', *c], capture_output=True, text=True, timeout=t * 6)
    except subprocess.TimeoutExpired: return subprocess.CompletedProcess(c, 99, '', 'timeout')
def ended(p):
    """How a process has ended, and what it said."""
    how = 'timeout' if p.returncode == 99 else f'signal {-p.returncode}' if p.returncode < 0 else f'signal {p.returncode - 128}' if p.returncode > 128 else f'exit {p.returncode}'
    return f'{how}: {p.stderr[:600]}'
def has_room(folder):
    """A full disk looks like a compiler that fails."""
    free = shutil.disk_usage(folder).free
    if free < 1 << 30: sys.exit(f'regfuzz: only {free >> 20} MB are free in {folder}')
RUSTC = ['rustc', '--crate-name', 'x', '--edition', '2021', '-A', 'warnings', '-A', 'arithmetic_overflow', '-A', 'unconditional_panic', '-A', 'dangerous_implicit_autorefs', '-C', 'panic=abort']
MODES = [('debug', ['-C', 'debug-assertions=on']), ('release', ['-C', 'opt-level=2'])]
def fresh(f):
    """macOS kills a program that was written over one that ran."""
    if os.path.exists(f): os.unlink(f)
    return f
def oracle(f, ps):
    """What the programs print, without those that rustc rejects."""
    bad = 0; res = []
    for name, o in MODES[:1 if a.cc == 'rustc' else 2]:
        while ps:
            open(f + '.rs', 'w').write(join(ps)); p = sh(*RUSTC, *o, '--error-format=short', f + '.rs', '-o', fresh(f + '.' + name), t=120)
            if not p.returncode: break
            ls = {int(x) for x in re.findall(r'\.rs:(\d+):\d+: error', p.stderr)}; at = PRE.count('\n'); keep = []
            for s, x in ps:
                n = x.count('\n') + 2
                if not any(at < l <= at + n for l in ls): keep.append((s, x))
                at += n
            if len(keep) == len(ps): return None, ps, bad, f'rustc {name}: {p.stderr[:600]}'
            bad += len(ps) - len(keep); ps = keep
        res.append(sh(f + '.' + name) if ps else subprocess.CompletedProcess([], 0, '', ''))
    if any(r.returncode for r in res): return None, ps, bad, 'the programs of rustc: ' + ', '.join(ended(r) for r in res)
    for i, (x, y) in enumerate(zip(res[0].stdout.split('\n'), res[-1].stdout.split('\n'))):
        if x != y: print(f'note: rustc does not agree with itself about seed {ps[i // LINES][0]}:{i % LINES // 3}; debug counts') # `-(-(1e9 * (0.0 / x)) + 2.5)` for 0: LLVM drops the NaN
    return res[0].stdout, ps, bad, None
PASSES = 'floats div arrays inline split values cse jumps loops modes drops select fills place'.split()
def ours(f, src, t, off=''):
    """What the program prints as we compile it; `off`: without this optimisation."""
    o = f'{f}_{t or "host"}{off}'; open(o + '.rs', 'w').write(src); p = sh(*([a.cc, *a.flags.split(), *(['-C', f'opt=-{off}'] if off else [])] if a.cc != 'rustc' else RUSTC + MODES[1][1]), o + '.rs', '-o', fresh(o), *(['--target', t] if t else []))
    if p.returncode: return None, f'compiler: {ended(p)}'
    q = sh(*(['wasmtime', 'run'] if 'wasm' in t else []), o); return q.stdout, f'exit {q.returncode}' if q.returncode else ''
def one(first):
    f = f'{D}/{first}'; ps = [(s, KIND(s).text()) for s in range(first, min(first + a.b, a.s + a.n))]; n = len(ps); sha = hashlib.sha1(join(ps).encode()).hexdigest(); found = []; bad = 0
    if a.expect:
        x = open(f'{a.expect}/{first}').read().split('\n', 2)
        if x[0] != sha: return [f'{first}: the answers are of other programs'], 0, 0
        ok = set(map(int, x[1].split())); ps = [p for p in ps if p[0] in ok]; want = x[2]; bad = n - len(ps)
    else:
        want, ps, bad, err = oracle(f, ps)
        # Nothing to compare with: ours was not even asked. A program of the generator that overflows, mostly.
        if err: print(f'INVALID {first}: {err}'); return [], 0, bad + len(ps)
    if a.save: open(f'{a.save}/{first}', 'w').write(f'{sha}\n{" ".join(str(s) for s, _ in ps)}\n{want}')
    for t, off in [(t, off) for t in a.t.split(',') for off in ([''] + PASSES if a.passes else [''])]:
        w = want.split('\n'); where = f'{t} -{off}' if off else t
        def look(ps, w):
            got, e = ours(f, join(ps), t, off)
            if e and len(ps) > 1: # each on its own: what a program that crashes has printed may be lost
                for k, p in enumerate(ps): look([p], w[k * LINES:(k + 1) * LINES])
            elif e.startswith('compiler'): found.append(f'{where} seed {ps[0][0]}: {e}')
            else:
                g = (got or '').split('\n')
                for k, p in enumerate(ps):
                    l = next((l for l in range(LINES) if g[k * LINES + l:k * LINES + l + 1] != w[k * LINES + l:k * LINES + l + 1]), None)
                    if l is not None: found.append(f'{where} seed {p[0]}:{l // 3}: {e or "wrong"}')
        look(ps, w)
    if not found:
        for x in os.listdir(D):
            if x.split('.')[0] == str(first): os.unlink(f'{D}/{x}')
    return found, len(ps), bad
def reduce(seed, only):
    """Smaller pieces of the same type, or none, as long as rustc accepts it and the difference stays."""
    g = Gen(seed); t = a.t.split(',')[0]; tests = 0
    def wrong(k):
        """The first of the candidates that is still wrong. rustc is asked only about what we get wrong or what looks so."""
        def w(j):
            f = f'{D}/r{j}'; src = join([(seed, k[j])]); got, e = ours(f, src, t)
            if e.startswith('compiler') and not comp: return False
            want, ps, _, err = oracle(f, [(seed, k[j])]); return bool(ps) and not err and want != got
        with ThreadPoolExecutor(a.j) as ex: return next((j for j, x in enumerate(ex.map(w, range(len(k)))) if x), None)
    comp = (ours(f'{D}/r', join([(seed, g.text())]), t)[1] or '').startswith('compiler')
    if only is None: only = next((i for i in range(len(g.fns)) if wrong([g.text(only=i)]) is not None), None)
    if only is None or wrong([g.text(only=only)]) is None: print('no single fn is wrong'); return
    fn = g.fns[only]; root = N('root', *fn[1])
    def sites(n):
        for i, c in enumerate(n.p):
            if isinstance(c, N): yield n, i; yield from sites(c)
    def subs(n):
        for c in n.p:
            if isinstance(c, N): yield c; yield from subs(c)
    def text(): return g.text(fns=[fn if i != only else (fn[0], [root], fn[2], fn[3]) for i in range(len(g.fns))], only=only)
    size = lambda: len(str(root)); done = False
    while not done:
        done = True; k = 0
        while True:
            c = []
            for n, i in list(sites(root))[k:]:
                x = n.p[i]; k += 1; o = []
                if x.t == 's' and str(x): o.append(N('s', ''))
                o += sorted((y for y in subs(x) if y.t == x.t), key=lambda y: len(str(y)))[:4]
                if x.t not in ('s', 'k') and not re.fullmatch(r'[\w.& ()-]{1,14}', str(x)): o.insert(0, N(x.t, '0' if x.t == 'usize' else g.const(x.t)))
                for y in o:
                    if len(str(y)) < len(str(x)): n.p[i] = y; c.append((n, i, y, text())); n.p[i] = x
                if len(c) >= 16: break
            if not c: break
            j = wrong([x[3] for x in c])
            if j is not None: n, i, y, _ = c[j]; n.p[i] = y; done = False; k = 0 if size() < 400 else max(0, k - 16)
    src = join([(seed, text())]); open(f'{D}/reduced.rs', 'w').write(src); print(str(root)); print(f'{t}, fn f{only}: {D}/reduced.rs')
if __name__ == '__main__':
    os.environ['VERIFY'] = '1'; ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--cc'); ap.add_argument('--flags', default=''); ap.add_argument('-n', type=int, default=200); ap.add_argument('-s', type=int, default=1); ap.add_argument('-b', type=int, default=20); ap.add_argument('-j', type=int, default=4); ap.add_argument('-t', default='')
    ap.add_argument('--save'); ap.add_argument('--expect'); ap.add_argument('--reduce'); ap.add_argument('--show', type=int); ap.add_argument('--layers', action='store_true'); ap.add_argument('--passes', action='store_true'); a = ap.parse_args(); KIND = Layers if a.layers else Gen
    if a.show is not None: print(join([(a.show, KIND(a.show).text())])); sys.exit()
    if a.save: os.makedirs(a.save, exist_ok=True)
    D = tempfile.mkdtemp(); has_room(D)
    if a.reduce: s, _, i = a.reduce.partition(':'); reduce(int(s), int(i) if i else None); sys.exit()
    with ThreadPoolExecutor(a.j) as ex: res = list(ex.map(one, range(a.s, a.s + a.n, a.b)))
    bad = [x for r in res for x in r[0]]
    for x in bad[:30]: print(x)
    print(f'{sum(r[1] for r in res)} programs compared, {sum(r[2] for r in res)} rejected by rustc, {len(bad)} differences' + (f' (in {D})' if bad else ''))
    if not bad: shutil.rmtree(D)
    sys.exit(bool(bad) or not sum(r[1] for r in res))
