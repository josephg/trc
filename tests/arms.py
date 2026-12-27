#!/usr/bin/env python3
"""tests/arms.py COMPILER : small fns whose branches only choose a value, out of all kinds of sources and through small structs, against rustc.

With -O, and without one pass at a time: a fault of one is often covered by another. `choose` in core/src/select.rs once put `x = w` before the
`w = 0` of the same arm, and only `values`, which puts the 0 there itself, kept that out of programs."""
import concurrent.futures
import itertools
import os
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../tools"))
import rustversion  # noqa: E402, F401  rustc of the version that we follow

WITHOUT = ["", "values", "jumps", "cse", "loops", "split"]
SOURCES = {  # what nobody knows
    'param': 'c', 'load': '*m', 'slice': 's[(c & 3) as usize]', 'call': 'far(c)', 'field': 'k.p', 'changed': '{ *m += 1; *m }', 'math': 'c.wrapping_mul(7) ^ a', 'loopvar': 'i', 'min': 'c.min(a)', 'opaque': 'std::hint::black_box(c)', 'local': 't', 'way': 'u', 'round': 'z', 'way_copy': '{ let q = u; q }', 'deref': '*&u', 'far_way': 'far(u)', 'narrow': '(c as u8) as u64',
}
TAKES = {
    'tuple1': '(b, {0}).1', 'tuple0': '({0}, b).0', 'w': 'W({0}).0', 'named': 'Two {{ p: {0}, q: a }}.p', 'nested': '(W({0}), a).0.0', 'let': '{{ let w = ({0}, a); w.0 }}', 'both': '{{ let w = ({0}, a); w.0 ^ w.1 }}', 'fn': 'pair({0}, b).0', 'fnw': 'wrap({0}).0',
    'opt': 'Some({0}).unwrap_or(3)', 'move': '{{ let w = W({0}); let v = w; v.0 }}', 'array': '[{0}, a][0]', 'mut': '{{ let mut w = (a, b); w.0 = {0}; w.0 }}',
}
FORMS = {
    'else': 'if a >= b {{ a }} else {{ {0} }}', 'then': 'if a >= b {{ {0} }} else {{ a }}', 'const': 'if a >= b {{ 2 }} else {{ {0} }}', 'twice': 'if a >= b {{ {1} }} else {{ {0} }}', 'mut': '{{ let mut x = a; if a < b {{ x = {0}; }} x }}',
    'two': '{{ let (x, y) = if a >= b {{ (a, b) }} else {{ ({0}, a) }}; x ^ y << 7 }}', 'match': 'match keep(a, b) {{ Some(_) => 2, None => {0} }}', 'value': 'match keep(a, b) {{ Some(v) => v, None => {0} }}', 'eq': 'if a == b {{ b }} else {{ {0} }}',
}
HEAD = '''#[derive(Clone, Copy)] struct W(u64);
#[derive(Clone, Copy)] struct Two { p: u64, q: u64 }
#[inline(never)] fn far(c: u64) -> u64 { c.wrapping_mul(3) }
fn pair(a: u64, b: u64) -> (u64, u64) { (a, b) }
fn wrap<T>(t: T) -> (T,) { (t,) }
fn keep(a: u64, b: u64) -> Option<u64> { if a != b { Some(a) } else { None } }
'''


def write(folder):
    fns = []
    for (sn, src), (tn, take), (fn, form) in itertools.product(SOURCES.items(), TAKES.items(), FORMS.items()):
        other = TAKES['w' if tn != 'w' else 'tuple1'].format('t')
        fns.append((f'{sn}_{tn}_{fn}', form.format(take.format(src), other)))
    PER = 180
    for n in range(0, len(fns), PER):
        out, calls = [HEAD], []
        for j, (name, e) in enumerate(fns[n:n + PER]):
            how = ['', '#[inline(always)] ', '#[inline(never)] '][j % 3]
            body = e if j % 2 else f'for r in 0..(c & 3) + 1 {{ x ^= {e}; z = z.wrapping_add(x ^ r); u ^= r; }} x'
            out.append(f'{how}fn {name}(a: u64, b: u64, c: u64, m: &mut u64, s: &[u64; 4], k: &Two, i: u64) -> u64 {{ let t = c ^ b; let mut u = c; if i & 1 == 0 {{ u = b; }} let mut z = i; let mut x = 0; {body} }}')
            out.append(f'#[inline(never)] fn r_{name}(a: u64, b: u64, c: u64, m: &mut u64, s: &[u64; 4], k: &Two, o: &mut [u64; 3]) {{ o[0] = {name}(a, b, c, m, s, k, 5); let mut h = 0; for i in 0..c & 3 {{ h ^= {name}(a ^ i, b, c, m, s, k, i).rotate_left(i as u32 * 9); }} o[1] = h; o[2] = *m; }}')
            calls.append(f'        r_{name}(a, b, c, &mut m, &s, &k, &mut o); println!("{name} {{a}} {{o:?}}");')
        body = '\n'.join(calls)
        open(f'{folder}/arm_{n // PER}.rs', 'w').write('\n'.join(out) + f'''
    fn main() {{
        for (a, b, c) in [(1u64, 5u64, 11u64), (5, 5, 14), (9, 4, 7), (0, 0, 0)] {{
            let (mut m, s, k, mut o) = (100, [21, 22, 23, 24], Two {{ p: 31, q: 32 }}, [0; 3]);
            std::hint::black_box((&k.q, &s));
    {body}
        }}
    }}
    ''')


def lines(command, source, out):
    made = subprocess.run([*command, "--edition", "2021", source, "-o", out], capture_output=True, text=True)
    if made.returncode:
        return [f"does not compile: {made.stderr[:300]}"]
    return subprocess.run([out], capture_output=True, text=True, timeout=60).stdout.splitlines()


def main():
    compiler = os.path.abspath(sys.argv[1])
    bad = 0
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(6) as pool:
        write(folder)
        files = sorted(f for f in os.listdir(folder) if f.endswith(".rs"))
        right = {f: pool.submit(lines, ["rustc", "-O", "-Awarnings"], f"{folder}/{f}", f"{folder}/{f}.r") for f in files}
        found = {(f, w): pool.submit(lines, [compiler, "-O", *(["-C", f"opt=-{w}"] if w else [])], f"{folder}/{f}", f"{folder}/{f}.{w}") for w in WITHOUT for f in files}
        for (f, without), answer in found.items():
            a, b = answer.result(), right[f].result()
            wrong = [f"{x} instead of {y}" for x, y in zip(a, b) if x != y] or ([f"{len(a)} lines instead of {len(b)}: {a[:1]}"] if len(a) != len(b) else [])
            bad += len(wrong)
            if wrong:
                print(f"{f} without `{without}`: {len(wrong)} wrong, the first: {wrong[0]}")
    print("arms.py:", f"{bad} wrong" if bad else "ok")
    sys.exit(bad != 0)


if __name__ == "__main__":
    main()
