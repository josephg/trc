#!/usr/bin/env python3
"""bodies.py FILE.dSYM.. : which functions a finished program holds, from its debug info, by crate and module.
Build the program and std without optimisation, so that nothing is inlined, and let the linker drop what is not reachable:
  RUSTC_BOOTSTRAP=1 cargo build --offline -Zbuild-std=std,panic_abort --target .. (opt-level 0, debug 1, panic abort), dsymutil PROGRAM
`instances` are functions in the program; `fns` the different ones in the source, by file and line, so what a macro makes for each
integer type is one; `lines` and `tokens` are those of these fns in the source, comments left out. Closures count with their fn.
`TOP=1` lists modules, `DIFF=1` compares every file with the first, `NEEDS=1` counts what the text of these fns uses."""
import collections, os, re, subprocess, sys
TOK = re.compile(r'''//[^\n]*|/\*.*?\*/|\s+|b?c?r(\#*)".*?"\1|b?c?"(?:\\.|[^"\\])*"|b?'(?:\\(?:u\{[^}]*\}|x..|.)|[^'\\])'|'\w+|[A-Za-z_]\w*|\d[\w]*(?:\.\d[\w]*)?|<<=|>>=|\.\.\.|\.\.=|&&|\|\||==|!=|<=|>=|\+=|-=|\*=|/=|%=|\^=|&=|\|=|<<|>>|->|=>|::|\.\.|.''', re.S)
files = {}
def tokens(path):
    """(line, text) of each token of a file, and where each line starts among them."""
    if path not in files:
        out, line, at = [], 1, {}
        try: s = open(path, errors='replace').read()
        except OSError: s = ''
        for m in TOK.finditer(s):
            t = m[0]
            if not (t[0].isspace() or t[:2] in ('//', '/*')): at.setdefault(line, len(out)); out.append((line, t))
            line += t.count('\n')
        files[path] = (out, at)
    return files[path]
def size(path, line):
    """Lines and tokens of the fn whose name stands at this line."""
    t, at = tokens(path); i = at.get(line)
    if i is None: return 0, 0
    d, j = 0, i
    while j < len(t):
        c = t[j][1]
        if c in '([{': d += 1
        elif c in ')]}':
            d -= 1
            if d < 0 or (d == 0 and c == '}'): break
        elif c == ';' and d == 0: break
        j += 1
    return len({l for l, _ in t[i:j+1]}), j + 1 - i
def text(path, line):
    n = size(path, line)[1]; t, at = tokens(path)
    return ' '.join(x for _, x in t[at[line]:at[line] + n]) if n else ''
NEEDS = [('`?`', r'\?(?! Sized)'), ('for over a value', r'\bfor .{1,60}? in (?![^{]*\.\.)'), ('intrinsic by path', r'\bintrinsics :: \w'), ('const_eval_select', r'const_eval_select'), ('assert_unsafe_precondition!', r'assert_unsafe_precondition'), ('`[const]` bounds', r'\[ const \]'), ('dyn', r'\bdyn\b'),
  ('`impl Trait`', r'[:>] (?:& (?:mut )?)?impl\b'), ('closures', r'\|[^|=]*\| '), ('macro calls', r'\b\w+ ! [({\[]'), ('const block', r'\bconst \{'), ('union', r'MaybeUninit'), ('floats', r'\bf(?:32|64)\b'), ('i128, u128', r'\b[iu]128\b'), ('atomics', r'\b(?:Atomic|atomic_)\w'), ('asm!', r'\basm !'), ('cfg', r'\bcfg'), ('slice patterns', r'(?:let|=>|,|\{) (?:Some \( )?\[ [^\]]*(?:\.\.|,)[^\]]*\] (?:=|\)|=>)'), ('let-else, let chains', r'\belse \{ (?:return|break|continue|panic|unreachable|unsafe)|&& let ')]
def place(p):
    m = re.search(r'/library/vendor/([a-z_0-9-]+?)-\d[^/]*/', p)
    if m: return m[1], ''
    m = re.search(r'/library/(core|alloc|std|[a-z_-]+)/(?:src/)?(.*)', p)
    return (m[1], m[2].split('/')[0].removesuffix('.rs')) if m else ('program', '')
def read(f):
    at, die, cur = {}, {}, None
    for l in subprocess.Popen(['dwarfdump', '--debug-info', f], stdout=subprocess.PIPE, text=True, errors='replace').stdout:
        m = re.match(r'(0x[0-9a-f]+): +DW_TAG_(\w+)', l)
        if m: cur = die[m[1]] = {'tag': m[2]} if m[2] in ('subprogram', 'inlined_subroutine') else None; at[m[1]] = cur; continue
        if cur is None: continue
        m = re.match(r' +DW_AT_(low_pc|decl_file|decl_line|linkage_name|name|specification|abstract_origin)\s+\((.*)\)', l)
        if m: cur[m[1]] = m[2].strip('"')
    inst, src = set(), set()
    for d in die.values():
        if not d or not (d['tag'] == 'inlined_subroutine' or 'low_pc' in d): continue
        e = dict(d)
        for k in ('specification', 'abstract_origin'):
            for _ in range(3):
                r = e.get(k, '').split(' ')[0]
                if r and at.get(r): x = at[r]; e = {**x, **{a: b for a, b in e.items() if a != k}, **({k: x[k]} if k in x else {})}
        if 'decl_file' not in e: continue
        key = (e['decl_file'], int(e['decl_line']))
        inst.add(e.get('linkage_name') or e.get('name')); n = e.get('name', '')
        if not n.startswith('{'): src.add(key)
        e['key'] = key; d['e'] = e
    return inst, src, [d['e'] for d in die.values() if d and 'e' in d]
base = None
for f in sys.argv[1:]:
    inst, src, all_ = read(f)
    by = collections.defaultdict(lambda: [set(), set()])
    for e in all_:
        by[place(e['key'][0])][0].add(e.get('linkage_name') or e.get('name'))
        if e['key'] in src: by[place(e['key'][0])][1].add(e['key'])
    if os.environ.get('DIFF') and base is not None: extra = src - base
    else: extra = src
    if base is None: base = src
    sz = {k: size(*k) for k in src}; tot = lambda s: (len(s), sum(sz[k][0] for k in s), sum(sz[k][1] for k in s))
    print(f'{f}: {len(inst)} instances; {"%d fns, %d lines, %d tokens" % tot(src)}' + (f'; not in the first: {"%d fns, %d lines, %d tokens" % tot(extra)}' if extra is not src else ''))
    crates = collections.defaultdict(lambda: [set(), set()])
    for (c, m), (a, b) in by.items(): crates[c][0].update(a); crates[c][1].update(b)
    for c, (a, b) in sorted(crates.items(), key=lambda x: -len(x[1][1])): print(f'  {c:16} instances {len(a):5}  fns {"%5d  lines %6d  tokens %7d" % tot(b)}')
    if os.environ.get('NEEDS'):
        t = [text(*k) for k in src]; print('  of these fns use: ' + ', '.join(f'{n} {sum(bool(re.search(r, x)) for x in t)}' for n, r in NEEDS))
        print('  intrinsics called by path: ' + ' '.join(sorted({m for x in t for m in re.findall(r'\bintrinsics :: (\w+)', x)})) + '; intrinsics among the fns: ' + str(sum('/intrinsics/' in k[0] for k in src)))
    if os.environ.get('TOP'):
        s = extra if os.environ.get('DIFF') else src; v = collections.Counter('::'.join(place(k[0])) for k in s)
        print('  modules:', ', '.join(f'{k} {n}' for k, n in v.most_common(40)))
