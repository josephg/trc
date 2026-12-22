#!/usr/bin/env python3
"""numbers.py REGISTRY|FILES.rs : floats, 128-bit integers and methods of numbers per 1000 code lines in the corpus of SPEC 13.1.

REGISTRY is a directory with unpacked crates (~/.cargo/registry/src/*). Counted by text, without comments, strings and tests: run with python3 -I."""
import os, re, sys

CRATES = '''regex-automata regex-syntax syn hashbrown indexmap petgraph serde_json clap_builder cranelift-codegen regalloc2 wasmparser wasmi wast datafusion-physical-plan
 datafusion-optimizer polars-core sqlparser parquet tokio hyper h2 rustls quinn-proto reqwest oxc_parser oxc_transformer oxc_semantic toml_edit jiff gimli goblin ruzstd ropey sysinfo
 tower-http pulley-interpreter'''.split()
M = lambda s: r'\.(?:%s)(?:::<[^>]*>)?\(' % s.replace(' ', '|')
KINDS = [
    ('float type', r'\bf(?:32|64)\b'), ('.. in fields, parameters, lets', r':\s*&?(?:mut )?f(?:32|64)\b'), ('.. in `as`', r'\bas f(?:32|64)\b'), ('.. in paths', r'\bf(?:32|64)::'),
    ('float literal', r'(?<![\w.])\d[\d_]*(?:\.\d[\d_]*(?:[eE][+-]?\d+)?|[eE][+-]?\d+)(?:_?f(?:32|64))?|(?<![\w.])\d[\d_]*f(?:32|64)\b'),
    ('128-bit type', r'\b[iu]128\b'), ('.. in `as`', r'\bas [iu]128\b'),
    ('wrapping_*', M(r'wrapping_\w+')), ('checked_*', M(r'checked_\w+')), ('saturating_*', M(r'saturating_\w+')), ('overflowing_*', M(r'overflowing_\w+')),
    ('zeros, ones, rotate, swap', M('leading_zeros trailing_zeros count_ones count_zeros leading_ones trailing_ones rotate_left rotate_right swap_bytes reverse_bits')),
    ('from_/to_ bytes', r'\b(?:from|to)_[lbn]e_bytes\('), ('pow, abs, div_ceil ..', M('pow abs unsigned_abs abs_diff div_ceil next_multiple_of div_euclid rem_euclid is_power_of_two next_power_of_two ilog2 ilog10 signum')),
    ('to_bits, from_bits', r'\b(?:to|from)_bits\('), ('float methods', M('sqrt floor ceil trunc round fract powi powf mul_add is_nan is_finite is_infinite total_cmp ln exp sin cos')),
    ('atomic types', r'\bAtomic(?:Bool|Ptr|[IU]\w+)\b'), ('.. with an ordering', r'\b(?:Relaxed|Acquire|Release|AcqRel|SeqCst)\b')]

def clean(s):
    s = re.sub(r'//[^\n]*|/\*.*?\*/|b?r(#*)".*?"\1|b?"(?:\\.|[^"\\])*"' + r"|b?'(?:\\.[^']*|[^'\\])'", lambda m: '' if m[0][0] == '/' else '""', s, flags=re.S)
    return re.split(r'\n\s*#\[cfg\((?:all\()?test', s)[0]

def version(d): return [int(x) if x.isdigit() else -1 for x in re.split(r'[.+-]', d)]

def count(s): return len(re.findall(r'(?m)^[^\S\n]*\S', s)), [len(re.findall(p, s)) for _, p in KINDS]

if sys.argv[1].endswith('.rs'):
    rows = [count(clean(open(f).read())) for f in sys.argv[1:]]
    for i, (k, _) in enumerate(KINDS): print(f'{k:34}', *(f'{n[i] / l * 1000:7.2f}' for l, n in rows))
    sys.exit()
root = sys.argv[1]; dirs = os.listdir(root); rows = []
for c in CRATES:
    v = sorted((d for d in dirs if re.fullmatch(re.escape(c) + r'-\d+\.\d.*', d)), key=lambda d: version(d[len(c) + 1:]))
    if not v: print('missing', c, file=sys.stderr); continue
    lines, n = 0, [0] * len(KINDS)
    for r, _, fs in os.walk(os.path.join(root, v[-1], 'src')):
        if re.search(r'test|unicode_tables|benches|examples', r[len(root):]): continue
        for f in fs:
            if not f.endswith('.rs') or f.startswith('test'): continue
            s = open(os.path.join(r, f), encoding='utf8', errors='replace').read()
            if '@generated' in s[:500]: continue
            l, k = count(clean(s)); lines += l; n = [a + b for a, b in zip(n, k)]
    rows.append((c, lines, n))
total = sum(r[1] for r in rows)
print(f'{total} code lines, {len(rows)} crates; per 1000 lines, share of the largest crate, crates with any')
for i, (k, _) in enumerate(KINDS):
    x = [r[2][i] for r in rows]; big = max(range(len(x)), key=lambda j: x[j])
    print(f'{k:34} {sum(x) / total * 1000:7.2f}  {x[big] / max(sum(x), 1) * 100:3.0f}% {rows[big][0]:22} {sum(a > 0 for a in x):3}')
