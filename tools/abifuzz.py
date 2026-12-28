#!/usr/bin/env python3
"""abifuzz.py --cc COMPILER [-n COUNT] [-s SEED] [-j JOBS] [-t TARGET] [--tmp DIR] [--keep]
Random signatures with structs, unions, enums with data, arrays and many arguments, called in both directions between a program and C compiled by clang (on macOS and for wasm) or gcc: directly, through fn
pointers and from generic fns. Each side checks every field it gets. `--cc rustc` tests the generator. For wasm32-wasip1 also
rust-lld, wasm-merge (binaryen), wasm-tools and wasmtime. macOS has no way to import from a library of ours, so there C fns come from `dlsym`.
Transparent structs stand for what is in them; a fn pointer transmuted to a type where the others are wrapped must work the same, also with our own convention.
Variadic C fns too; on macOS that is `snprintf`. `--win`: with the convention of Windows, on x86-64 Linux.
`--vectors`: also with vectors of 16 bytes, and with more alignment; `--avx`: also those of 32 and 64, on a processor that has AVX-512."""
import argparse, glob, os, platform, random, re, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow
INTS = [('i8', 'int8_t', 1), ('u8', 'uint8_t', 1), ('i16', 'int16_t', 2), ('u16', 'uint16_t', 2), ('i32', 'int32_t', 4), ('u32', 'uint32_t', 4), ('i64', 'int64_t', 8), ('u64', 'uint64_t', 8), ('usize', 'size_t', 0), ('*const u8', 'const uint8_t *', 0), ("Option<&'static u8>", 'const uint8_t *', 0), ('Option<std::ptr::NonNull<u8>>', 'const uint8_t *', 0), ('Option<extern "C" fn()>', 'const uint8_t *', 0), ('i128', '__int128', 16), ('u128', 'unsigned __int128', 16), ('bool', '_Bool', 1)]
# The type of an enum's discriminant.
TAGS = [t for t in INTS if t[0][0] in 'iu'] + [('isize', 'ptrdiff_t', 0)]
FLOATS = [('f32', 'float', 4), ('f64', 'double', 8)]
class T: pass
VECTORS = [('__m128i', 16), ('__m128', 16), ('__m128d', 16)] if platform.machine() == 'x86_64' else [('int32x4_t', 16), ('float32x4_t', 16), ('uint8x8_t', 8), ('float32x2_t', 8)]
AVX = [('__m256i', 32), ('__m256', 32), ('__m512i', 64), ('__m512d', 64)]
C_REP = {'': '', 'packed': '__attribute__((packed))', 'align(16)': '__attribute__((aligned(16)))', 'align(32)': '__attribute__((aligned(32)))', 'align(64)': '__attribute__((aligned(64)))'}
WRAPS = [('W', 'W(', ')', '.0'), ('V', 'V { z: (), w: W(', '), p: PhantomData }', '.w.0'), ('U', 'U(PhantomData, V { z: (), w: W(', '), p: PhantomData }, [])', '.1.w.0'),
  ('ManuallyDrop', 'ManuallyDrop::new(', ')', '.un()'), ('MaybeUninit', 'MaybeUninit::new(', ')', '.un()'), ('Reverse', 'Reverse(', ')', '.un()'), ('X', 'X::X(', ')', '.un()')]
# Enums around what may be null: they do not travel like `Option<&str>`.
HID = {'mu': ("Option<MaybeUninit<&'static str>>", 'Some(MaybeUninit::new(@))', '@.unwrap().un()'), 'wmu': ("Option<W<MaybeUninit<&'static str>>>", 'Some(W(MaybeUninit::new(@)))', '@.unwrap().0.un()'), 'uni': ("Option<Uni>", 'Some(Uni { s: @ })', 'unsafe { @.unwrap().s }')}
def wide(t):
    if t.k in ('st', 'un', 'en'): return any(wide(f) for _, f in t.f)
    inner = getattr(t, 'i', None) if t.k == 'tr' else t.e if t.k == 'arr' else None
    return wide(inner) if inner else t.k == 'vec' and t.size > 16
class Gen:
    def __init__(s, seed, wide):
        s.r, s.pw, s.structs, s.fl = random.Random(seed), 8 if wide else 4, [], [0, .3, .5, .8][seed % 4]
        for i in range(12): s.structs.append(s.struct(i))
        s.fns = [s.fn(i) for i in range(16)]
        s.vs = [s.vari(i) for i in range(8)]
    def scalar(s, small=False):
        t = T(); t.k, (t.rs, t.c, z) = 'int', s.r.choice([x for x in INTS if not small or x[2] in (1, 2)] if s.r.random() >= s.fl else FLOATS); t.size = t.al = z or s.pw; return t
    def vector(s): t = T(); t.k = 'vec'; t.rs, t.size = s.r.choice(VECTORS); t.c, t.al = t.rs, t.size; return t
    def field(s, room, small):
        if OPT.vectors and s.r.random() < .4:
            t = s.vector()
            if t.size <= room: return t
        x = s.r.random()
        if x < .15 and s.structs: t = s.r.choice(s.structs); return t if t.size <= room else s.scalar(small)
        if x < .35:
            t = T(); t.k, t.e = 'arr', s.scalar(small); t.n = s.r.randint(1, 5); t.al = t.e.al; t.size = t.n * t.e.size; t.rs = f'[{t.e.rs}; {t.n}]'; return t
        return s.scalar(small)
    def struct(s, i):
        t = T(); t.k, t.rs, t.c, t.f, want, small, fl = 'st', f'S{i}', f'S{i}', [], s.r.choice([1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 15, 16, 16, 17, 20, 24, 31, 32, 33, 40, 150]), s.r.random() < .4, s.fl
        if fl and s.r.random() < .4: s.fl = 1 # all of them floats
        if s.r.random() < .25:
            t.k = 'un'; t.f = [(f'f{j}', s.field(want, small)) for j in range(s.r.randint(1, 4))]; s.fl = fl
            t.al = max(f.al for _, f in t.f); t.size = (max(f.size for _, f in t.f) + t.al - 1) // t.al * t.al; return t
        if s.r.random() < .3: s.enum(t, want, small); s.fl = fl; return t
        at = 0
        # Without padding, or aligned to more than its fields.
        t.rep = s.r.choice([''] * 8 + ['packed', 'align(16)'] + ['align(32)', 'align(64)'] * OPT.vectors)
        while at < want:
            f = s.field(want, small); al = 1 if t.rep == 'packed' else f.al
            if al < f.al and s.strict(f): continue
            at = (at + al - 1) // al * al; t.f.append((f'f{len(t.f)}', f)); at += f.size
        s.fl = fl; t.al = 1 if t.rep == 'packed' else max([int(t.rep[6:-1]) if t.rep else 1] + [f.al for _, f in t.f]); t.size = (at + t.al - 1) // t.al * t.al; return t
    def enum(s, t, want, small):
        """An enum with data. For C it is a union of structs that all begin with the discriminant; with `repr(C)` a struct
        of the discriminant and a union; without data in any variant just an integer. `t.vs`: of each variant the discriminant and where its fields are in `t.f`."""
        t.k, t.tag, t.outer = 'en', s.r.choice(TAGS), s.r.random() < .3
        size = t.tag[2] or s.pw
        low, high = (-1 << 8 * size - 1, (1 << 8 * size - 1) - 1) if t.tag[0][0] == 'i' else (0, (1 << 8 * size) - 1)
        t.rep, t.vs = s.r.choice([''] * 8 + ['align(16)']), []
        up = lambda n, al: (n + al - 1) // al * al
        t.al, bodies = size, []
        for d in s.r.sample([low, high, 0, 1, 2, 3, 77], s.r.randint(1, 4)):
            if any(d == v[0] for v in t.vs): continue
            first, at, al = len(t.f), 0 if t.outer else size, 1 if t.outer else size
            for _ in range(s.r.choice([0, 1, 1, 2, 3])):
                f = s.field(want, small)
                t.f.append((f'f{len(t.f)}', f)); at = up(at, f.al) + f.size; al = max(al, f.al)
            t.vs.append((d, first, len(t.f))); bodies.append((up(at, al), al))
        if not t.f: t.rep, t.outer, t.al, t.size = '', False, size, size; return
        al = max(al for _, al in bodies)
        size = up(size, al) + up(max(z for z, _ in bodies), al) if t.outer else up(max(z for z, _ in bodies), al)
        t.al = max(t.al, al, 16 if t.rep else 1); t.size = up(size, t.al)
    def ctype(s, t):
        """The definition of a struct, a union or an enum in C, without its name."""
        fields = lambda l: ' '.join(s.cdecl(f, n) + ';' for n, f in l)
        if t.k != 'en': return f'{"union" if t.k == "un" else "struct"} {{ {fields(t.f)} }}'
        if not t.f: return t.tag[1]
        tag = f'{t.tag[1]} tag;'
        l = ' '.join(f'struct {{ {"" if t.outer else tag} {fields(t.f[a:b])} }} v{i};' for i, (_, a, b) in enumerate(t.vs))
        return f'struct {{ {tag} union {{ {l} }} u; }}' if t.outer else f'union {{ {l} }}'
    def rtype(s, t):
        """The definition in Rust."""
        fields = lambda l: ', '.join(f'{n}: {f.rs}' for n, f in l)
        rep = [t.tag[0]] if t.k == 'en' else []
        if t.k != 'en' or t.outer: rep.insert(0, 'C')
        if getattr(t, 'rep', ''): rep.append(t.rep)
        if t.k == 'en': kind, body = 'enum', ', '.join(f'V{i} {{ {fields(t.f[a:b])} }} = {d}' for i, (d, a, b) in enumerate(t.vs))
        else: kind, body = 'union' if t.k == 'un' else 'struct', fields(t.f)
        return f'#[repr({", ".join(rep)})] #[derive(Clone, Copy)] {kind} {t.rs} {{ {body} }}'
    def strict(s, t):
        """Has it a struct in it that says how it is aligned? No packed one may have that in it."""
        return getattr(t, 'rep', '').startswith('align') or t.k in ('st', 'un', 'en') and any(s.strict(f) for _, f in t.f)
    def ty(s): t = s.r.choice(s.structs) if s.r.random() < .5 else s.vector() if OPT.vectors and s.r.random() < .5 else s.scalar(); return s.wrap(t) if s.r.random() < .15 else t
    def wrap(s, i): t = T(); (n, t.pre, t.post, t.at), t.k, t.i, t.c, t.size, t.al = s.r.choice(WRAPS), 'tr', i, i.c, i.size, i.al; t.rs = f'{n}<{i.rs}>'; return t
    def other(s, t):
        """A type that is passed like `t`."""
        if t.k == 'tr': return t.i
        # Enums like `Option` around what cannot be null; two words too.
        if t.k == 'str' and s.r.random() < .6: return s.odd('ostr')
        if t.k == 'int' and t.rs[0] in 'iu' and t.size < 16 and s.r.random() < .5: o = T(); o.__dict__.update(t.__dict__); o.rs = s.r.choice(['Option<NonZero<@>>', 'Option<W<NonZero<@>>>', 'Result<(), NonZero<@>>']).replace('@', t.rs); o.nz = t; return o
        if t.k == 'int' and t.rs[0] in '*O' and s.r.random() < .6: o = T(); o.__dict__.update(t.__dict__); o.rs = s.r.choice(['Option<NonNull<u32>>', "Option<&'static u8>", "Option<W<&'static u16>>", 'Option<fn()>', '*mut u16', "Result<(), &'static u64>"]); o.nz = t; return o
        return s.wrap(t)
    def fn(s, i):
        f = T(); f.i, f.p, f.ret = i, [s.ty() for _ in range(s.r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 16]))], s.ty() if s.r.random() < .85 else None
        f.pv, f.rv = [s.val(t) for t in f.p], f.ret and s.val(f.ret); f.how = s.r.choice(['plain', 'open', 'fwd'])
        # With our own convention there may be fat pointers and `()` too.
        f.q, f.qv = [*f.p], [*f.pv]
        for _ in range(s.r.choice([0, 1, 1, 2])): j, x = s.r.randint(0, len(f.q)), s.r.choice(['str', 'str', 'unit', *HID]); f.q.insert(j, s.wrap(s.odd(x)) if s.r.random() < .5 else s.odd(x)); f.qv.insert(j, s.r.randint(0, 9))
        f.u, f.uv = (s.odd(s.r.choice(['str', *HID])), s.r.randint(0, 9)) if s.r.random() < .25 else (f.ret, f.rv); return f
    def odd(s, k): t = T(); t.k, t.rs = k, HID[k][0] if k in HID else "&'static str" if k == 'str' else "Option<&'static str>" if k == 'ostr' else '()'; t.c = t.size = t.al = None; return t
    def vari(s, i):
        f = T(); f.i, f.p, f.ret = i, [s.ty() for _ in range(s.r.choice([1, 1, 2, 3, 5, 8, 10]))], s.ty() if s.r.random() < .8 else None; f.x = []
        # In front of `...` gcc and we pass vectors above 16 bytes in registers, as the ABI says, LLVM in memory.
        if OPT.avx: f.p = [t for t in f.p if not wide(t)] or [s.scalar()]
        n = s.r.choice([0, 1, 2, 3, 6, 9, 14])
        while len(f.x) < n:
            t = s.scalar()
            if t.size in (4, 8) and t.rs != 'f32' and t.rs[0] != 'O': f.x.append(t)
        f.pv, f.xv, f.rv = [s.val(t) for t in f.p], [s.val(t) for t in f.x], f.ret and s.val(f.ret); return f
    def val(s, t):
        if t.k == 'tr': return s.val(t.i)
        if t.k == 'st': return [s.val(f) for _, f in t.f]
        if t.k == 'en': i = s.r.randrange(len(t.vs)); return i, [s.val(f) for _, f in t.f[slice(*t.vs[i][1:])]]
        # Of a union one field is set and looked at.
        if t.k == 'un': i = s.r.randrange(len(t.f)); return i, s.val(t.f[i][1])
        if t.k == 'arr': return [s.val(t.e) for _ in range(t.n)]
        if t.k == 'vec': return [s.r.getrandbits(64) for _ in range(t.size // 8)]
        if t.rs == 'bool': return s.r.randint(0, 1)
        if t.rs[0] == 'f': return s.r.choice([-3, 7, 1 << 20, 12345, -999999]) / 4 + s.r.randint(0, 99)
        n = 8 * t.size; v = s.r.choice([0] * (t.rs[0] == 'O') + [s.r.getrandbits(n), s.r.getrandbits(n), (1 << n) - 1, 1 << n - 1]); return v - (1 << n) if t.rs[0] == 'i' and v >> n - 1 else v
    def lit(s, t, v, rs):
        if rs and hasattr(t, 'nz'): return f'cv::<{t.nz.rs}, {t.rs}>({s.lit(t.nz, v, 1)})'
        if t.k in HID: return HID[t.k][1].replace('@', s.lit(s.odd('str'), v, 1))
        if t.k == 'ostr': return 'Some(' + s.lit(s.odd('str'), v, 1) + ')'
        if t.k == 'tr': return t.pre + s.lit(t.i, v, 1) + t.post if rs else s.lit(t.i, v, 0)
        if t.k == 'str': return '"' + 'abcdefghi'[:v] + '"'
        if t.k == 'unit': return '()'
        if t.k == 'un': n, f = t.f[v[0]]; x = s.lit(f, v[1], rs); return f'{t.rs} {{ {n}: {x} }}' if rs else f'({t.c}){{.{n} = {x}}}'
        if t.k == 'en':
            i, (d, first, end) = v[0], t.vs[v[0]]; l = [(n, s.lit(f, x, rs)) for (n, f), x in zip(t.f[first:end], v[1])]
            if rs: return f'{t.rs}::V{i} {{ ' + ', '.join(f'{n}: {x}' for n, x in l) + ' }'
            tag, l = s.tag(t, d), ', '.join(x for _, x in l)
            if not t.f: return tag
            return f'({t.c}){{{tag}, {{.v{i} = {{{l}}}}}}}' if t.outer else f'({t.c}){{.v{i} = {{{tag}{", " * bool(l)}{l}}}}}'
        if t.k == 'st': a = [s.lit(f, x, rs) for (_, f), x in zip(t.f, v)]; return f'{t.rs} {{ ' + ', '.join(f'{n}: {x}' for (n, _), x in zip(t.f, a)) + ' }' if rs else f'({t.c}){{' + ', '.join(a) + '}'
        if t.k == 'arr': a = ', '.join(s.lit(t.e, x, rs) for x in v); return f'[{a}]' if rs else f'{{{a}}}'
        if t.k == 'vec': w = ', '.join(f'{x}u64' if rs else f'{x:#x}ull' for x in v); return f'unsafe {{ transmute::<[u64; {len(v)}], {t.rs}>([{w}]) }}' if rs else f'(({t.c})({s.words(t)}){{{w}}})'
        if t.rs[0] == 'f': return f'{v}{t.rs if rs else "f" if t.rs == "f32" else ""}'
        if rs and t.rs[0] == 'O': return f'opt::<{t.rs}>({v})'
        if rs: return ['false', 'true'][v] if t.rs == 'bool' else f'{v}usize as *const u8' if t.rs[0] == '*' else f'{v}'
        v &= (1 << 128) - 1; h = f'({t.c})'
        return f'({h}{v >> 64:#x}ull << 64 | {h}{v & (1 << 64) - 1:#x}ull)' if t.size == 16 else f'({t.c}){v & (1 << 64) - 1:#x}ull'
    def checks(s, t, v, at, rs):
        if rs and hasattr(t, 'nz'): return s.checks(t.nz, v, f'cv::<{t.rs}, {t.nz.rs}>({at})', 1)
        if t.k in HID: return s.checks(s.odd('str'), v, HID[t.k][2].replace('@', at), 1)
        if t.k == 'ostr': return s.checks(s.odd('str'), v, at + '.unwrap()', 1)
        if t.k == 'tr': return s.checks(t.i, v, at + t.at if rs else at, rs)
        if t.k == 'str': return [f'if {at}.len() != {v} {{ bad(@); }}'] + [f'if {at}.as_bytes()[{v - 1}] != {96 + v} {{ bad(@); }}'] * (v > 0)
        if t.k == 'unit': return []
        if t.k == 'un': n, f = t.f[v[0]]; l = s.checks(f, v[1], f'{at}.{n}', rs); return [c if c.startswith('unsafe') else f'unsafe {{ {c} }}' for c in l] if rs else l
        if t.k == 'en':
            i, (d, first, end) = v[0], t.vs[v[0]]; l = list(zip(t.f[first:end], v[1]))
            if rs:
                inner = ' '.join(c for (n, f), x in l for c in s.checks(f, x, n, 1))
                return [f'match {{ {at} }} {{ {t.rs}::V{i} {{ {", ".join(n for (n, _), _ in l)} }} => {{ {inner} }} #[allow(unreachable_patterns)] _ => {{ bad(@); }} }}']
            if not t.f: return [f'if ({at} != {s.tag(t, d)}) bad(@);']
            u = f'{at}.u.v{i}' if t.outer else f'{at}.v{i}'
            return [f'if ({at if t.outer else u}.tag != {s.tag(t, d)}) bad(@);'] + [c for (n, f), x in l for c in s.checks(f, x, f'{u}.{n}', 0)]
        if t.k == 'st': return [c for (n, f), x in zip(t.f, v) for c in s.checks(f, x, f'{at}.{n}', rs)]
        if t.k == 'arr': return [c for i, x in enumerate(v) for c in s.checks(t.e, x, f'{at}[{i}]', rs)]
        if t.k == 'vec': return [f'if unsafe {{ transmute::<{t.rs}, [u64; {len(v)}]>({at}) }}[{i}] != {x}u64 {{ bad(@); }}' if rs else f'if ((({s.words(t)}){at})[{i}] != {x:#x}ull) bad(@);' for i, x in enumerate(v)]
        if rs and t.rs[0] == 'O': return [f'if usz({at}) != {v} {{ bad(@); }} if ({{ {at} }}).is_none() != {["false", "true"][v == 0]} {{ bad(@); }}']
        return [f'if {at} != {"(" + s.lit(t, v, 1) + ")" if t.rs[0] == "*" else s.lit(t, v, 1)} {{ bad(@); }}' if rs else f'if ({at} != {s.lit(t, v, 0)}) bad(@);']
    def tag(s, t, d):
        """The discriminant `d` in C."""
        i = T(); i.k, (i.rs, i.c, z) = 'int', t.tag; i.size = z or s.pw; return s.lit(i, d, 0)
    def words(s, t): return f'V{t.size}'
    def body(s, l, i): return ' '.join(x.replace('@', str(i)) for x in l)
    def cdecl(s, t, n): return f'{t.e.c} {n}[{t.n}]' if t.k == 'arr' else f'{t.c} {n}'
    def c(s):
        o = ['#include <stdint.h>\n#include <stddef.h>\n#include <stdarg.h>\nstatic int nbad; static void bad(int i) { if (!nbad) nbad = i; }\nint c_bad(void) { return nbad; }']
        if OPT.vectors: o.append(f'#include <{"immintrin" if VECTORS[0][0][0] == "_" else "arm_neon"}.h>\n' + '\n'.join(f'typedef unsigned long long V{z} __attribute__((vector_size({z})));' for z in (8, 16, 32, 64)))
        for t in s.structs: o.append(f'typedef {s.ctype(t)} {C_REP[getattr(t, "rep", "")]} {t.c}; _Static_assert(sizeof({t.c}) == {t.size}, "");')
        for f in s.fns:
            r, ps = f.ret.c if f.ret else 'void', ', '.join(f'{t.c} a{j}' for j, t in enumerate(f.p)) or 'void'
            ck = s.body([c for j, (t, v) in enumerate(zip(f.p, f.pv)) for c in s.checks(t, v, f'a{j}', 0)], 1000 + f.i)
            spoil = ' '.join(f'((volatile unsigned char *)&a{j})[0] ^= 0xff;' for j, t in enumerate(f.p) if getattr(t, 'i', t).k in ('st', 'un', 'en')) # the copy is the callee's
            o.append(f'{r} c_{f.i}({ps}) {{ {ck} {spoil} {"return " + s.lit(f.ret, f.rv, 0) + ";" if f.ret else ""} }}')
            call, a = f'{r} (*p)({ps})', ', '.join(s.lit(t, v, 0) for t, v in zip(f.p, f.pv))
            o.append(f'void c_cb{f.i}({call}) {{ {f"{r} x = p({a});" if f.ret else f"p({a});"} {s.body(s.checks(f.ret, f.rv, "x", 0), 2000 + f.i) if f.ret else ""} }}')
        for f in s.vs:
            ps = ', '.join(f'{t.c} a{j}' for j, t in enumerate(f.p)); ck = s.body([c for j, (t, v) in enumerate(zip(f.p, f.pv)) for c in s.checks(t, v, f'a{j}', 0)], 6000 + f.i)
            ck += ''.join(f' {{ {t.c} x = va_arg(l, {t.c}); {s.body(s.checks(t, v, "x", 0), 7000 + f.i)} }}' for t, v in zip(f.x, f.xv))
            o.append(f'{f.ret.c if f.ret else "void"} c_v{f.i}({ps}, ...) {{ va_list l; va_start(l, a{len(f.p) - 1}); {ck} va_end(l); {"return " + s.lit(f.ret, f.rv, 0) + ";" if f.ret else ""} }}')
        return '\n'.join(o) + '\n'
    def rs(s, dl):
        o = ['#![allow(warnings)]\n' + ('#![feature(simd_ffi)]\nuse std::arch::' + ('x86_64' if VECTORS[0][0][0] == '_' else 'aarch64') + '::*;\n' if OPT.vectors else '') + 'use std::{cmp::Reverse, marker::PhantomData, mem::{transmute, ManuallyDrop, MaybeUninit}, num::NonZero, ptr::NonNull};\n#[repr(transparent)] #[derive(Clone, Copy)] enum X<T> { X(T) }\n#[derive(Clone, Copy)] union Uni { s: &\'static str }\ntrait Un<T> { fn un(&self) -> T; } impl<T: Copy> Un<T> for ManuallyDrop<T> { fn un(&self) -> T { **self } } impl<T: Copy> Un<T> for MaybeUninit<T> { fn un(&self) -> T { unsafe { self.assume_init() } } } impl<T: Copy> Un<T> for Reverse<T> { fn un(&self) -> T { self.0 } } impl<T: Copy> Un<T> for X<T> { fn un(&self) -> T { let X::X(x) = *self; x } }\nfn cv<A, B>(x: A) -> B { unsafe { std::mem::transmute_copy(&x) } }\n#[repr(transparent)] #[derive(Clone, Copy)] struct W<T>(T);\n#[repr(transparent)] #[derive(Clone, Copy)] struct V<T> { z: (), w: W<T>, p: PhantomData<u64> }\n#[repr(transparent)] #[derive(Clone, Copy)] struct U<T>(PhantomData<T>, V<T>, [u8; 0]);\nextern "C" { fn putchar(c: i32) -> i32; }\nstatic mut NBAD: i32 = 0;\nfn opt<T>(x: usize) -> T { unsafe { std::mem::transmute_copy(&x) } } fn usz<T>(x: T) -> usize { unsafe { std::mem::transmute_copy(&x) } }\nfn bad(i: i32) { unsafe { if NBAD == 0 { NBAD = i; } } }\nfn num(n: i32) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + n % 10); } }']
        if dl: o.append('extern "C" { fn dlopen(p: *const u8, f: i32) -> *mut u8; fn dlsym(h: *mut u8, p: *const u8) -> *mut u8; }')
        for t in s.structs: o.append(s.rtype(t))
        d, m = ['fn c_bad() -> i32;'], ['fn main() { unsafe {']
        def sym(n, ty): m.append(f'let {n}: {ty} = {{ let p = dlsym(h, b"{n}\\0" as *const u8); *(&p as *const *mut u8 as *const {ty}) }};')
        if dl: m.append('let h = dlopen(b"LIB\\0" as *const u8, 2);'); sym('c_bad', 'extern "C" fn() -> i32')
        for f in s.fns:
            i, ret, tys = f.i, f' -> {f.ret.rs}' if f.ret else '', ', '.join(t.rs for t in f.p)
            ps = ', '.join(f'mut a{j}: {t.rs}' for j, t in enumerate(f.p)); ty = f'extern "C" fn({tys}){ret}'
            ck = s.body([c for j, (t, v) in enumerate(zip(f.p, f.pv)) for c in s.checks(t, v, f'a{j}', 1)], 3000 + i)
            args = ', '.join(s.lit(t, v, 1) for t, v in zip(f.p, f.pv)); names = ', '.join(f'a{j}' for j in range(len(f.p)))
            if dl: sym(f'c_{i}', ty); sym(f'c_cb{i}', f'extern "C" fn({ty})')
            else: d.append(f'fn c_{i}({ps.replace("mut ", "")}){ret}; fn c_cb{i}(p: {ty});')
            # Our fn, which C calls; `open`: with a type parameter for the first argument; `fwd`: passes on to C what C gave it.
            val = s.lit(f.ret, f.rv, 1) if f.ret else ''
            if f.how == 'fwd' and not dl: val = f'unsafe {{ c_{i}({names}) }}'
            g = f.how == 'open' and f.p and f.p[0].rs[0] != '*'
            o.append(f'extern "C" fn r_{i}{"<T: Look>" if g else ""}({ps.replace("mut a0: " + f.p[0].rs, "mut a0: T", 1) if g else ps}){ret} {{ {ck if not g else s.body([c for j, (t, v) in enumerate(zip(f.p, f.pv)) if j for c in s.checks(t, v, f"a{j}", 1)], 3000 + i) + " a0.look();"} {val} }}')
            if g:
                o.append(f'fn o_{i}<T>(f: extern "C" fn(T{"".join(", " + t.rs for t in f.p[1:])}){ret}, {ps.replace("mut a0: " + f.p[0].rs, "a0: T", 1)}){ret} {{ f({names}) }}')
            me = f'r_{i}::<{f.p[0].rs}>' if g else f'r_{i}'
            m.append(f'c_cb{i}({me});')
            how = [f'c_{i}({args})', f'{me}({args})', f'{{ let p: {ty} = {me}; p({args}) }}']
            if g: how.append(f'o_{i}({me}, {args})'); how += [f'o_{i}(c_{i}, {args})'] if dl else []
            # The same with everything wrapped that was not, and the other way around.
            tt = [s.other(t) if s.r.random() < .7 else t for t in f.p]; tr = f.ret and s.other(f.ret); to = f'extern "C" fn({", ".join(t.rs for t in tt)}){" -> " + tr.rs if tr else ""}'; ta = ', '.join(s.lit(t, v, 1) for t, v in zip(tt, f.pv))
            for h in [me] + ([] if dl else [f'c_{i}']):
                m.append(f'let x = transmute::<{ty if h == me else "unsafe " + ty}, {to}>({h})({ta}); ' + (s.body(s.checks(tr, f.rv, 'x', 1), 9000 + i) if tr else ''))
            qr = f' -> {f.u.rs}' if f.u else ''; gq = bool(f.q) and s.r.random() < .4; qs = ', '.join(f'mut a{j}: {"T" if gq and not j else t.rs}' for j, t in enumerate(f.q))
            o.append(f'fn q_{i}{"<T>" if gq else ""}({qs}){qr} {{ {s.body([c for j, (t, v) in enumerate(zip(f.q, f.qv)) if j or not gq for c in s.checks(t, v, f"a{j}", 1)], 10000 + i)} {s.lit(f.u, f.uv, 1) if f.u else ""} }}')
            tt = [s.other(t) if s.r.random() < .7 else t for t in f.q]; tr = f.u and s.other(f.u)
            m.append(f'let x = transmute::<fn({", ".join(t.rs for t in f.q)}){qr}, fn({", ".join(t.rs for t in tt)}){" -> " + tr.rs if tr else ""}>(q_{i}{f"::<{f.q[0].rs}>" if gq else ""})({", ".join(s.lit(t, v, 1) for t, v in zip(tt, f.qv))}); ' + (s.body(s.checks(tr, f.uv, 'x', 1), 11000 + i) if tr else ''))
            for k, h in enumerate(how): m.append(f'let x = {h}; ' + (s.body(s.checks(f.ret, f.rv, 'x', 1), 4000 + 100 * k + i) if f.ret else ''))
        for f in s.vs:
            x = ''.join(f', {s.lit(t, v, 1)}{"" if t.rs[0] in "*f" else t.rs}' for t, v in zip(f.x, f.xv))
            if dl:
                fmt = ''.join(('%.2f' if t.rs == 'f64' else '%#llx' if t.size == 8 else '%d' if t.rs == 'i32' else '%u') + ' ' for t in f.x)
                want = ''.join((f'{v:.2f}' if t.rs == 'f64' else (f'{v & (1 << 64) - 1:#x}' if v else '0') if t.size == 8 else str(v)) + ' ' for t, v in zip(f.x, f.xv))
                m.append(f'{{ let mut b = [1u8; 600]; let n = snprintf(&mut b as *mut u8, 600, b"{fmt}\\0" as *const u8{x}); let w = b"{want}\\0"; if n != {len(want)} {{ bad({6000 + f.i}); }} let mut i = 0; while i < {len(want) + 1} {{ if b[i] != w[i] {{ bad({7000 + f.i}); }} i += 1; }} }}')
            else:
                d.append(f'fn c_v{f.i}({", ".join(f"a{j}: {t.rs}" for j, t in enumerate(f.p))}, ...){" -> " + f.ret.rs if f.ret else ""};')
                m.append(f'let x = c_v{f.i}({", ".join(s.lit(t, v, 1) for t, v in zip(f.p, f.pv))}{x}); ' + (s.body(s.checks(f.ret, f.rv, 'x', 1), 8000 + f.i) if f.ret else ''))
        if dl: o.append('extern "C" { fn snprintf(p: *mut u8, n: usize, f: *const u8, ...) -> i32; }')
        seen, looks = set(), []
        for f in s.fns:
            if f.how == 'open' and f.p and f.p[0].rs[0] != '*' and f.p[0].rs not in seen: seen.add(f.p[0].rs); looks.append(f'impl Look for {f.p[0].rs} {{ fn look(&self) {{ let x = *self; {s.body(s.checks(f.p[0], f.pv[0], "x", 1), 5000 + f.i) if sum(q.how == "open" and bool(q.p) and q.p[0].rs == f.p[0].rs for q in s.fns) == 1 else ""} }} }}')
        o.append('trait Look { fn look(&self); }\n' + '\n'.join(looks))
        if not dl: o.append('extern "C" { ' + '\n'.join(d) + ' }')
        m.append('if NBAD == 0 { NBAD = c_bad(); } num(NBAD); putchar(10); } }')
        return '\n'.join(o + m) + '\n'

ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument('--cc', required=True); ap.add_argument('-n', type=int, default=200); ap.add_argument('-s', type=int, default=1); ap.add_argument('-j', type=int, default=4)
ap.add_argument('-t', default=''); ap.add_argument('--tmp'); ap.add_argument('--keep', action='store_true'); ap.add_argument('--win', action='store_true')
ap.add_argument('--vectors', action='store_true'); ap.add_argument('--avx', action='store_true'); a = OPT = ap.parse_args()
if a.avx: a.vectors = True; VECTORS += AVX
if a.vectors: os.environ['RUSTC_BOOTSTRAP'] = '1' # for vectors in foreign declarations
FEATURES = ['-C', 'target-feature=+avx512f'] if a.avx else []
wasm, mac = 'wasm' in a.t, sys.platform == 'darwin'
a.t and not wasm and ('apple' in a.t) != mac and sys.exit('cannot run programs for this target here')
CC = 'clang' if wasm else 'clang' if a.avx and a.win else 'gcc' if sys.platform == 'linux' else 'cc' # clang 18 passes what follows a 128-bit integer that found one register left on x86-64 unlike gcc and rustc; gcc does not align the stack for wide vectors in calls of Windows
D = a.tmp or tempfile.mkdtemp(); os.makedirs(D, exist_ok=True)
def sh(*c, **k): return subprocess.run(['sh', '-c', 'ulimit -t 20; exec "$@"', 'sh', *c], capture_output=True, text=True, timeout=60, **k)
if wasm: root = sh('rustc', '--print', 'sysroot').stdout.strip(); lld = glob.glob(root + '/lib/rustlib/*/bin/rust-lld')[0]
def windows(c, rs):
    """The two sources with all calls between them as Windows has them."""
    c = re.sub(r'^(.* )(c_\w+\()', r'__attribute__((ms_abi)) \1\2', c, flags=re.M).replace('(*p)(', '(__attribute__((ms_abi)) *p)(')
    for name in ['va_list', 'va_start', 'va_end']: c = re.sub(rf'\b{name}\b', f'__builtin_ms_{name}', c)
    return c, re.sub(r'extern "C"(?! \{ fn putchar)', 'extern "win64"', rs)
def one(seed):
    g, d = Gen(seed, not wasm), f'{D}/{seed}'
    os.makedirs(d, exist_ok=True); dl = mac and not wasm
    c, rs = g.c(), g.rs(dl).replace('LIB', d + '/libcside.so')
    if a.win: c, rs = windows(c, rs)
    open(d + '/c.c', 'w').write(c); open(d + '/r.rs', 'w').write(rs)
    def fail(what, r): return f'seed {seed}: {what}: {(r.stderr or r.stdout)[:400]}' if r.returncode else None
    opt = ['-O0', '-O2'][seed & 1]
    r = sh(CC, *(['--target=wasm32', '-nostdlib', '-c', '-ffreestanding', '-mbulk-memory'] if wasm else ['-shared', '-fPIC', *['-mavx512f'] * a.avx]), opt, '-w', d + '/c.c', '-o', d + ('/c.o' if wasm else '/libcside.so'))
    if r.returncode: return fail('clang', r)
    t = ['--target', a.t] if a.t else []
    # As cargo has it: a library that is named. On wasm the two modules of ours are merged later, so there the names stay open; on macOS `dlopen` gets it.
    side = ['-C', 'link-arg=' + (d + '/c.o' if a.cc.endswith('rustc') else '--allow-undefined')] if wasm else [] if dl else ['-L', d, '-l', 'dylib=cside']
    if a.cc.endswith('rustc'): r = sh(a.cc, '--edition', '2021', '-A', 'warnings', '-C', 'debug-assertions=on', *FEATURES, *t, *side, d + '/r.rs', '-o', d + '/r')
    else: r = sh(a.cc, *FEATURES, *t, *side, d + '/r.rs', '-o', d + '/r')
    if r.returncode: return fail('compile', r)
    if wasm and not a.cc.endswith('rustc'):
        # C's own stack and data go below the part of our stack that these programs use.
        r = sh(lld, '-flavor', 'wasm', '--no-entry', '--import-memory', '--import-table', '--export-all', '--table-base=500', '--stack-first', '-z', 'stack-size=65536', d + '/c.o', '-o', d + '/c.wasm')
        if r.returncode: return fail('lld', r)
        w = re.sub(r'\(table \(;0;\) \d+ \d+', '(table (;0;) 1000 1000', sh('wasm-tools', 'print', d + '/r').stdout).replace('(export "memory"', '(export "__indirect_function_table" (table 0)) (export "memory"', 1)
        open(d + '/r.wat', 'w').write(w); open(d + '/c.wat', 'w').write(sh('wasm-tools', 'print', d + '/c.wasm').stdout.replace('(import "env" ', '(import "main" '))
        r = sh('wasm-merge', '-all', d + '/r.wat', 'main', d + '/c.wat', 'env', '-o', d + '/r', '--skip-export-conflicts')
        if r.returncode: return fail('merge', r)
    e = dict(os.environ)
    if not mac: e['LD_LIBRARY_PATH'] = d
    r = sh(*(['wasmtime', 'run'] if wasm else []), d + '/r', **({} if wasm else {'env': e}))
    if r.returncode or r.stdout != '0\n': return f'seed {seed}: exit {r.returncode}, check {r.stdout.strip()} failed {r.stderr[:300]}'
    a.keep or shutil.rmtree(d)
with ThreadPoolExecutor(a.j) as ex: bad = [x for x in ex.map(one, range(a.s, a.s + a.n)) if x]
for x in bad[:10]: print(x)
print(f'{a.n - len(bad)} ok, {len(bad)} bad' + (f' (kept in {D})' if bad else ''))
bad or a.tmp or a.keep or shutil.rmtree(D)
sys.exit(bool(bad))
