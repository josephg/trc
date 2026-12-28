#!/usr/bin/env python3
"""macrofuzz.py --cc COMPILER [-n COUNT] [-s SEED] [-j JOBS] [--tmp DIR] [--keep]
Random programs about `macro_rules!`: hygiene (few names, used for everything), fragments of all kinds and what they are passed on as,
precedence, repetitions, macros in macros and in fns, items made by macros, values that print when dropped. rustc's output is compared
with that of COMPILER; programs that rustc rejects are only counted.
Two of three programs have macros in other files, which a module or an `include!` brings in, and in another crate, some full of signs
(signs.py): what a macro takes must not depend on where it stands."""
import argparse, os, random, signal, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import borrowcheck, signs
import rustversion  # rustc of the version that we follow

HEAD = '''extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-(n / 2)); ch(47); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn t(n: i32) -> i32 { ch(46); num(n); ch(32); n & 1023 }
fn say(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(32); }
struct D(i32);
impl Drop for D { fn drop(&mut self) { ch(100); num(self.0); ch(32); } }
impl D { fn v(&self) -> i32 { ch(118); self.0 } fn me(self) -> D { self } }
trait Me { fn me(self) -> Self; fn tw(&self) -> i32; }
impl Me for i32 { fn me(self) -> i32 { ch(109); self } fn tw(&self) -> i32 { *self & 511 } }
impl Me for bool { fn me(self) -> bool { self } fn tw(&self) -> i32 { *self as i32 } }
struct P { x: i32, y: i32 }
enum O { A(i32), B(i32, i32), C }
fn mk(n: i32) -> D { ch(99); num(n); ch(32); D(n) }
fn call<F: Fn(i32) -> i32>(f: F, x: i32) -> i32 { f(x) }
fn id<T>(x: T) -> T { x }
'''
NAMES = ['a', 'b', 'x', 'y', 'r']
SEPS = [', ', '; ', ' => ']

class Var:
    def __init__(s, text, ty, mut=False, raw=False): s.text, s.ty, s.mut, s.raw = text, ty, mut, raw
class Mac:
    """kind: expr, stmt, item, pat, ty. params: (kind, name, type). body: made once the parameters are known."""
    def __init__(s, name, kind, ty, params, sep, wrap, arms=''): s.name, s.kind, s.ty, s.params, s.sep, s.wrap = name, kind, ty, params, sep, wrap; s.path = ''; s.key = ''; s.binds = []

class Gen:
    def __init__(s, seed): s.r = random.Random(seed); s.n = 0; s.macs = []; s.inmac = 0; s.loops = 0; s.gen = []
    def p(s, x): return s.r.random() < x
    def pick(s, l): return s.r.choice(l)
    def fresh(s, c): s.n += 1; return f'{c}{s.n}'
    def vars(s, env, ty, mut=False): 
        seen, out = set(), []
        for v in reversed(env):
            if v.text in seen: continue
            seen.add(v.text)
            if v.ty == ty and (v.mut or not mut): out.append(v)
        return out
    # ---- expressions; `atom`: an operand that needs no brackets
    def expr(s, env, ty, d):
        r = s.r.random()
        if ty == 'i32':
            vs = s.vars(env, ty)
            if d <= 0: return s.pick(vs).text if vs and s.p(.7) else s.pick([str(s.r.randrange(90)), f't({s.r.randrange(90)})'])
            if r < .30: op = s.pick(['+', '-', '*', '&', '|', '^', '<<', '%']); b = s.atom(env, ty, d - 1); return f'{s.operand(env, d - 1)} {op} {b if op not in ("<<", "%", "*") else "(" + b + " & 3)" if op != "%" else "7"}'
            if r < .36: return f't({s.expr(env, ty, d - 1)})'
            if r < .40: return s.pick(['-', '!']) + s.atom(env, ty, d - 1)
            if r < .44: return f'{s.atom(env, ty, d - 1)} as u8 as i32'
            if r < .49: return f'{s.atom(env, ty, d - 1)}.{s.pick(["me", "tw"])}()'
            if r < .56: return f'if {s.expr(env, "bool", d - 1)} {{ {s.block(env, ty, d - 1)} }} else {{ {s.block(env, ty, d - 1)} }}'
            if r < .60: return f'{{ {s.block(env, ty, d - 1)} }}'
            if r < .65: return s.match(env, ty, d)
            if r < .68: return f'{s.expr1(env, "D", d - 1)}.v()'
            if r < .71: return f'(&{s.expr1(env, "D", d - 1)}).v()'
            if r < .74: n = s.pick(NAMES); return f'call(|{n}| {s.expr(env + [Var(n, "i32")], ty, d - 1)}, {s.expr(env, ty, d - 1)})'
            if r < .77: return f'({s.expr(env, ty, d - 1)}, {s.expr(env, ty, d - 1)}).{s.r.randrange(2)}'
            if r < .79: return f'P {{ x: {s.expr(env, ty, d - 1)}, y: {s.expr(env, ty, d - 1)} }}.{s.pick("xy")}'
            if r < .81: return f'[{s.expr(env, ty, d - 1)}, {s.expr(env, ty, d - 1)}][{s.r.randrange(2)}]'
        elif ty == 'bool':
            vs = s.vars(env, ty)
            if vs and s.p(.3): return s.pick(vs).text
            if d <= 0: return s.pick(['true', 'false', 't(1) == 1'])
            if r < .45: return f'{s.operand(env, d - 1)} {s.pick(["<", ">", "==", "!=", "<=", ">="])} {s.atom(env, "i32", d - 1)}'
            if r < .65: return f'{s.atom(env, ty, d - 1)} {s.pick(["&&", "||"])} {s.atom(env, ty, d - 1)}'
            if r < .72: return f'!{s.atom(env, ty, d - 1)}'
            if r < .78: return f'matches!({s.expr(env, "i32", d - 1)}, {s.pick(["1 | 2", "0..=50", "q if q > 9", "_"])})'
        elif ty == 'D':
            if d <= 0 or r < .6: return f'mk({s.expr(env, "i32", d - 1)})'
            if r < .7: return f'{s.expr1(env, ty, d - 1)}.me()'
            if r < .8: return f'id({s.expr(env, ty, d - 1)})'
        c = s.call(env, 'expr', ty, d)
        if c: return c
        return s.expr(env, ty, 0)
    def operand(s, env, d): e = s.atom(env, 'i32', d); return e
    def atom(s, env, ty, d):
        e = s.expr(env, ty, d)
        simple = e.replace('_', 'a').replace('$', '').isalnum() or e.endswith(')') and e.split('(')[0].rstrip('!').replace('$', '').isalnum() and e.count('(') == 1
        return e if simple or s.p(.04) else f'({e})'
    def expr1(s, env, ty, d): return s.atom(env, ty, d)
    def match(s, env, ty, d):
        k = s.r.randrange(4); n, m = s.pick(NAMES), s.pick(NAMES)
        sc = s.expr(env, 'i32', d - 1)
        if k == 0: return f'match ({sc}, {s.r.randrange(9)}) {{ ({n}, _) if {s.expr(env + [Var(n, "i32")], "bool", d - 1)} => {s.expr(env + [Var(n, "i32")], ty, d - 1)}, (_, {m}) => {s.expr(env + [Var(m, "i32")], ty, d - 1)} }}'
        if k == 1: return f'match {s.pick(["O::A(" + sc + ")", "O::B(" + sc + ", 2)", "O::C"])} {{ O::A({n}) | O::B({n}, _) => {s.expr(env + [Var(n, "i32")], ty, d - 1)}, O::C => {s.expr(env, ty, d - 1)} }}'
        ps = [m for m in s.macs if m.kind == 'pat' and s.ok(m)]
        if ps and k == 2:
            q = s.pick(ps); name = s.pick(NAMES); a = [name if p[0] == 'ident' else str(s.r.randrange(9)) for p in q.params]
            return f'match O::A({sc}) {{ {s.write(q, a)} => {s.expr(env + [Var(name, "i32")], ty, d - 1)}, _ => {s.expr(env, ty, d - 1)} }}'
        return f'match ({sc}) & 3 {{ {s.r.randrange(4)} | {s.r.randrange(4)} => {s.expr(env, ty, d - 1)}, {n} => {s.expr(env + [Var(n, "i32")], ty, d - 1)} }}'
    def block(s, env, ty, d):
        keep = list(s.macs)
        out, env = s.stmts(env, s.r.randrange(3) if d > 0 else 0, d)
        t = ' '.join(out + [s.expr(env, ty, d)]); s.macs = keep
        return t
    def body(s, env, n, d): keep = list(s.macs); t = ' '.join(s.stmts(env, n, d)[0]); s.macs = keep; return t
    # ---- statements: the new environment comes back
    def stmts(s, env, n, d):
        out, env = [], list(env)
        for _ in range(n):
            r = s.r.random(); d1 = min(d, 2)
            if r < .22: n1, m = s.pick(NAMES), s.p(.5); out.append(f'let {"mut " * m}{n1} = {s.expr(env, "i32", d1)};'); env.append(Var(n1, 'i32', m))
            elif r < .28: n1 = s.pick(NAMES); out.append(f'let {n1}: bool = {s.expr(env, "bool", d1)};'); env.append(Var(n1, 'bool'))
            elif r < .33: n1 = s.pick(NAMES); out.append(f'let {n1} = {s.pick(["&", ""])}{s.expr1(env, "D", d1)};'); env.append(Var(n1, 'ref'))
            elif r < .38: n1, n2 = s.r.sample(NAMES, 2); out.append(f'let ({n1}, {n2}) = ({s.expr(env, "i32", d1)}, {s.expr(env, "i32", d1)});'); env += [Var(n1, 'i32'), Var(n2, 'i32')]
            elif r < .48:
                vs = s.vars(env, 'i32', True)
                if vs: v = s.pick(vs).text; out.append(f'{v} {s.pick(["=", "+=", "-=", "^="])} {s.expr(env, "i32", d1)};')
            elif r < .52: out.append(f'if {s.expr(env, "bool", d1)} {{ {s.body(env, 2, d - 1)} }}')
            elif r < .56 and d > 0: n1 = s.pick(NAMES); out.append(f'for {n1} in 0..{s.r.randrange(1, 4)} {{ {s.body(env + [Var(n1, "i32")], 2, d - 1)} }}')
            elif r < .59 and d > 0: l = s.pick(["'a", "'b"]); out.append(f'{l}: loop {{ {s.body(env, 1, d - 1)} loop {{ {s.body(env, 1, d - 1)} break {l}; }} }}')
            elif r < .62: out.append(f't({s.expr(env, "i32", d1)});')
            elif r < .625:
                e = s.expr(env, 'i32', 2) # longer ones are broken into lines
                if len(e) < 70 and '{' not in e and '$' not in e: out.append(f'say(stringify!({e}));')
            elif r < .64: out.append(f'{s.expr1(env, "D", d1)};')
            elif r < .72 and d > 0 and s.inmac < 2: m = s.macro(env, True); out.append(m)
            else:
                c = s.call(env, 'stmt', None, d)
                if c: out.append(c[0]); env += c[1]
        return out, env
    # ---- macros
    def ok(s, m): return True
    def write(s, m, args, stmt=False):
        a = m.key + (' ' if m.key else '') + m.sep.join(args)
        o, c = s.pick(['()', '[]', '{}'] if not stmt else ['()', '{}'])
        return f'{m.path}{m.name}!{o}{a}{c}'
    def arg(s, env, p, d):
        k, n, ty = p
        if k == 'expr': return s.expr(env, ty, d)
        if k == 'tts': return s.expr(env, ty, min(d, 1))
        if k == 'tt': return s.pick([f'({s.expr(env, ty, d)})', str(s.r.randrange(50))] + [v.text for v in s.vars(env, ty)][:2])
        if k == 'block': return f'{{ {s.block(env, ty, d)} }}'
        if k == 'literal': return s.pick(['', '-']) + str(s.r.randrange(50))
        if k == 'op': return s.pick('+-&|^')
        if k == 'ty': return 'i32'
        if k == 'rep': return ', '.join(s.expr(env, ty, d) for _ in range(s.r.randrange(4)))
        if k == 'closure': n = s.pick(NAMES); return f'|{n}| {s.expr(env + [Var(n, "i32")], "i32", d)}'
        if k == 'stmt': return f'let _ = {s.expr(env, "i32", d)}'
        raise Exception(k)
    def call(s, env, kind, ty, d):
        l = [m for m in s.macs if m.kind == kind and m.ty == ty]
        if not l or d <= 0: return None
        m = s.pick(l[-6:]); args = []; new = []
        for p in m.params:
            if p[0] == 'ident': n = s.pick(NAMES); args.append(n); new.append(n)
            elif p[0] == 'place':
                vs = s.vars(env, 'i32', True)
                if not vs: return None
                args.append(s.pick(vs).text)
            elif p[0] == 'pairs': l = [(s.pick(NAMES), s.expr(env, 'i32', d - 1)) for _ in range(s.r.randrange(1, 4))]; args.append(', '.join(f'{a} = {b}' for a, b in l)); new += [a for a, _ in l]
            else: args.append(s.arg(env, p, d - 1))
        if any('$' in a for a in args) and any(p[0] in ('literal', 'tt', 'op') for p in m.params): pass
        if kind == 'expr': return s.write(m, args)
        t = s.write(m, args, True)
        return t + (';' if not t.endswith('}') or s.p(.2) else ''), [Var(n, 'i32') for n in new]
    def params(s, stmt):
        out = []
        for _ in range(s.r.randrange(0, 4)):
            k = s.pick(['expr'] * 5 + ['tt', 'block', 'literal', 'closure', 'op', 'ty'] + (['ident'] * 4 + ['place', 'place', 'stmt'] if stmt else []))
            n = s.fresh('p') if s.inmac or s.p(.3) else None
            if not n or n in [o[1] for o in out]: n = next(x for x in NAMES + ['p', 'q'] if x not in [o[1] for o in out])
            out.append((k, n, 'bool' if k == 'expr' and s.p(.15) else 'D' if k == 'expr' and s.p(.15) else 'i32'))
        r = s.r.random() if not s.inmac else 1
        if r < .2: out.append(('rep', 'v', 'i32'))
        elif r < .35: out.append(('tts', 'w', 'i32'))
        elif r < .45 and stmt: out.append(('pairs', 'k', 'i32'))
        return out
    def matcher(s, p):
        k, n, _ = p
        return {'closure': f'${n}:expr', 'op': f'${n}:tt', 'place': f'${n}:ident', 'rep': f'$(${n}:expr),*', 'tts': f'$(${n}:tt)*', 'pairs': f'$($k:ident = $e:expr),*'}.get(k, f'${n}:{k}')
    def penv(s, ps):
        """What a macro with these parameters can use in its body."""
        e = []
        for k, n, ty in ps:
            if k in ('expr', 'tt', 'block', 'literal'): e.append(Var('$' + n, ty))
            elif k == 'place': e.append(Var('$' + n, 'i32', True))
            elif k == 'tts': e.append(Var(f'$(${n})*' if s.p(.5) else f'($(${n})*)', ty))
            elif k == 'rep': e.append(Var(f'(0 $(+ ${n})*)', ty)); e.append(Var(f'[7 $(, ${n})*][0]', ty))
            elif k == 'closure': e.append(Var(f'call(${n}, 3)', 'i32'))
            elif k == 'op': e.append(Var(f'(5 ${n} 3)', 'i32'))
            elif k == 'ty': e.append(Var(f'(200 as ${n})', 'i32'))
        return e
    def macro(s, env, local):
        """Text of a definition; the macro becomes known. `env`: the variables a local one sees."""
        kind = s.pick(['expr', 'expr', 'stmt'])
        ty = s.pick(['i32', 'i32', 'i32', 'bool', 'D']) if kind == 'expr' else None
        old = [m for m in s.macs if m.kind in ('expr', 'stmt')]
        m = Mac(s.fresh('m'), kind, ty, s.params(kind == 'stmt'), s.pick(SEPS), s.pick(['()', '{}', '[]']))
        arms = []
        s.inmac += 1; keep = list(s.macs)
        def arm(ps, key, sep):
            e = [v for v in env if '$' not in v.text] if local else []
            e = e + s.penv(ps); o, c = m.wrap
            inner = sep.join(s.matcher(p) for p in ps)
            head = f'({key + " " * bool(key)}{inner})'
            if kind == 'expr': 
                b = s.expr(e, ty, 3) if s.p(.6) else f'{{ {s.block(e, ty, 2)} }}'
                if s.p(.1): b = f'{{ $crate::say(stringify!({" ".join("$" + p[1] for p in ps if p[0] in ("literal", "ident"))})); {b} }}'
            else:
                l, e = s.stmts(e, s.r.randrange(1, 4), 2)
                for p in ps:
                    if p[0] == 'ident': l.append(f'let ${p[1]} = {s.expr(e, "i32", 2)};'); e.append(Var('$' + p[1], 'i32'))
                    if p[0] == 'pairs': l.append('$(let $k = $e;)*'); l.append('$(t($k);)*')
                    if p[0] == 'stmt': l.append(f'${p[1]};')
                    if p[0] == 'rep': l.append(f'$(t(${p[1]});)*')
                if s.p(.3): l += s.stmts(e, 1, 1)[0]
                b = ' '.join(l)
            return f'{head} => {o}{b}{c}'
        if s.p(.3): arms.append(arm(m.params, '@k', m.sep)); m2 = m; m.key = '@k'
        else: arms.append(arm(m.params, '', m.sep))
        if s.p(.25) and kind == 'expr' and s.inmac == 1 and all(p[0] not in ('tts',) for p in m.params): arms.append(f'(@other $($o:tt)*) => {{ {m.name}!($($o)*) }}')
        s.inmac -= 1; s.macs = keep
        if not local and s.p(.2): m.path = 'crate::'
        s.macs.append(m)
        text = f'macro_rules! {m.name} {{ {"; ".join(arms)} }}'
        return ('#[macro_export] ' if m.path else '') + text
    def items(s):
        out = []
        for _ in range(s.r.randrange(3)):
            k = s.r.randrange(6); n = s.fresh('i')
            if k == 0:
                e = [Var('$x', 'i32'), Var('x', 'i32'), Var('(0 $(+ $a)*)', 'i32')]
                out.append(f'macro_rules! {n} {{ ($f:ident; $x:ident $(, $a:ident)*) => {{ fn $f($x: i32 $(, $a: i32)*) -> i32 {{ let x = $x + 1; {s.block(e, "i32", 3)} }} }} }}')
                f = s.fresh('f'); a = s.r.sample(NAMES, 3)[:s.r.randrange(1, 4)]; out.append(f'{n}!({f}; {", ".join(a)});'); s.gen.append(lambda en, d, f=f, a=a: f'{f}({", ".join(s.expr(en, "i32", d) for _ in a)})')
            elif k == 1:
                S = s.fresh('S'); fs = s.r.sample(NAMES, 2)
                out.append(f'macro_rules! {n} {{ ($s:ident {{ $($f:ident : $t:ty = $e:expr),* }} $($m:ident)*) => {{ struct $s {{ $($f: $t),* }} impl $s {{ fn new() -> $s {{ $s {{ $($f: $e),* }} }} fn all(&self) -> i32 {{ let a = 1; a $(+ self.$f as $t)* }} $(fn $m(&self, a: i32) -> i32 {{ self.all() - a }})* }} }} }}')
                m = s.fresh('g'); out.append(f'{n}! {{ {S} {{ {", ".join(f"{f}: i32 = {s.expr([], "i32", 2)}" for f in fs)} }} {m} }}'); s.gen.append(lambda en, d, S=S, m=m: f'{S}::new().{m}({s.expr(en, "i32", d)})')
            elif k == 2:
                q = Mac(n, 'pat', None, [('ident', 'a', None)], ', ', '{}'); out.append(f'macro_rules! {n} {{ ($a:ident) => {{ {s.pick(["O::A($a)", "O::B(_, $a) | O::A($a)", "O::A($a @ 0..=300)", "O::B(1, $a) | O::A($a)"])} }} }}'); s.macs.append(q)
            elif k == 3:
                m = s.fresh('d'); q = Mac(m, 'expr', 'i32', [('expr', 'e', 'i32')], ', ', '{}')
                out.append(f'macro_rules! {n} {{ ($n:ident, $x:expr, $o:tt) => {{ macro_rules! $n {{ ($e:expr) => {{ {{ let a = $x; a $o $e $o ($x) }} }} }} }} }}' if s.p(0) else f'macro_rules! {n} {{ ($n:ident, $x:expr, $o:tt) => {{ macro_rules! $n {{ () => {{ $x }}; (@v) => {{ {{ let a = $x; a $o $x }} }} }} }} }}')
                out.append(f'{n}!({m}, {s.expr([], "i32", 2)}, {s.pick("+-|")});'); s.gen.append(lambda en, d, m=m: s.pick([f'{m}!()', f'{m}!(@v)']))
            elif k == 4:
                T = s.fresh('T'); out.append(f'macro_rules! {n} {{ ($t:ident $($y:ty => $e:expr),*) => {{ trait $t {{ fn $t(&self, x: i32) -> i32; }} $(impl $t for $y {{ fn $t(&self, x: i32) -> i32 {{ let a = x + 1; a - $e }} }})* }} }}')
                out.append(f'{n}!({T} i32 => {s.expr([], "i32", 2)}, (i32, u8) => {s.expr([], "i32", 1)}, bool => 3);'); s.gen.append(lambda en, d, T=T: f'{s.pick([s.expr1(en, "i32", 0) if False else "5i32", "(1, 2u8)", "true"])}.{T}({s.expr(en, "i32", d)})')
            else:
                M = s.fresh('mo'); out.append(f'macro_rules! {n} {{ ($m:ident $($t:tt)*) => {{ mod $m {{ use super::*; $($t)* }} }} }}'); f = s.fresh('f'); x = s.pick(NAMES)
                out.append(f'{n}!({M} pub fn {f}({x}: i32) -> i32 {{ {s.block([Var(x, "i32")], "i32", 2)} }});'); s.gen.append(lambda en, d, M=M, f=f: f'{M}::{f}({s.expr(en, "i32", d)})')
        return out
    def program(s):
        out = [HEAD]
        for _ in range(s.r.randrange(2, 6)): out.append(s.macro([], False)); out += s.items() if s.p(.4) else []
        fs = []
        for i in range(s.r.randrange(1, 4)):
            g = s.pick(['', '', '<T: Me>']); a, b = s.r.sample(NAMES, 2); keep = list(s.macs)
            env = [Var(a, 'i32'), Var(b, 'i32', True)]
            l, env = s.stmts(env, s.r.randrange(2, 7), 3)
            for f in s.gen:
                if s.p(.5): l.append(f't({f(env, 2)});')
            out.append(f'fn f{i}{g}({a}: i32, mut {b}: i32{", tt: T" if g else ""}) -> i32 {{ {" ".join(l)} {"t(tt.tw()); " if g else ""}{s.expr(env, "i32", 3)} }}'); fs.append((f'f{i}', g)); s.macs = keep
        l, env = s.stmts([], 3, 3)
        out.append('fn main() { ' + ' '.join(f't({f}({s.r.randrange(9)}, {s.r.randrange(9)}{", " + s.pick(["true", "77"]) if g else ""})); ch(10);' for f, g in fs) + ' ' + ' '.join(l) + ' }')
        return '\n'.join(out) + '\n'

def spread(program, seed):
    """The files of `program`, `{name: text}`, '' for the main one and 'lib' for a crate that it uses, with more macros in it."""
    r = random.Random(~seed); files = {'': program}
    if seed % 3 == 0: return files
    def elsewhere(text):
        """`text`, a line or some with a macro, is in another file; what brings it in."""
        n = f'in{len(files)}'; files[n] = text; return f'include!("INTO_{n}.rs");' if r.random() < .4 else f'#[path = "INTO_{n}.rs"] #[macro_use] mod {n};'
    lines = [elsewhere(l) if 'macro_rules! ' in l[:30] and r.random() < .5 else l for l in program.split('\n')]
    near, far = signs.some_macros(seed, 's', 3), signs.some_macros(-seed, 'far', 3, count='$crate::count', export=True)
    more = [m.text for m in near]; more[:0] = [signs.COUNT]
    more = [elsewhere(t) if r.random() < .6 else t for t in more]
    # Those of the crate have a file of its own, too.
    files['lib'] = f'#[path = "INTO_inner.rs"] #[macro_use] mod inner;\n' + ''.join(m.text for m in far[1:]); files['inner'] = '#[macro_export] ' + signs.COUNT + far[0].text
    said = [f'say({r.choice(near).call(r)});' for _ in range(5)] + [f'say({r.choice(far).call(r, "outside::")});' for _ in range(5)]; r.shuffle(said)
    at = next(i for i, l in enumerate(lines) if l.startswith('fn main() {')); lines[at] = 'fn main() { ' + ' '.join(said) + ' ch(10);' + lines[at][len('fn main() {'):]
    files[''] = '\n'.join(more + lines); return files
def limited(cmd, timeout=None):
    """Output and CPU time are limited: some programs never end."""
    with tempfile.TemporaryFile() as o, tempfile.TemporaryFile() as e:
        r = subprocess.run(['bash', '-c', 'ulimit -t 20; ulimit -f 40000; exec "$@"', 'sh', *cmd], stdin=subprocess.DEVNULL, stdout=o, stderr=e, timeout=timeout)
        if r.returncode in (-signal.SIGXFSZ, -signal.SIGXCPU) or o.tell() > 19 << 20: raise subprocess.TimeoutExpired(cmd, 20)
        o.seek(0); e.seek(0); r.stdout, r.stderr = o.read(), e.read(); return r
def run(cmd, t=20):
    try: r = limited(cmd, t); return r.returncode, r.stdout, r.stderr
    except subprocess.TimeoutExpired: return 'timeout', b'', b''
def same(a, x, y):
    """Output and exit code of rustc's program against ours. An abort of rustc's programs loses what stdout still held, on
    wasm and with glibc; there `stdbuf` helps."""
    want, got = (101 if r[0] in (-6, 134) else r[0] for r in (x, y))
    return want == got and (y[1].startswith(x[1]) if a.wasm and want == 101 else x[1] == y[1])
def setup(a):
    a.wasm = a.target.startswith('wasm'); a.run = ['wasmtime', 'run'] if a.wasm else []; a.ref = a.run or (['stdbuf', '-o0'] if sys.platform == 'linux' else []); a.t = ['--target', a.target] if a.target else []
    # The images of the library, which are larger than what `run` lets a program write.
    subprocess.run([a.cc, '--make-std', *a.t[1:]], capture_output=True)
def one(a, seed):
    f = f'{a.tmp}/m{seed}'; files = spread(Gen(seed).program(), seed); libs = [f'{a.tmp}/lib{seed}{x}.rlib' for x in 'ab']
    for n, text in files.items(): open(f'{f}{n}.rs', 'w').write(text.replace('INTO_', f'm{seed}'))
    def clean():
        if not a.keep:
            for e in [f + '.a', f + '.b', *libs] + [f'{f}{n}.rs' for n in files]:
                try: os.remove(e)
                except OSError: pass
    # What overflows for certain is refused otherwise; such programs are of use here.
    allow = ['-A', 'arithmetic_overflow', '-A', 'unconditional_panic', '-A', 'macro_expanded_macro_exports_accessed_by_absolute_paths']
    theirs, ours = ['rustc', '--edition', '2021', '-A', 'warnings', *allow, '-C', 'debug-assertions=on'] + a.t, [a.cc, '--edition', '2021', *allow] + a.t
    if 'lib' in files:
        lib = ['--crate-type', 'lib', '--crate-name', 'outside', f + 'lib.rs', '-o']; r = run([*theirs, *lib, libs[0]], 60)
        if r[0] == 0:
            c = run([*ours, *lib, libs[1]])
            if c[0] != 0: return ('FAIL', f'{f}lib.rs: {c[0]} {c[2].decode(errors="replace")[:200].strip()}')
            theirs += ['--extern', f'outside={libs[0]}']; ours += ['--extern', f'outside={libs[1]}']
    r = run([*theirs, f + '.rs', '-o', f + '.a'], 60)
    if r[0] != 0:
        # Both should say no.
        c = run([*ours, f + '.rs', '-o', f + '.b'])
        bad = c[0] not in (0, 1) or b'error: internal' in c[2] or b'panicked' in c[2]
        if c[0] == 0 and not borrowcheck.alone_tells(r[2].decode()): return ('FAIL', f'{f}.rs: accepted, but rustc says {r[2].decode()[:200]}')
        if not bad: e = [l for l in r[2].decode().splitlines() if l.startswith('error')]; clean(); return ('rejected', e[0] if e else '?')
        return ('FAIL', f'{f}.rs: crash, exit {c[0]}: {c[2][:200]}')
    want = run(a.ref + [f + '.a']); c = run([*ours, f + '.rs', '-o', f + '.b', '-j', str(1 + seed % 8)])
    if c[0] != 0: return ('FAIL', f'{f}.rs: {c[0]} {c[2].decode(errors="replace")[:200].strip()}')
    got = run(a.run + [f + '.b'])
    if not same(a, want, got): return ('FAIL', f'{f}.rs: output differs ({want[0]}, {got[0]})')
    clean(); return ('ok', '')
if __name__ == '__main__':
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--cc', required=True); ap.add_argument('-n', type=int, default=200); ap.add_argument('-s', type=int, default=1); ap.add_argument('-j', type=int, default=6); ap.add_argument('--tmp', default='/tmp/macrofuzz'); ap.add_argument('--keep', action='store_true'); ap.add_argument('-v', action='store_true')
    ap.add_argument('--target', default='', help='for rustc and COMPILER; default: the host')
    a = ap.parse_args(); setup(a); os.makedirs(a.tmp, exist_ok=True)
    n = {}; why = {}
    with ThreadPoolExecutor(a.j) as ex:
        for k, m in ex.map(lambda s: one(a, s), range(a.s, a.s + a.n)):
            n[k] = n.get(k, 0) + 1
            if k == 'FAIL': print(m, flush=True)
            if k == 'rejected': why[m[:60]] = why.get(m[:60], 0) + 1
    if a.v: print('\n'.join(f'{v:5} {k}' for k, v in sorted(why.items(), key=lambda x: -x[1])[:20]))
    print(n); sys.exit(1 if n.get('FAIL') or not n.get('ok') else 0)
