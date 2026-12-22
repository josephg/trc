"""Puts tools/upstream_shim.rs in front of a test, for upstream.py --shim. Lines keep their numbers. Attributes that change nothing for a program that is right are blanked,
`std::` and `core::` become `crate::std::`, modules import the prelude."""
import os, re
import upstream_features as uf
DROP = set('feature inline cold must_use track_caller non_exhaustive automatically_derived deprecated optimize coverage crate_type crate_name crate_id recursion_limit type_length_limit rustfmt clippy miri diagnostic expect stable unstable windows_subsystem rustc_on_unimplemented macro_escape'.split())
TEXT = None
def apply(src):
    global TEXT
    if TEXT is None: TEXT = ' '.join(re.sub(r'(?<!:)//.*', '', l).strip() for l in open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'upstream_shim.rs')))
    toks = list(uf.tokens(src)); w = [t[1] for t in toks]
    # A test with its own core gets nothing but fewer attributes: derust has no core that could be in the way.
    bare = bool(re.search(r'\bno_core\b', src))
    if not bare and re.search(r'\bmod (std|core)\b|\bno_std\b|no_implicit_prelude', src): return None
    edits, inner, busy = [], 0, set()   # (start, end, text)
    end = lambda i: toks[i][2] + len(w[i])
    for a, b in uf.attributes(toks):
        n = w[a + 2 + (w[a + 1] == '!')]; busy.update(range(a, b))
        if w[a + 1] == '!' and not any(x in w[:a] for x in (';', '}')) and toks[a][2] >= inner: inner = end(b - 1)
        if n in DROP or bare and n in ('no_core', 'no_std', 'lang', 'rustc_builtin_macro', 'rustc_const_stable', 'rustc_paren_sugar'): edits.append((toks[a][2], end(b - 1), None))
        elif n == 'derive':
            keep = [x for x in ('Clone', 'Copy') if x in w[a:b]]
            edits.append((toks[a][2], end(b - 1), f'#[derive({", ".join(keep)})]' if keep else None))
    own = {w[i + 1] for i in range(len(w) - 1) if w[i] in ('struct', 'enum', 'trait', 'type', 'union')}
    for i in range(len(w)):
        if i in busy or bare: continue
        nx = w[i + 1] if i + 1 < len(w) else ''
        if w[i] in ('std', 'core') and nx == '::' and (i == 0 or w[i - 1] != '::' or i == 1 or toks[i - 2][0] != 'id') and not (w[i] == 'core' and w[i + 2:i + 5] == ['mem', '::', 'size_of']):
            s = toks[i - 1][2] if i and w[i - 1] == '::' else toks[i][2]
            edits.append((s, end(i), 'crate::std'))
        elif w[i] == 'extern' and nx == 'crate' and w[i + 2] in ('std', 'core', 'alloc') and w[i + 3] == ';': edits.append((toks[i][2], end(i + 3), None))
        elif w[i] == 'mod' and w[i + 2:i + 3] == ['{']: edits.append((end(i + 2), end(i + 2), 'use crate::std::prelude::*; '))
    # Inner documentation must stay in front.
    while m := re.match(r'(?:\s|//(?![/!]).*|/\*(?![*!])[\s\S]*?\*/)*(?://!.*|/\*![\s\S]*?\*/)', src[inner:]): inner += m.end()
    if inner and src[inner:inner + 1] == '\n': inner += 1 # not into a comment
    if not bare: edits.append((inner, inner, ' ' + TEXT + ' use std::prelude::*; '))
    out, at = [], 0
    for s, e, t in sorted(edits, key=lambda x: (x[0], x[1])):
        if s < at: continue
        out += [src[at:s], re.sub(r'[^\n]', ' ', src[s:e]) if t is None else t]; at = e
    # An import in a module must come after its inner attributes.
    return re.sub(r'(use crate::std::prelude::\*; )((?:\s|//[^\n]*\n)*(?:#!\[[^\]]*\](?:\s|//[^\n]*\n)*)+)', r'\2\1', ''.join(out) + src[at:])
