#!/usr/bin/env python3
"""procmac.py COMPILER [cases..] : proc macros. Each case in tests/procmac is one file: `//@ m.rs` is a crate of macros as one writes them for rustc, other parts are crates that may use it
(`//@ a.rs: b`: that crate uses `b`; the last one is main.rs), `//@ mod x.rs` a file of a module, `//@ env` as in crates.py, `//@ test`: main.rs is compiled with `--test`. The macros are compiled by rustc, twice: as they are, and with our `proc_macro` (core/src/lib/proc_macro.rs) as a program of their own,
which derust runs. The program made with rustc and those of derust with -j 1 and -j 8 must print the same, and the latter two be the same. Once more with what rustc made of the macros, which tools/macrohost.rs loads, and with macros that derust compiled with the real std and `proc_macro`.
A case with `//~ TEXT` in a line must be rejected there with that text in the message, by derust; the first line may say `// ours only` if rustc is not to be asked. A part that begins with `// edition: 2024` is of that one, all others of 2021. Without cases, also: a child whose compiler is killed ends."""
import os, re, resource, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../tools'))
import rustversion  # rustc of the version that we follow
os.environ['RUSTC_BOOTSTRAP'] = '1'  # for features and `-Z`
resource.setrlimit(resource.RLIMIT_CPU, (20, resource.getrlimit(resource.RLIMIT_CPU)[1]))
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
D, cc = f'{ROOT}/tests/procmac', os.path.abspath(sys.argv[1])
REAL = ['--std', 'real']
cases = sys.argv[2:] or sorted(f for f in os.listdir(D) if f.endswith('.rs'))
SO = "dylib" if sys.platform == "darwin" else "so"
PLAIN = ['rustc', '-A', 'warnings', '-C', 'debug-assertions=on']
RUSTC = PLAIN + ['--edition', '2021']
def run(cmd, d, env=None):
    try: r = subprocess.run(cmd, cwd=d, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=60, env=env)
    except subprocess.TimeoutExpired: return 'hangs', '', ''
    return r.returncode, r.stdout.decode('utf8', 'replace'), r.stderr.decode('utf8', 'replace')
def program(t):
    """The source of a crate of macros as a program with our `proc_macro`."""
    l = []
    def one(m):
        a, f = m[1], m[3]
        if a.startswith('_derive'):
            n = re.match(r'_derive\(\s*(\w+)\s*(?:,\s*attributes\(([^)]*)\))?\s*\)', a)
            l.append(f'derive "{n[1]}" [{" ".join(chr(34) + h.strip() + chr(34) for h in (n[2] or "").split(",") if h.strip())}] = {f};')
        else: l.append(f'{"attribute" if a.startswith("_attribute") else "bang"} "{f}" = {f};')
        return m[2] + f
    t = re.sub(r'#\[proc_macro((?:_derive\((?:[^()]|\([^()]*\))*\)|_attribute)?)\]((?:\s|//[^\n]*\n|#\[(?!proc_macro)[^\]]*\])*pub fn )(\w+)', one, t)
    return f'{t}\nproc_macro::program! {{ {" ".join(l)} }}\n'
def build(name, t, d, macro):
    """Compiles the crate of macros `name` both ways."""
    if macro != 'program':
        open(f'{d}/{name}.rs', 'w').write(t)
        r = run(RUSTC + ['--crate-type', 'proc-macro', '--crate-name', name, f'{name}.rs', '-o', f'lib{name}.{SO}'], d)
        if r[0]: return r[2]
    if macro != 'rustc':
        open(f'{d}/{name}_p.rs', 'w').write(program(t))
        r = run(RUSTC + ['--crate-name', name, '--extern', f'proc_macro={T}/libproc_macro.rlib', f'{name}_p.rs', '-o', f'{name}.mac'], d)
        if r[0]: return r[2]
def one(name):
    text = open(os.path.join(D, name)).read()
    name = os.path.basename(name)
    # `real`: macros made by macros, which `program` does not see.
    real = text.startswith('// only as a crate of macros')
    ours, parts = text.startswith('// ours only'), [(m[1].strip(), (m[2] or ':')[1:].split(), m[3]) for m in re.finditer(r'(?ms)^//@ ([^\n:]*)(:[^\n]*)?\n(.*?)(?=^//@ |\Z)', text)]
    d = f'{T}/{name}'; os.mkdir(d)
    env, macs = dict(os.environ), [p for p in parts if 'proc_macro' in p[2] and p[0] != 'main.rs' and not p[0].startswith('mod ')]
    for f, _, t in parts:
        if f == 'env': env.update(x.split('=', 1) for x in t.splitlines())
    for f, _, t in parts:
        if f.startswith('mod '): open(f'{d}/{f[4:]}', 'w').write(t)
    test = any(p[0] == 'test' for p in parts)
    parts = [p for p in parts if not p[0].startswith('mod ') and p[0] != 'test']
    for f, _, t in macs:
        e = build(f[:-3], t, d, 'program' if ours else 'rustc' if real else 'both')
        if e: return f'{name}: {f}: {e[:600]}'
        if not ours:
            for end, more in ('real', ['-j', '1']), ('real8', ['-j', '8']), ('opt', ['-O']):
                r = run([cc, *REAL, *more, '--edition', '2021', '--crate-type', 'proc-macro', f'{f}', '-o', f'{f[:-3]}.{end}'], d)
                if r[0]: return f'{name}: {f} with the real std {more}: {r[2][:600]}'
            if open(f'{d}/{f[:-3]}.real', 'rb').read() != open(f'{d}/{f[:-3]}.real8', 'rb').read(): return f'{name}: {f}: -j 1 and -j 8 differ'
    outs = []
    for mode in (['0'] if not ours else []) + (['1', '8'] if not real else []) + (['4h', '4r', '4o'] if not ours else []):
        rustc = mode == '0'
        for f, deps, t in parts:
            if f == 'env' or any(f == m[0] for m in macs): continue
            n = f[:-3]; open(f'{d}/{f}', 'w').write(t)
            ex = []
            for x in deps:
                u, _, c = x.partition('='); c = c or u; mac = any(c + '.rs' == m[0] for m in macs)
                ex += ['--extern', f'{u}=' + (f'lib{c}.{SO}' if mac and mode in '04h' else f'{c}.real' if mac and mode == '4r' else f'{c}.opt' if mac and mode == '4o' else f'{c}.mac' if mac else f'lib{c}{mode}.rlib')]
            edition = ['--edition', '2024' if t.startswith('// edition: 2024') else '2021']
            r, o, e = run((PLAIN if rustc else [cc, '-j', mode[0]] + REAL * (mode in ('4r', '4o'))) + edition + [f] + ex + ['--crate-name', n] + (['-L', '.', '-o', 'main' + mode] + ['--test'] * test if f == 'main.rs' else ['--crate-type', 'lib', '-o', f'lib{n}{mode}.rlib']), d, env)
            want = [(i + 1, l.split('//~', 1)[1].strip()) for i, l in enumerate(t.splitlines()) if '//~' in l]
            if want:
                if r == 0: return f'{name}, -j {mode}: {f} accepted'
                said = re.sub('//~.*', '', e)  # the message shows the line, with what is wanted
                if not rustc and not any(f'{f}:{i}:' in e and x in said for i, x in want): return f'{name}, -j {mode}: another error: {e[:600]}'
                if not rustc and r != 1: return f'{name}, -j {mode}: ended with {r}'
                break
            if r: return f'{name}, -j {mode}: {f}: {r} {e[:600]}'
        else:
            r, o, e = run([f'./main{mode}'] + ['--test-threads=1', '--show-output'] * test, d)
            if test: o = re.sub(r'(?m); finished in .*|^thread .*', '', o)
            if r: return f'{name}, -j {mode}: the program ends with {r} {e[:300]}'
            outs.append(o)
    if any(o != outs[0] for o in outs): return f'{name}: prints\n{outs[0][:800]}\n-- not --\n{next(o for o in outs if o != outs[0])[:800]}'
    if outs and not real and open(f'{d}/main1', 'rb').read() != open(f'{d}/main8', 'rb').read(): return f'{name}: -j 1 and -j 8 differ'
def orphan():
    """If the compiler is killed, a macro that hangs must be gone soon, long before its time is over."""
    d = f'{T}/orphan'; os.mkdir(d)
    e = build('m', 'extern crate proc_macro;\nuse proc_macro::*;\n#[proc_macro]\npub fn hang(_: TokenStream) -> TokenStream { std::fs::write("pid.new", std::process::id().to_string()).unwrap(); std::fs::rename("pid.new", "pid").unwrap(); loop { std::hint::spin_loop() } }\n', d, 'both')
    if e: return f'orphan: {e[:600]}'
    open(f'{d}/main.rs', 'w').write('fn main() { m::hang!(); }\n')
    for f in 'm.mac', f'libm.{SO}':
        if os.path.exists(f'{d}/pid'): os.unlink(f'{d}/pid')
        c = subprocess.Popen([cc, 'main.rs', '--extern', f'm={f}', '-o', 'main'], cwd=d, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        end = time.monotonic() + 15
        while not os.path.exists(f'{d}/pid') and time.monotonic() < end: time.sleep(0.05)
        c.kill(); c.wait()
        if not os.path.exists(f'{d}/pid'): return f'orphan: {f} was not started'
        pid, end = int(open(f'{d}/pid').read()), time.monotonic() + 8
        while time.monotonic() < end:
            try: os.kill(pid, 0)
            except ProcessLookupError: break
            time.sleep(0.05)
        else: os.kill(pid, 9); return f'orphan: the child of {f} outlives its compiler'
if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='procmac') as T:
        # Its interface is not stable, but it is for tests alone and refuses files of another rustc.
        r = run(RUSTC + ['-O', f'{ROOT}/tools/macrohost.rs', '-o', 'macrohost'], T, dict(os.environ, RUSTC_BOOTSTRAP='1', HOST_RUSTC=run(['rustc', '-V'], T)[1].strip()))
        if r[0]: sys.exit(r[2])
        os.environ['DERUST_MACRO_HOST'] = f'{T}/macrohost'
        r = run(RUSTC + ['-O', '--crate-type', 'rlib', '--crate-name', 'proc_macro', f'{ROOT}/core/src/lib/proc_macro.rs', '-o', 'libproc_macro.rlib'], T)
        if r[0]: sys.exit(r[2])
        with ThreadPoolExecutor(3) as p: bad = [x for x in p.map(one, cases) if x]
        n = len(cases)
        if len(sys.argv) < 3: bad += filter(None, [orphan()]); n += 1
    for b in bad: print('BAD', b)
    print(f'tests/procmac: {n - len(bad)} of {n} ok')
    sys.exit(bool(bad))
