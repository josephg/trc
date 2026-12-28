#!/usr/bin/env python3
"""fuzzall.py --cc COMPILER [-t SECONDS] [-j JOBS] [--dir DIR] [--run NAME] [--report] [--only WORD,..] [--commit C]
Every fuzzer in every mode for SECONDS, each always with seeds that were not used before (DIR/seeds.json; in a new DIR they begin at a number made of the time), the mode with the least time spent first, on wasm a tenth of it. All that is found is kept in
DIR/found. --run NAME: several calls add up to one table, which --report prints. Ends with 1 if something was found. By the queue, for 20 minutes:
    q fuzz --for 20m --build iter -- 'python3 tools/fuzzall.py --cc $DERUST --dir ~/src/derust/target/fuzzall -t $Q_SECONDS -j $CORES'
A new fuzzer or a new option of one gets a line in MODES;
--native leaves wasm out. A third of the portions, and the first of each mode with --unwind, is compiled with -O, if the compiler knows that: half of them as it is, against
a rustc without debug assertions and checks for overflow too, half with them. --opt="FLAGS": all of them with these.
--list compares that with the files that are there."""
import platform, argparse, ast, fcntl, glob, json, os, re, shlex, shutil, signal, subprocess, sys, tempfile, threading, time
os.environ.setdefault('DERUST_STRICT', '1')  # a crash that is caught is a crash
import borrowcheck
import rustversion  # rustc of the version that we follow
os.environ['RUSTC_BOOTSTRAP'] = '1'  # for features and `-Z`
T = os.path.dirname(os.path.abspath(__file__)); W = 'wasm32-wasip1'
FIRST = int(time.time() * 100)  # seed, where none is written down: a folder that is new each time must not try the same programs each time
# How to read what they print: each gives (programs, compared, differences, note).
def counts(good, bad):
    def f(o, n):
        d = ast.literal_eval([l for l in o.splitlines() if l.startswith('{')][-1]); g, b = sum(d.get(k, 0) for k in good), sum(d.get(k, 0) for k in bad)
        return sum(d.values()) - d.get('not run', 0), g + b, b, {k: v for k, v in d.items() if k not in good and k not in bad and k != 'not run'}
    return f
def mutations(output, _):
    """The last line of mutfuzz.py: `40 rejected by both, 9 accepted by both, 2 MISSED E0308`."""
    counted = {kind: int(n) for n, kind in re.findall(r'(\d+) ([^,]+)', output.strip().splitlines()[-1])}
    bad = sum(n for kind, n in counted.items() if kind.startswith(('MISSED', 'ALARM', 'CRASH')))
    good = bad + sum(n for kind, n in counted.items() if kind.endswith('by both'))
    return sum(counted.values()), good, bad, {}
def opaques(output, _):
    """The last line of opaquefuzz.py: `190 same, 9 rejected by rustc, 1 BAD`."""
    counted = {kind: int(n) for n, kind in re.findall(r'(\d+) ([^,]+)', output.strip().splitlines()[-1])}
    bad = counted.get('BAD', 0)
    return sum(counted.values()), counted.get('same', 0) + bad, bad, {}
def projects(output, _):
    """The last line of projectfuzz.py: `10 projects of 231 calls: 8 ok, 1 BYTES, 1 ONE`. INVALID: rustc does not take it."""
    counted = {kind: int(n) for n, kind in re.findall(r'(\d+) (\w+)(?:, |$)', output.strip().splitlines()[-1].split(': ')[1])}
    valid = sum(counted.values()) - counted.get('INVALID', 0)
    return sum(counted.values()), valid, valid - counted.get('ok', 0), {}
def sources(words):
    """`words` with the files that a `*` in one stands for."""
    return [file for word in words for file in (sorted(glob.glob(word)) if '*' in word else [word])]
def rx(pat, f):
    def g(o, n): m = re.findall(pat, o)[-1]; r = f(n, *map(int, [m] if isinstance(m, str) else m)); return (*r, {}) if len(r) == 3 else r
    return g
DROP, FILE, LATE = counts(['ok', 'endless'], ['DIFF', 'COMPILE', 'HANG', 'ACCEPTED']), counts(['ok', 'both accept', 'both reject'], ['FAIL']), counts(['same'], ['DIFFERENT', 'rejected'])
def lay(o, n): bad = n - int(re.findall(r'(\d+) of \d+ programs agree', o)[-1]); inv = len(re.findall(r'^\d+: rustc: ', o, re.M)); return n, n - inv, bad - inv, {}
def pat(o, n): l = re.findall(r'^seed \d+ fns (\d+) accepted (\d+) bad (\d+)', o, re.M); bad = int(re.findall(r'programs, (\d+) bad', o)[-1]); f = sum(int(x[0]) for x in l); return max(n * 150, f), f, bad, {'exhaustive': sum(int(x[1]) for x in l)}
lit = lambda o, n: (n, n, n - int(re.findall(r'(\d+) literals ok', o)[-1]) // 2000, {})
OKBAD = rx(r'(\d+) (?:programs )?ok, (\d+) bad', lambda n, g, b: (g + b, g + b, b)); BADOF = rx(r'(\d+) bad of (\d+)', lambda n, b, t: (t, t, b))
REG = rx(r'(\d+) programs compared, (\d+) rejected by rustc, (\d+) differences', lambda n, g, r, b: (g + r, g, b))
STD = rx(r'(\d+) programs, (\d+) rejected by rustc, (\d+) bad', lambda n, a, r, b: (a, a - r, b))
LOOP = rx(r'(\d+) runs of \d+ programs compared, (\d+) of them panic, (\d+) differences', lambda n, r, p, b: (n, n, b, {'panics': p})); PROM = rx(r'(\d+) forms, (\d+) valid in rustc: (\d+) rejected, (\d+) wrong', lambda n, t, v, r, w: (t, v, r + w)); LEX = rx(r'(\d+) accepted, (\d+) rejected by both, (\d+) differ', lambda n, a, r, d: (a + r + d, a + r + d, d, {'accepted': a}))
DIFFT = rx(r'(\d+) passed, (\d+) failed, (\d+) invalid', lambda n, p, f, i: (p + f + i, p + f, f))
OF = '--of dropfuzz,asyncfuzz,macrofuzz,regfuzz,stdfuzz'  # programs of those that write one file only
# name, command (P: python3 tools/), programs in the first portion, how to read it
MODES = [(f'dropfuzz {m}'.strip(), f'P/dropfuzz.py --cc CC -j 1 -n N -s S --tmp TMP {m}', 60, DROP) for m in ('', '--let-else', '--core', '--labels', '--box', '--half', '--half --edition 2024', '--macros', '--half --macros', '--unwind', '--unwind --box --rc', '--unwind --half')] \
  + [('operandfuzz', 'P/operandfuzz.py --cc CC -j 1 -n N -s S', 30, DROP)] \
  + [(f'asyncfuzz {m}'.strip(), f'P/asyncfuzz.py --cc CC -j 1 -n N -s S --tmp TMP {m}', 40, DROP) for m in ('', '--drops', '--drops --edition 2024', '--drops --closures', '--macros', '--drops --closures --macros', '--drops --unwind', '--drops --closures --unwind', '--parts --drops', '--wide --drops', '--wide --drops --closures --parts', '--parts --drops --unwind', '--coroutines --drops', '--coroutines --drops --unwind')] \
  + [('macrofuzz', 'P/macrofuzz.py --cc CC -j 1 -n N -s S --tmp TMP', 40, counts(['ok'], ['FAIL'])),
     ('armfuzz', 'P/armfuzz.py CC -j 1 -n N -s S', 30, LATE), ('tempfuzz', 'P/tempfuzz.py CC -j 1 -n N -s S', 20, LATE),
     ('laterfuzz', 'P/laterfuzz.py --cc CC -j 1 -n N -s S --tmp TMP', 20, counts(['ok'], ['DIFF', 'COMPILE'])),
     ('stdfuzz', 'P/stdfuzz.py CC -j 1 -n N -s S', 12, STD),
     ('regfuzz', 'P/regfuzz.py --cc CC -j 1 -n N -s S', 40, REG), ('regfuzz --layers', 'P/regfuzz.py --cc CC -j 1 -n N -s S --layers', 40, REG),
     # With -O, and then without each of its passes.
     ('regfuzz --passes', 'P/regfuzz.py --cc CC -j 1 -n N -s S --layers --passes --flags=-O', 20, REG), ('numfuzz', 'P/numfuzz.py CC -j 1 -n N -s S', 10, OKBAD), ('checkfuzz', 'P/checkfuzz.py CC -j 1 -n N -s S --tmp TMP', 8, OKBAD), ('lockfuzz', 'P/lockfuzz.py CC -j 1 -n N -s S --tmp TMP', 4, OKBAD), ('loopfuzz', 'P/loopfuzz.py --cc CC -j 1 -n N -s S', 20, LOOP),
     ('largefuzz', 'P/largefuzz.py --cc CC -j 1 -n N -s S', 30, counts(['ok'], ['FAIL'])), ('placefuzz', 'P/placefuzz.py --cc CC -j 1 -n N -s S', 10, counts(['ok'], ['FAIL'])), ('ptrfuzz', 'P/ptrfuzz.py --cc CC -j 1 -n N -s S --tmp TMP', 60, counts(['ok', 'stopped'], ['DIFF', 'REJECTED']))] \
  + [(f'layfuzz {m}'.strip(), f'P/layfuzz.py --cc CC -j 1 -n N -s S --tmp TMP {m}', 10, lay) for m in ('', '--sizes', '--words', '--simd')] \
  + [(f'latefuzz {m}'.strip(), f'P/latefuzz.py CC -j 1 -n N -s S {m}', 30, LATE) for m in ('', '-g', '-d')] \
  + [(f'filefuzz {m}'.strip(), f'P/filefuzz.py --cc CC -j 1 -n N -s S -t 200 --tmp TMP {m}', 60, FILE) for m in ('', '--flat', '--vis', '--gen MINIGEN', OF)] \
  + [(f'difftest --fuzz {m}'.strip(), f'DIFFTEST --cc CC -j 1 --fuzz N --seed S --tmp TMP --cache TMP/cache {m}', 24, DIFFT) for m in ('', '--panics', '--numbers', '--lines 900')] \
  + [(f'cratefuzz {m}'.strip(), f'P/cratefuzz.py --cc CC -j 1 -n N -s S --tmp TMP {m}', 20, counts(['ok', 'ok changed'], ['FAIL'])) for m in ('', OF)] \
  + [('borrowfuzz', 'P/borrowfuzz.py --cc CC -j 1 -n N -s S --tmp TMP', 12, counts(['valid', 'wrong'], ['FALSE', 'MISSED']))] \
  + [('capfuzz', 'P/capfuzz.py --cc CC -j 1 -n N -s S --tmp TMP', 6, counts(['ok'], ['DIFF', 'COMPILE']))] \
  + [('lendfuzz', 'P/lendfuzz.py CC -j 1 -n N -s S --tmp TMP', 400, counts(['valid', 'wrong', 'MISSED'], ['FALSE']))] \
  + [('loanfuzz --nll', 'P/loanfuzz.py --cc CC -n N -s S --tmp TMP --nll', 5, counts(['valid', 'both reject'], ['FALSE']))] \
  + [('mutfuzz', 'P/mutfuzz.py CC P/../tests/run/*.rs -j 1 -n N -s S', 60, mutations)] \
  + [('projectfuzz', 'P/projectfuzz.py CC -j 1 -n N -s S --keep TMP/kept', 3, projects)] \
  + [(f'opaquefuzz {m}'.strip(), f'P/opaquefuzz.py CC -j 1 -n N -s S {m}', 20, opaques) for m in ('', '--split', '-- -O', '--split -- -O')] \
  + [('simdfuzz', 'P/simdfuzz.py --cc CC -j 1 -n N -s S --tmp TMP', 100, OKBAD)] \
  + [('vecfuzz', 'P/vecfuzz.py --cc CC -j 1 -n N -s S --tmp TMP', 6, OKBAD), ('vecfuzz --wasm', 'P/vecfuzz.py --cc CC -j 1 -n N -s S --tmp TMP --wasm', 6, OKBAD)] \
  + [('abifuzz', 'P/abifuzz.py --cc CC -j 1 -n N -s S --tmp TMP', 20, OKBAD), ('abifuzz --win', 'P/abifuzz.py --cc CC -j 1 -n N -s S --tmp TMP --win', 20, OKBAD), ('abifuzz --vectors', 'P/abifuzz.py --cc CC -j 1 -n N -s S --tmp TMP --vectors', 20, OKBAD), ('abifuzz --vectors --win', 'P/abifuzz.py --cc CC -j 1 -n N -s S --tmp TMP --vectors --win', 20, OKBAD), ('patfuzz', 'P/patfuzz.py --cc CC -j 1 -n N -s S', 2, pat), ('promfuzz', 'P/promfuzz.py CC -j 1 -n N -s S', 3000, PROM), ('litfuzz', 'P/litfuzz.py CC -j 1 -n N -s S', 5, lit),
     ('lexfuzz', 'P/lexfuzz.py CC -j 1 -n N -s S', 100, LEX), ('pmfuzz', 'P/pmfuzz.py CC -j 1 -n N --seed S', 60, BADOF), ('damage', 'P/../tests/damage.py CC N S', 100, BADOF)]
# Each mode whose programs run is there for wasm too, with a tenth of the time: with the option that the fuzzer has for it, or with a compiler, and a rustc, whose programs are scripts that call wasmtime.
OPT = {'dropfuzz': '--target', 'asyncfuzz': '--target', 'macrofuzz': '--target', 'cratefuzz': '--target', 'regfuzz': '-t', 'loopfuzz': '-t', 'largefuzz': '-t', 'placefuzz': '-t', 'numfuzz': '-t', 'layfuzz': '-t', 'simdfuzz': '-t', 'abifuzz': '-t', 'ptrfuzz': '-t', 'capfuzz': '-t'}; VIA = 'latefuzz', 'filefuzz', 'litfuzz' # not difftest: its programs have literals of 64 bits for `usize`
MODES += [(f'{m} (wasm)', f'{c} {OPT[f]} {W}' if f in OPT else c.replace(' CC ', ' WASMCC '), (n + 3) // 4, r) for m, c, n, r in MODES for f in [m.split()[0]] if (f in OPT or f in VIA) and '--unwind' not in m and '--win' not in m and '--vectors' not in m and '--layers' not in c]  # those count in `usize`, which has 32 bits there
WASMCC = f"""#!/bin/bash
# The compiler for {W}; what it writes to -o FILE is a script.
out= a=(); while [ $# -gt 0 ]; do if [ "$1" = -o ]; then out=$2; shift 2; else a+=("$1"); shift; fi; done
"$CC" --target {W} "${{a[@]}}" -o "$out.wasm" || exit
printf '#!/bin/sh\\nwasmtime run "$0.wasm"; r=$?; [ $r != 134 ] || r=101; exit $r\\n' > "$out"; chmod +x "$out"
"""
OFF = '-C debug-assertions=off -C overflow-checks=off'
share = lambda m: .1 if m.endswith('(wasm)') else 1
APART = {'imagefuzz', 'rulefuzz'}  # makes an image of the library for each case, twenty minutes for one find: started by hand; rulefuzz.py needs rustc for each program, and its agent runs it
NEEDS = {'abifuzz (wasm)': ['clang', 'wasm-merge', 'wasm-tools', 'wasmtime']}
NO_O = 'projectfuzz', 'opaquefuzz -- -O', 'opaquefuzz --split -- -O', 'loanfuzz --nll', 'regfuzz --passes', 'mutfuzz', 'laterfuzz', 'lexfuzz', 'pmfuzz', 'damage', 'checkfuzz', 'lockfuzz', 'ptrfuzz', 'borrowfuzz', *(f'cratefuzz{x}' for x in ('', ' (wasm)', f' {OF}', f' {OF} (wasm)')) # these four choose their options themselves
OF_LOANS = 'borrowfuzz', 'lendfuzz', 'loanfuzz --nll'  # with these there is nothing but what the borrow checker tells
def missing(m): return ['a borrow checker, which derust has not for now'] if m in OF_LOANS and not borrowcheck.ON else [x for x in NEEDS.get(m, ['wasmtime'] if '(wasm)' in m else []) if not shutil.which(x)]
class Json:
    """A file that several processes change."""
    def __init__(s, f): s.f = f
    def __enter__(s): s.l = open(s.f + '.lock', 'a'); fcntl.flock(s.l, fcntl.LOCK_EX); s.d = json.load(open(s.f)) if os.path.exists(s.f) else {}; return s.d
    def __exit__(s, *e): open(s.f + '.new', 'w').write(json.dumps(s.d, indent=1)); os.replace(s.f + '.new', s.f); s.l.close()
def report(a):
    with Json(a.state) as d: d = dict(d)
    print(f'{"mode":40} {"programs":>9} {"compared":>9}  valid  {"diff":>4} {"s":>5}  seeds'); weak, worse, idle, blind = [], [], [], []
    for m, *_ in MODES:
        if a.only and not any(w in m for w in a.only.split(',')): continue
        x = d.get(m)
        if not x: idle.append(m + (f' (needs {", ".join(missing(m))})' if missing(m) else '')); continue
        v = 100 * x['good'] / max(x['all'], 1); w = []
        if 'NOT RUN' in x['note']: idle.append(m + ' (needs what its log tells)'); continue
        # It looks like one that finds nothing, or like many bugs, and is a fuzzer that tests nothing.
        if not x['good']: w.append('NOTHING COMPARED'); blind.append(m)
        elif x['bad'] == x['good']: w.append('ALL DIFFER'); blind.append(m)
        elif v < 50: w.append('WEAK'); weak.append(m)
        if x['bad']: w.append('DIFFERENCES'); worse.append(m)
        if x['odd']: w.append(f'{x["odd"]} portions BROKEN'); worse.append(m)
        w += [f'{k} {n}' for k, n in x['note'].items()]
        print(f'{m:40} {x["all"]:9} {x["good"]:9} {v:5.0f}%  {x["bad"]:4} {x["time"]:5.0f}  {x["from"]}..{x["to"] - 1}  {", ".join(w)}')
    if idle: print('NOT RUN: ' + '; '.join(idle))
    if blind: print('THESE TEST NOTHING, as no program is compared or none is as with rustc: ' + '; '.join(blind))
    if weak: print('WEAK, less than half of the programs are valid: ' + '; '.join(weak))
    print(f'{sum(x["good"] for x in d.values())} programs compared, {sum(x["bad"] for x in d.values())} differences, {sum(x["odd"] for x in d.values())} portions broken' + (f': see {a.dir}/found/*{a.run}*' if worse else ''))
    return bool(worse or blind or any('(needs' not in m for m in idle))
def found_something(a):
    """After a run: its sum, and whether there is something to look at. Which modes had no turn does not count, a short run has not all."""
    with Json(a.state) as d: d = dict(d)
    bad = [m for m, x in d.items() if x['bad'] or x['odd']]
    print(f'{sum(x["good"] for x in d.values())} programs compared, {sum(x["bad"] for x in d.values())} differences, {sum(x["odd"] for x in d.values())} portions broken' + (f' in {", ".join(bad)}: see {a.dir}/found/*{a.run}*' if bad else ''))
    if not any(x['good'] for x in d.values()): print('NOTHING WAS COMPARED'); return True
    return bool(bad)
def build_helpers(a):
    """The programs in Rust that some modes need, if they are those of this tree."""
    for file in (a.gen, a.difftest):
        folder = os.path.dirname(os.path.dirname(os.path.dirname(file)))
        if not os.path.exists(file) and os.path.exists(folder + '/Cargo.toml'): subprocess.run(['cargo', 'build', '--release', '--offline', '--quiet'], cwd=folder)
def with_images(compiler, tmp):
    """A script that is the compiler with `--std real`, which older ones need to be told. The images of the library are made first: the fuzzers limit the size of files."""
    host = 'x86_64-unknown-linux-gnu' if sys.platform == 'linux' else 'aarch64-apple-darwin'
    if subprocess.run([compiler, '--make-std', host, W]).returncode: sys.exit('THE IMAGES OF THE LIBRARY FAIL')
    os.makedirs(tmp, exist_ok=True)
    script = f'{tmp}/derust-real'
    with open(script, 'w') as f: f.write(f'#!/bin/sh\nexec {shlex.quote(compiler)} --std real "$@"\n')
    os.chmod(script, 0o755)
    return script
def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--cc'); p.add_argument('-t', type=float, default=600); p.add_argument('-j', type=int, default=5); p.add_argument('--dir', default=os.path.join(T, '../target/fuzzall')); p.add_argument('--run', default=time.strftime('%m%d-%H%M%S'))
    p.add_argument('--report', action='store_true'); p.add_argument('--list', action='store_true'); p.add_argument('--opt', default=''); p.add_argument('--native', action='store_true'); p.add_argument('--only', default=''); p.add_argument('--commit', default='?'); p.add_argument('--gen', default=os.path.join(T, 'gen/target/release/minigen')); p.add_argument('--difftest', default=os.path.join(T, 'difftest/target/release/difftest'))
    a = p.parse_args(); a.dir = os.path.abspath(a.dir); os.makedirs(a.dir + '/found', exist_ok=True); os.makedirs(a.dir + '/runs', exist_ok=True); a.state = f'{a.dir}/runs/{a.run}.json'
    if platform.machine() == 'arm64': MODES[:] = [m for m in MODES if '--win' not in m[0]]  # no such calls there
    if a.native: MODES[:] = [m for m in MODES if share(m[0]) == 1]
    lost = {os.path.basename(f)[:-3] for f in glob.glob(T + '/*fuzz.py')} - {m[0].split()[0] for m in MODES} - APART
    if lost: print('NOT IN MODES of fuzzall.py: ' + ', '.join(sorted(lost)))
    if a.list: print('\n'.join(m[0] for m in MODES)); return bool(lost)
    if a.report: return report(a) or bool(lost)
    a.cc = os.path.abspath(a.cc); end = time.time() + a.t; lock = threading.Lock(); busy = set(); gone = []; tmp = os.path.join(os.environ.get('TMPDIR', '/tmp'), f'fuzzall-{a.run}-{os.getpid()}'); procs = set()
    binary = a.cc
    a.cc = with_images(binary, tmp)
    build_helpers(a)
    without = [x for x, file in (('MINIGEN', a.gen), ('DIFFTEST', a.difftest)) if not os.path.exists(file)]
    if without: print(f'NOT BUILT, and all that needs it does not run: {", ".join(without)}, see what cargo says above')
    todo = [m for m in MODES if not missing(m[0]) and not any(x in m[1] for x in without) and (not a.only or any(w in m[0] for w in a.only.split(',')))]
    hello = tempfile.mkdtemp(); open(hello + '/a.rs', 'w').write('fn main() {}\n'); has_o = subprocess.run([a.cc, '-O', hello + '/a.rs', '-o', hello + '/a'], capture_output=True).returncode == 0; shutil.rmtree(hello)
    if not has_o: print('no -O in this compiler')
    # `o`: with the checks, which find more; `r`: as a user has it, against a rustc without them too.
    O = a.opt or '-O'; FL = {'o': O}
    if re.search(r'-O|opt-level=[123sz]', O) and 'debug-assertions' not in O and 'overflow-checks' not in O: FL = {'o': O + ' -C debug-assertions=on', 'r': O}
    def one(m, n, s, opt):
        cc, wasmcc = (f'{tmp}/{opt}cc', f'{tmp}/{opt}wasmcc') if opt else (a.cc, tmp + '/wasmcc'); name, cmd, _, read = m; d = f'{tmp}/{re.sub(r"[^a-z0-9]+", "-", name)}-{s}'; os.makedirs(d); t0 = time.time()
        sub = {'P': T, 'CC': cc, 'WASMCC': wasmcc, 'N': str(n), 'S': str(s), 'TMP': d, 'MINIGEN': a.gen, 'DIFFTEST': a.difftest}
        c = [sub.get(x) or (sub['P'] + x[1:] if x.startswith('P/') else x.replace('TMP', d) if x.startswith('TMP') else x) for x in cmd.split()]
        c = sources(c)
        if c[0].endswith('.py'): c.insert(0, sys.executable)
        with open(d + '.log', 'w+', errors='replace') as o:
            q = subprocess.Popen(c, stdin=subprocess.DEVNULL, stdout=o, stderr=subprocess.STDOUT, env={**os.environ, 'PATH': f'{tmp}/{"r" if opt == "r" else ""}{"w" if wasmcc in c else ""}:' + os.environ['PATH'], 'TMPDIR': d, 'CC': a.cc, 'PYTHONDONTWRITEBYTECODE': '1'}, start_new_session=True); procs.add(q)
            try: code = q.wait(400)
            except subprocess.TimeoutExpired: code = 'not done after 400 s'
            try: os.killpg(q.pid, signal.SIGKILL)
            except OSError: pass
            q.wait(); procs.discard(q); o.seek(0); out = o.read()
        unable = lambda out, _: (0, 0, 0, {'NOT RUN': 1})
        try: r = (unable if out.startswith('NOT RUN') else read)(out, n); odd = code not in (0, 1) or code == 1 and not r[2] and r[1] > 0 and r[1] == r[0] # invalid programs may be an error too
        except (IndexError, ValueError, SyntaxError): r, odd = (0, 0, 0, {}), True
        if r[2] or odd:
            f = f'{a.dir}/found/{os.path.basename(d)}-{a.run}'; os.makedirs(f, exist_ok=True); how = f', compiled with {FL[opt]}' if opt else ''
            open(f + '/log', 'w').write(f'commit {a.commit}, exit {code}{how}\n{" ".join(c)}\n\n{out[:400000]}'); k = 0
            for x, _, l in os.walk(d):
                for y in l:
                    y = os.path.join(x, y)
                    if (y.endswith(('.rs', '.want', '.got')) or name.startswith('filefuzz') and not os.access(y, os.X_OK)) and os.path.getsize(y) < 1 << 20 and k < 200: k += 1; z = os.path.join(f, os.path.relpath(y, d)); os.makedirs(os.path.dirname(z), exist_ok=True); shutil.copy(y, z)
        shutil.rmtree(d, ignore_errors=True); os.unlink(d + '.log'); return r, odd, time.time() - t0
    def work():
        while True:
            with lock:
                if end - time.time() < 8: return
                if shutil.disk_usage(tmp).free < 2 << 30: print(f'NO ROOM on the disk of {tmp}: ends here, as all would fail', flush=True); return
                if not os.path.exists(binary):
                    if gone: return
                    gone.append(1); print(f'THE COMPILER IS GONE: {a.cc}: nothing after this counts', flush=True); return
                with Json(a.state) as d:
                    if not todo: return
                    l = [m for m in todo if m[0] not in busy] or todo; m = min(l, key=lambda m: d.get(m[0], {}).get('time', 0) / share(m[0])); busy.add(m[0]); x = d.get(m[0], {})
                n = x.get('next', m[2])
                with Json(a.dir + '/seeds.json') as d: s = d.get(m[0], FIRST); s = s if s < 1 << 40 else 1000000; d[m[0]] = s + n; k = d.get('#' + m[0], 0); d['#' + m[0]] = k + 1
            opt = has_o and m[0] not in NO_O and (a.opt != '' or (k + MODES.index(m)) % 3 == 0 or '--unwind' in m[0] and 'all' not in x)
            if opt: opt = 'or'[(k // (1 if a.opt or '--unwind' in m[0] else 3) + MODES.index(m)) % 2] if 'r' in FL and m[0].split()[0] != 'loopfuzz' else 'o' # its pointers are valid only behind the checks
            try: r, odd, t = one(m, n, s, opt)
            except Exception as e: r, odd, t = (0, 0, 0, {}), True, 1; print(f'{m[0]}: {e!r}', flush=True)
            with lock:
                busy.discard(m[0])
                if 'NOT RUN' in r[3] and m in todo: todo.remove(m); print(f'{m[0]}: does not run here', flush=True)
                with Json(a.state) as d:
                    x = d.setdefault(m[0], {'all': 0, 'good': 0, 'bad': 0, 'odd': 0, 'time': 0, 'from': s, 'to': 0, 'note': {}})
                    x['all'] += r[0]; x['good'] += r[1]; x['bad'] += r[2]; x['odd'] += odd; x['time'] += t; x['to'] = s + n
                    for k, v in [*r[3].items()] + ([(f'with {FL[opt]}:', r[0])] if opt else []): x['note'][k] = x['note'].get(k, 0) + v
                    x['next'] = n if odd else max(1, min(int(n * 12 / max(t, .1)), 4 * n, 1000 if m[0].startswith('simdfuzz') else 1 << 20)) # a fuzzer that ends at once with an error is not fast
                    # Nothing more comes of it, and it would take the time of others.
                    if x['odd'] >= 3 and not x['good'] and m in todo: todo.remove(m); print(f'{m[0]}: TESTS NOTHING, three portions are broken: no more of it', flush=True)
                if r[2] or odd: print(f'{m[0]}, seeds {s}..{s + n - 1}: {f"{r[2]} differences" if r[2] else "broken"}{" with " + FL[opt] if opt else ""}', flush=True)
    os.makedirs(tmp, exist_ok=True); rustc = shutil.which('rustc') or 'rustc'; W_ = WASMCC.replace('$CC', a.cc); sh = {'wasmcc': W_, 'w/rustc': WASMCC.replace('$CC', rustc), 'r/rustc': f'#!/bin/sh\nexec "{rustc}" "$@" {OFF}\n', 'rw/rustc': WASMCC.replace('$CC', rustc).replace(' -o "$out.wasm"', f' {OFF} -o "$out.wasm"')}
    for v, x in FL.items(): sh[v + 'cc'] = f'#!/bin/sh\nexec "{a.cc}" {x} "$@"\n'; sh[v + 'wasmcc'] = W_.replace('--target', x + ' --target')
    for d in 'w', 'r', 'rw': os.makedirs(f'{tmp}/{d}')
    for f, x in sh.items(): open(f'{tmp}/{f}', 'w').write(x); os.chmod(f'{tmp}/{f}', 0o755)
    th = [threading.Thread(target=work) for _ in range(a.j)]
    try: [t.start() for t in th]; [t.join() for t in th]
    finally:
        for q in list(procs):
            try: os.killpg(q.pid, signal.SIGKILL)
            except OSError: pass
        shutil.rmtree(tmp, ignore_errors=True)
    return found_something(a)
if __name__ == '__main__':
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(1)); sys.exit(main())
