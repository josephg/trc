#!/usr/bin/env python3
# mirpaths.py OUT : how operators, indexing, `for`, `?`, derefs and tiny calls of real crates are resolved, from rustc's MIR (generic, before
# optimisation). Calls rustc on crates that need neither a build script nor a proc macro, so nothing of them is run.
import os, re, subprocess, sys, glob, collections, concurrent.futures as cf
OUT = sys.argv[1] if __name__ == '__main__' else ''
if OUT: os.makedirs(OUT, exist_ok=True)
REG = glob.glob(os.path.expanduser('~/.cargo/registry/src/*/'))[0]
# crate: (dependencies, features)
C = {
 'equivalent': ([], []), 'smallvec': ([], []), 'memchr': ([], ['std', 'alloc']), 'bitflags': ([], []), 'fixedbitset': ([], ['std']), 'str_indices': ([], []), 'itoa': ([], []), 'semver': ([], ['std']),
 'fnv': ([], ['std']), 'log': ([], ['std']), 'foldhash': ([], ['std']), 'hashbrown': (['equivalent', 'foldhash'], ['default-hasher', 'inline-more']), 'indexmap': (['equivalent', 'hashbrown'], ['std']), 'regex-syntax': ([], ['std', 'unicode']),
 'regex-automata': (['regex-syntax', 'memchr'], ['std', 'alloc', 'syntax', 'meta', 'nfa', 'dfa', 'hybrid', 'nfa-thompson', 'nfa-pikevm', 'nfa-backtrack', 'dfa-build', 'dfa-search', 'dfa-onepass', 'unicode', 'perf-literal-substring', 'perf-inline']),
 'petgraph': (['fixedbitset', 'indexmap', 'hashbrown'], ['std', 'graphmap', 'stable_graph', 'matrix_graph']), 'ruzstd': ([], ['std']), 'ropey': (['smallvec', 'str_indices'], []),
 'aho-corasick': (['memchr'], ['std', 'perf-literal']), 'gimli': (['indexmap', 'fnv', 'hashbrown'], ['read-core', 'read', 'std', 'write', 'read-all']), 'wasmparser': (['bitflags', 'hashbrown', 'indexmap', 'semver'], ['std', 'validate', 'features', 'component-model', 'simd']),
 'sqlparser': (['log'], ['std']), 'winnow': (['memchr'], ['std', 'alloc', 'parser', 'binary', 'ascii']),
}
def src(c):
    l = [d for d in glob.glob(REG + c + '-[0-9]*') if re.fullmatch(re.escape(c) + r'-\d+\.\d+\.\d+(\+.*)?', os.path.basename(d))]
    l = [d for d in l if not os.path.exists(d + '/build.rs')]
    return max(l, key=lambda d: [int(x) for x in re.findall(r'\d+', os.path.basename(d)[len(c):])[:3]])
def build(c):
    d = src(c); toml = open(d + '/Cargo.toml').read()
    ed = re.search(r'^edition\s*=\s*"(\d+)"', toml, re.M); n = c.replace('-', '_')
    m = re.search(r'\[lib\][^\[]*?path\s*=\s*"([^"]+)"', toml, re.S)
    cmd = ['rustc', '--crate-type=rlib', '--crate-name', n, '--edition', ed.group(1) if ed else '2015', d + '/' + (m.group(1) if m else 'src/lib.rs'), '--emit=metadata,mir', '--out-dir', OUT, '-L', OUT, '--cap-lints=allow', '-Zmir-opt-level=0', '-Coverflow-checks=on']
    for f in C[c][1]: cmd += ['--cfg', f'feature="{f}"']
    for x in C[c][0]: x = x.replace('-', '_'); cmd += ['--extern', f'{x}={OUT}/lib{x}.rmeta']
    env = {k: v for k, v in os.environ.items()}; env['RUSTC_BOOTSTRAP'] = '1'; env['CARGO_PKG_VERSION'] = '0.0.0'
    try: r = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired: return c, 'timeout'
    return c, '' if r.returncode == 0 else '\n'.join(re.findall(r'^error.*', r.stderr, re.M)[:4])
if __name__ == '__main__':
    done, bad = set(), set()
    with cf.ThreadPoolExecutor(5) as ex:
        run = {}
        while len(done) + len(bad) < len(C):
            for c in C:
                if c in done or c in bad or c in run.values(): continue
                if any(x in bad for x in C[c][0]): bad.add(c); continue
                if all(x in done for x in C[c][0]): run[ex.submit(build, c)] = c
            if not run: continue
            f = next(cf.as_completed(run)); c = run.pop(f); e = f.result()[1]
            (bad if e else done).add(c)
            print(c, os.path.basename(src(c)), 'FAILED ' + e if e else 'ok', flush=True)
