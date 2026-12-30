#!/usr/bin/env python3
"""crates.py DIR [--bless] [-j JOBS] [--target T [--hash]] COMPILER [cases..] : programs of several crates. DIR is tests/crates or tests/crates_err.

A case is one file with all sources: `//@ a.rs: b c=d` starts crate `a`, which uses `b` and, as `c`, `d`; more options for the compiler may follow after `;`. `//@ a/lib.rs:` does the same; `//@ a/x.rs` starts a file that
is not a crate of its own. The last crate is main.rs.
`//@ env`: `NAME=VALUE` per line, for the crates after it; `//@ gone`: files that are no longer there for those after it. The part `//@ expected` is what rustc's program prints; --bless writes it; for rustc only.
`io` is there if a crate asks for it: `io::n(i64)` prints a number, `io::s(&str)` text.
derust makes each program twice, with -j 1 and with -j 8, which must be the same; the libraries as well in both ways.
In DIR_err the last crate that has `//~` in it must be rejected in that line (`//~file`: anywhere in that file), those before it accepted. Its first line is `// E0603: why`, or
`// -: why` if rustc has no code for it; for rustc the code is compared. --hash: the programs are not run, and one hash over all of them is printed, which must not depend on the host. Several marks: any of these lines. `//~+` is a place that counts for a later crate.
With REMOTE=HOST in the environment the programs run there (tests/remote.sh)."""
import hashlib, os, re, resource, shlex, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../tools'))
import rustversion  # rustc of the version that we follow
os.environ['RUSTC_BOOTSTRAP'] = '1'  # for features and `-Z`
os.environ.setdefault('DERUST_STRICT', '1')  # a crash that is caught is a crash
os.environ.setdefault('DERUST_BORROWCK', 'no')  # tests/borrowck.py has the tests of the borrow checker
os.environ['RUSTUP_AUTO_INSTALL'] = '0' # some crates have a rust-toolchain.toml: rustup would download what it names
IO = """extern "C" { fn putchar(c: i32) -> i32; }
pub fn s(t: &str) { let mut i = 0; while i < t.len() { unsafe { putchar(t.as_bytes()[i] as i32); } i += 1; } }
fn d(x: u64) { if x >= 10 { d(x / 10); } unsafe { putchar(48 + (x % 10) as i32); } }
pub fn n(x: i64) { if x < 0 { s("-"); } d(if x < 0 { x.wrapping_neg() as u64 } else { x as u64 }); s("\\n"); }
"""
def parts_of(text):
    """The parts of a case: [(name, what follows its colon or None, text)]"""
    parts = [(m[1].strip(), m[2], m[3]) for m in re.finditer(r'(?ms)^//@ ([^\n:]*)(:[^\n]*)?\n(.*?)(?=^//@ |\Z)', text)]
    if any(re.search(r'\bio\b', p[1] or '') for p in parts) and all(p[0] != 'io.rs' for p in parts): parts.insert(0, ('io.rs', None, IO))
    return parts
def is_crate(f, deps): return f not in ('expected', 'env', 'gone') and (deps is not None or '/' not in f)
def call_of(f, deps):
    """How a crate is compiled: its name, [(name it uses, crate)], more options, and those for the output."""
    n = f[:-7] if f.endswith('/lib.rs') else f[:-3]; deps, _, more = (deps or ':')[1:].partition(';')
    needs = [(u, c or u) for u, _, c in (x.partition('=') for x in deps.split())]
    return n, needs, shlex.split(more), ['-o', 'main'] if f == 'main.rs' else ['--crate-type', 'lib', '-o', f'lib{n}.rlib']
def main():
    resource.setrlimit(resource.RLIMIT_CPU, (20, resource.getrlimit(resource.RLIMIT_CPU)[1]))
    a, target, jobs, bless = sys.argv[1:], [], 4, False
    if '--bless' in a: bless = True; a.remove('--bless')
    hashes = {} if '--hash' in a else None
    if hashes is not None: a.remove('--hash')
    if '--target' in a: i = a.index('--target'); target = a[i:i + 2]; del a[i:i + 2]
    if '-j' in a: i = a.index('-j'); jobs = int(a[i + 1]); del a[i:i + 2]
    D, cc, cases = a[0].rstrip('/'), a[1], a[2:] or sorted(f for f in os.listdir(a[0]) if f.endswith('.rs'))
    remote, wants = os.environ.get('REMOTE'), {}
    rustc, err, wasm = os.path.basename(cc) == 'rustc', D.endswith('_err'), bool(target) and 'wasm' in target[1]
    if not rustc: cc = os.path.abspath(cc)
    def run(cmd, d, env=None):
        try: r = subprocess.run(cmd, cwd=d, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=60 if rustc else 20, env=env)
        except subprocess.TimeoutExpired: return 'hangs', '', ''
        return r.returncode, r.stdout.decode('utf8', 'replace'), r.stderr.decode('utf8', 'replace')
    def one(name):
        text = open(f'{D}/{name}').read(); parts = parts_of(text)
        want = next((p[2] for p in parts if p[0] == 'expected'), None)
        crates, programs = [], []
        for mode in ['0'] if rustc else ['1', '8']:
            d = f'{T}/{name}{mode}'; os.mkdir(d)
            for f, _, t in parts:
                if f not in ('expected', 'env', 'gone'): os.makedirs(os.path.dirname(f'{d}/{f}'), exist_ok=True); open(f'{d}/{f}', 'w').write(t)
            opts = ['--edition', '2021', '-A', 'warnings', '-C', 'debug-assertions=on', '-L', '.'] if rustc else ['-j', mode]
            made, env = {}, dict(os.environ)
            for f, deps, t in parts:
                if f == 'env': env.update(x.split('=', 1) for x in t.splitlines()); continue
                if f == 'gone':
                    for x in t.split(): os.remove(f'{d}/{x}')
                    continue
                if not is_crate(f, deps): continue
                n, needs, more, out = call_of(f, deps); bin = f == 'main.rs'
                ex = [w for u, c in needs for w in ('--extern', f'{u}=lib{c}.rlib')]
                r, _, e = run([cc, f] + (opts[2:] if rustc and '--edition' in more else opts) + target + ex + more + out, d, env)
                marks = [(p[0], i + 1) for p in parts for i, l in enumerate(p[2].splitlines()) if '//~' in l and (p[0] == f or p[0].startswith(n + '/') or bin)] if err and re.search(r'//~(?!\+)', ''.join(p[2] for p in parts if p[0] == f or p[0].startswith(n + '/'))) else []
                what = f'{f}{"" if rustc else ", -j " + mode}'
                if not marks:
                    if r: return f'{what}: {r} {e[:400]}'
                    continue
                if r != 1: return f'{what}: accepted' if r == 0 else f'{what}: {r} {e[:200]}'
                if not re.search(r'error', e) or 'panicked' in e: return f'{what}: {e[:200]}'
                if os.path.exists(f'{d}/{"main" if bin else f"lib{n}.rlib"}'): return f'{what}: there is an output file'
                code = re.match(r'(?m)^// (E\d+|-)', text)
                if rustc:
                    if code and code[1] != '-' and code[1] not in e: return f'{what}: not {code[1]}: {e[:300]}'
                    if code and code[1] == '-' and re.search(r'error\[E', e): return f'{what}: has a code: {e[:200]}'
                if '//~file' not in text:
                    at = re.search(r'--> ([^\s:]+):(\d+):', e)
                    if not at or not any(at[1].endswith(m[0]) and int(at[2]) == m[1] for m in marks): return f'{what}: at {at and at[0]}, not {marks}: {e[:200]}'
                break
            else:
                if err: return 'nothing is marked'
                if hashes is not None: programs.append(open(f'{d}/main', 'rb').read()); hashes[name] = hashlib.sha256(programs[0]).hexdigest(); continue
                if remote:
                    programs.append(open(f'{d}/main', 'rb').read()); wants[name] = want
                    if mode == '1': os.link(f'{d}/main', f'{T}/bin/{name}')
                    continue
                r, o, e = run((['wasmtime', 'run'] if wasm else []) + ['./main'], d)
                if r: return f'the program ends with {r}: {e[:200]}'
                if bless: open(f'{D}/{name}', 'w').write(re.sub(r'(?ms)^//@ expected\n.*', '', text) + '//@ expected\n' + o); continue
                if o != want: return f'prints {o[:200]!r}, not {(want or "")[:200]!r}'
                programs.append(open(f'{d}/main', 'rb').read())
        if len(programs) == 2 and programs[0] != programs[1]: return '-j changes the program'
    with tempfile.TemporaryDirectory() as T:
        os.mkdir(f'{T}/bin')
        with ThreadPoolExecutor(jobs) as ex: res = list(zip(cases, ex.map(one, cases)))
        if wants:
            subprocess.run([os.path.dirname(os.path.abspath(__file__)) + '/remote.sh', remote, f'{T}/bin', f'{T}/out'], check=True)
            def got(c): o = open(f'{T}/out/{c}', encoding='utf8', errors='replace').read(); return None if o == (wants[c] or '') + 'exit 0\n' else f'prints {o[:200]!r}, not {(wants[c] or "")[:200]!r}'
            res = [(c, b or c in wants and got(c)) for c, b in res]
    bad = [(c, b) for c, b in res if b]
    for c, b in bad: print('BAD', c, b.replace('\n', ' '))
    if hashes is not None: print('hash', D, target[1], hashlib.sha256(repr(sorted(hashes.items())).encode()).hexdigest()[:16])
    print(f'{D}{" for " + target[1] if target else ""}: {len(cases) - len(bad)} of {len(cases)} ok'); sys.exit(bool(bad))
if __name__ == '__main__': main()
