#!/usr/bin/env python3
"""infer.py: how often real code needs which kind of type inference, by syntax, per 1000 code lines, in the crates of mirpaths.py. Reads only."""
import re, glob, sys, collections, os
sys.path.insert(0, os.path.dirname(__file__))
from mirpaths import C, src
ID = r'[A-Za-z_]\w*'
P = {
 'collect: turbofish': r'\.collect::<', 'collect: let with type': r'let (?:mut )?\w+\s*:\s*[^=;]+=[^;{]*\.collect\(\)', 'collect()?': r'\.collect\(\)\s*\?', 'collect: all': r'\.collect(?:::<|\()',
 'sum/product: turbofish': r'\.(?:sum|product)::<', 'sum/product: all': r'\.(?:sum|product)(?:::<|\()',
 'into(): all': r'\.into\(\)', 'into() as argument or tail': r'\.into\(\)\s*[,)}\n]', 'x.into().method': r'\.into\(\)\s*\.(?!await)', 'parse: turbofish': r'\.parse::<', 'parse()': r'\.parse\(\)', 'T::from(..)': r'\b[A-Z]\w*(?:::<[^>]*>)?::from\(',
 'Default::default()': r'(?<![\w>])Default::default\(\)', 'let x = None': r'let (?:mut )?\w+ = None;', 'let x; (no type)': r'let (?:mut )?\w+;', 'let mut x = Vec::new() etc, no type': r'let (?:mut )?\w+ = (?:\w+::)*(?:Vec|HashMap|BTreeMap|HashSet|BTreeSet|VecDeque|String)::(?:new|with_capacity|default)\(', 'vec![]': r'= vec!\[\]',
 'closure, all': r'(?:[(,=]|=>|return|move)\s*\|[^|\n;]*\|', 'closure, typed parameter': r'(?:[(,=]|move)\s*\|[^|\n;]*:\s*[^|\n;]*\|', 'closure bound by let': r'let (?:mut )?\w+ = (?:move )?\|',
 'fold(': r'\.fold\(', 'fold(literal': r'\.fold\(\s*\(?\d', '.map(|': r'\.map\((?:move )?\|', '.map(path': r'\.map\((?!move|\|)[A-Za-z_]', '.map(Type::method': r'\.map\((?:\w+::)+[a-z]\w*\)', '.map(Ctor': r'\.map\((?:\w+::)*[A-Z]\w*\)', 'and_then/map_err/ok_or_else/unwrap_or_else(|': r'\.(?:and_then|map_err|ok_or_else|unwrap_or_else|or_else|map_or|map_or_else|filter|find|any|all|position|for_each|filter_map|flat_map)\([^|()]*\|',
 'sort_by/_by_key(|': r'\.(?:sort|max|min|binary_search|sort_unstable)_by(?:_key)?\(', 'cmp chain': r'\.cmp\(|\.partial_cmp\(',
 '[lit; n] or [lit, ..]': r'=\s*\[\d+(?:;|,)', 'literal.method(': r'(?<![\w.])\d+(?:_\d+)*\.[a-z]\w*\(', 'let n = literal (no suffix)': r'let (?:mut )?\w+ = \d+;', 'literal op path': r'[^\w.]\d+ (?:<<|\+|-|\*) \w',
 '?': r'\)\s*\?|\w\?', 'Ok(..?)': r'Ok\([^;\n]*\?\)', '?.method': r'\?\s*\.\w', 'Err(..)?': r'Err\([^;\n]*\)\?', 'return Err': r'return Err\(', 'closure with ? inside': r'\|[^|\n;]*\|\s*(?:\{[^{}]*\?[^{}]*\}|[^,{}\n]*\?)', 'Ok::<': r'\bOk::<',
 'index [a..b]': r'\w\[[^\]\n]*\.\.[^\]\n]*\]', 'impl Iterator in return': r'->\s*impl\s+(?:Iterator|DoubleEnded|IntoIterator)', 'impl Trait argument': r'[(,]\s*(?:mut )?\w+\s*:\s*&?(?:mut )?impl\b', 'dyn': r'\bdyn\b', 'as _': r'\bas _\b', ': _ or <_>': r'<_>|<_,|, _>', 'mem::take/replace': r'mem::(?:take|replace)\(', 'as_ref()/as_mut()/borrow()': r'\.(?:as_ref|as_mut|borrow|borrow_mut)\(\)', 'cloned()/copied()': r'\.(?:cloned|copied)\(\)', 'to_owned()': r'\.to_owned\(\)', 'extend(': r'\.extend\(', 'zip/enumerate/rev/chain/..': r'\.(?:zip|enumerate|rev|chain|skip|take|step_by|peekable|windows|chunks|chunks_exact|take_while|skip_while)\(',
}
def strip(s):
    s = re.sub(r'//[^\n]*|/\*.*?\*/', '', s, flags=re.S); s = re.sub(r'b?"(?:\\.|[^"\\])*"', '""', s, flags=re.S); return re.sub(r"b?'(?:\\.[^']*|[^'\\])'", "' '", s)
if __name__ == '__main__':
    n = collections.Counter(); crates = collections.defaultdict(set); lines = 0
    for c in C:
        for f in glob.glob(src(c) + '/src/**/*.rs', recursive=True):
            if re.search(r'/(tests?|benches)(/|\.rs)', f): continue
            s = strip(open(f, errors='replace').read()); i = s.find('#[cfg(test)]\nmod'); s = s if i < 0 else s[:i]
            lines += sum(1 for l in s.split('\n') if l.strip())
            for k, p in P.items():
                m = len(re.findall(p, s))
                if m: n[k] += m; crates[k].add(c)
    print(lines, 'code lines,', len(C), 'crates')
    for k in P: print(f'{k:44} {n[k]:6} {n[k] / lines * 1000:7.2f} per 1000 lines  {len(crates[k]):3} crates')
