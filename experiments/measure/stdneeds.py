#!/usr/bin/env python3
"""stdneeds.py LIBRARY [CRATE=FILE.d ..] : size of std's crates and what they ask of a compiler beyond stable Rust.
LIBRARY is .../rustlib/src/rust/library. FILE.d is what rustc writes with --emit=dep-info: only these files are read for the target.
`OUT=DIR` also writes each crate as one file without what derust's lexer rejects (raw and C strings, floats, r#x), to time it."""
import collections, glob, importlib.util, os, re, sys; sys.dont_write_bytecode = True
here = os.path.dirname(os.path.abspath(__file__)); sys.argv, argv = ['x'], sys.argv
spec = importlib.util.spec_from_file_location('bodies', here + '/bodies.py'); bodies = importlib.util.module_from_spec(spec); spec.loader.exec_module(bodies)
TOK = bodies.TOK; lib = argv[1]; crates = {}
for a in argv[2:]:
    c, f = a.split('=', 1); crates[c] = [p for p in open(f).readline().split(': ', 1)[1].split() if p.endswith('.rs')]
for c in ('core', 'alloc', 'std'): crates.setdefault(c, glob.glob(f'{lib}/{c}/src/**/*.rs', recursive=True))
LANG = [('attribute #[stable], #[unstable], #[rustc_const_..]', r'#!?\[(un)?stable\b|#\[rustc_const_'), ('other #[rustc_..] attributes', r'#\[rustc_(?!const_|intrinsic\b)'),
  ('lang items', r'#\[lang = '), ('intrinsics declared', r'#\[rustc_intrinsic\b'), ('calls of intrinsics by path', r'\bintrinsics::[a-z]\w*(::<[^;]*?>)?\('),
  ('const traits: `const impl`, `const trait`', r'\bconst (?:unsafe )?(?:impl|trait|auto)\b'), ('`[const]` bounds', r'\[const\]'), ('`const` closures', r'\bconst (?:move )?\|'), ('const_eval_select', r'\bconst_eval_select!?\s*\('),
  ('specialisation: `default fn`/type/impl', r'\bdefault (?:unsafe |const |async )*(?:fn|type|impl)\b'), ('#[rustc_specialization_trait] and the like', r'#\[rustc_(?:unsafe_)?specialization'), ('auto traits', r'\bauto trait\b'), ('negative impls', r'\bimpl\b[^{;()]*?\s!\w+[^{;]*? for '), ('#[marker], #[fundamental]', r'#\[(?:marker|fundamental)\]'),
  ('`macro` items', r'\bmacro \w+\s*[({]'), ('built-in macros and derives', r'#\[rustc_builtin_macro'), ('macro_rules!', r'\bmacro_rules!'), ('macro metavariable expressions `${..}`', r'\$\{'),
  ('unsized coercion: CoerceUnsized, DispatchFromDyn, Unsize', r'\b(?:CoerceUnsized|DispatchFromDyn|Unsize)<'), ('ptr metadata (Pointee, from_raw_parts)', r'\bPointee\b|\bptr::(?:from_raw_parts|metadata)\b|<T as Pointee>'), ('dyn', r'\bdyn\b'), ('extern types', r'\bextern "C" \{\s*(?:#\[[^\]]*\]\s*)*(?:pub )?type\b'), ('#[may_dangle]', r'#\[may_dangle\]'),
  ('niches: pattern types, valid_range', r'pattern_type!|rustc_layout_scalar_valid_range|\bpat_const\b'), ('unions', r'\bunion \w+'), ('repr(transparent)', r'repr\(transparent'), ('repr(simd)', r'repr\([^)]*simd'),
  ('extern "rust-call", Fn sugar by hand', r'extern "rust-call"'), ('`impl Trait`', r'(?<!\w)impl (?:const )?\w[\w:]*(?:<[^;{]*?>)?(?=[,)\s]*(?:\)|,|\{|where|->))'), ('const generics', r'\bconst [A-Z]\w*: (?:usize|bool|u8|u32|\w+)[,>\s]'), ('GATs', r'\btype \w+<[^>]*>'), ('const fn', r'\bconst (?:unsafe )?(?:extern "[^"]*" )?fn\b'), ('?Sized', r'\?Sized'), ('try blocks', r'\btry \{'), ('let chains', r'&& let\b'), ('async, await, coroutines', r'\basync\b|\.await\b|\byield\b'), ('asm!', r'\basm!'), ('i128, u128', r'\b[iu]128\b'), ('f16, f128', r'\bf(?:16|128)\b'), ('f32, f64', r'\bf(?:32|64)\b'), ('cfg, cfg_attr, cfg_select!', r'\bcfg(?:_attr|_select)?!?\s*[({]'), ('thread_local', r'thread_local')]
rows = collections.defaultdict(dict); where = collections.defaultdict(collections.Counter); lang, intr = collections.Counter(), {}
print(f'{"crate":18}{"files":>6}{"MB":>7}{"lines":>9}{"code lines":>11}{"tokens":>10}{"in macro_rules":>15}{"in attributes":>14}{"in fns":>10}{"fns":>7}')
for c, fs in crates.items():
    t = collections.Counter()
    out = open(f'{os.environ["OUT"]}/{c}.rs', 'w') if os.environ.get('OUT') else None
    for p in fs:
        s = open(p, errors='replace').read(); code, toks, line = [], [], 1; lines = set()
        for m in TOK.finditer(s):
            x = m[0]
            if x[:2] in ('//', '/*'): code.append(' '); line += x.count('\n'); continue
            code.append(x)
            if not x.isspace(): toks.append(x); lines.add(line)
            line += x.count('\n')
        text = ''.join(code); t['files'] += 1; t['bytes'] += len(s); t['lines'] += s.count('\n'); t['code'] += len(lines); t['tokens'] += len(toks)
        # Tokens in macro definitions, attributes and fns: nested counts once, for the outermost.
        i = 0
        while i < len(toks):
            k = 'mac' if toks[i] == 'macro_rules' or (toks[i] == 'macro' and i + 2 < len(toks) and re.match(r'\w', toks[i+1]) and toks[i+2] in '({') else 'attr' if toks[i] == '#' and i + 1 < len(toks) and toks[i+1] in '[!' else 'fn' if toks[i] == 'fn' and i + 1 < len(toks) and toks[i+1] != '(' else None
            if not k: i += 1; continue
            j, d = i, 0
            while j < len(toks):
                if toks[j] in ('(', '[', '{'): d += 1
                elif toks[j] in (')', ']', '}'):
                    d -= 1
                    if d < 0 or d == 0 and (toks[j] == '}' and k != 'attr' or toks[j] == ']' and k == 'attr'): break
                elif toks[j] == ';' and d == 0: break
                j += 1
            t[k] += j + 1 - i; t['fns'] += k == 'fn'; i = j + 1
        m = re.search(r'/library/\w+/src/(.*)', p); mod = c + '::' + (m[1].split('/')[0].removesuffix('.rs') if m else '')
        for name, r in LANG:
            n = len(re.findall(r, text)); rows[name][c] = rows[name].get(c, 0) + n; where[name][mod] += n
        for x in re.findall(r'#\[lang = "([^"]+)"', text): lang[x] += 1
        for x in re.findall(r'#\[rustc_intrinsic\](?:\s*#\[[^\]]*\])*[^;{]*?\bfn (\w+)', text): intr.setdefault(x, 0)
        for x in re.findall(r'\bintrinsics::([a-z]\w*)', text): intr[x] = intr.get(x, 0) + 1
        if out:
            r = []
            for m in TOK.finditer(s):
                x = m[0]
                if re.match(r'b?c?r#*"|c"', x) and not re.match(r'r#\w', x): x = ('b' if x[0] == 'b' else '') + '"' + re.sub(r'[^\n -~]|["\\]', '_', x.split('"', 1)[1].rsplit('"', 1)[0]) + '"'
                elif re.match(r'\d[\w]*\.\d', x) or re.match(r'\d[\d_]*(?:[eE]\d|f\d)', x): x = '1'
                elif re.match(r"b?'\W", x) or '\\' in x and x[0] in "'": x = "'a'"
                r.append(x)
            out.write(re.sub(r'\br#(\w)', r'\1', ''.join(r)) + '\n')
    print(f'{c:18}{t["files"]:6}{t["bytes"]/1e6:7.2f}{t["lines"]:9}{t["code"]:11}{t["tokens"]:10}{t["mac"]:15}{t["attr"]:14}{t["fn"]:10}{t["fns"]:7}')
show = [c for c in ('core', 'alloc', 'std') if c in crates]
print(f'\n{"":62}' + ''.join(f'{c:>8}' for c in show) + '   most in')
for name, _ in LANG: print(f'{name:62}' + ''.join(f'{rows[name].get(c, 0):8}' for c in show) + '   ' + ', '.join(f'{k} {n}' for k, n in where[name].most_common(4) if n))
for c in show:
    s = open(f'{lib}/{c}/src/lib.rs').read()
    for h in ('Library', 'Language', 'Only'):
        m = re.search(rf'// {h} (?:library )?features.*?\n(.*?)// tidy-alphabetical-end', s, re.S | re.I)
        if m: f = re.findall(r'^#!\[feature\((\w+)', m[1], re.M); print(f'\n{c}, {h} features: {len(f)}: {" ".join(f)}')
print(f'\nlang items: {len(lang)}: {" ".join(sorted(lang))}')
print(f'\nintrinsics: {len(intr)} names; used by path most:', ', '.join(f'{k} {n}' for k, n in sorted(intr.items(), key=lambda x: -x[1])[:60]))
