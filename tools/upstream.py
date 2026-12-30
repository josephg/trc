#!/usr/bin/env python3
"""upstream.py --cc COMPILER [options] [FILTER..] : runs tests of other Rust compilers with COMPILER and reports. docs/research/upstream-tests.md.

  --rust DIR     checkout of rustc, only read (default: from tools/rusttests.py)          --suite NAME[,NAME]  ui (default), crashes, miri, cranelift, gcc, or
  -j N           processes (default: 4 on macOS, else 16)                                  a directory: gccrs' tests, or the examples in .md files
  --cc-args STR  further arguments for COMPILER                                            --target T   as COMPILER's --target; programs are not started then
  --update       write the results to tests/upstream/SUITE.txt; without it they are compared with that file: what got worse or better
  --next         which missing features to do next, from all tests that must compile (greedy order)
  --show STATUS  names and messages of the tests with this status (or prefix: `wrong`)      --json FILE  everything
  --rustc        for wrong cases: does the installed rustc agree with the test?             --tmp DIR    default: target/upstream/tmp
  --bugs         only the small programs in tests/upstream/bugs.txt
  --mutate SEED  changes every test at random and only checks that COMPILER neither crashes nor hangs; --keep DIR: copies of those that do
  FILTER         only tests whose name contains one of these

Statuses. `pass`; `weak`: rejected in the right line, but because of something derust cannot do; `gap`: something is missing, and derust says so by rejecting;
`reject`: rejected although no missing feature is seen in the test: a wrong rejection, or a hole in upstream_features.py;
wrong-crash, wrong-hang (compiler), wrong-run (output, exit code, signal, hang of the program), wrong-accept (must be rejected);
Beside this, `messages`: how much of what we say of a wrong program is what rustc says, in stages (tools/messages.py), of the tests that triage.txt does not ignore.
known-size: the program is stopped by its assert of a size that Rust does not promise, SPEC 11.7 (counts as relevant and not passed);
late-check: accepted by decision, SPEC 10 (visibility, unsafe, exhaustiveness, names of lifetimes); late-borrowck, late-lint, late-gate: only rustc's borrow checker, lints or feature gates reject it;  `skip`: not for us, with a reason.
Every program and compiler runs with limits of time and file size, in an own directory. Programs that use the network or start others are only compiled."""
import argparse, collections, glob, json, multiprocessing, os, re, shutil, signal, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import borrowcheck
import messages
import scores as scoreboard
import upstream_features as uf
os.environ.setdefault('DERUST_STRICT', '1') # a crash that is caught is a crash
os.environ.setdefault('DERUST_BORROWCK', 'no')  # tests/borrowck.py has the tests of the borrow checker
os.environ['RUSTC_BOOTSTRAP'] = '1' # as compiletest does
os.environ['RUSTUP_AUTO_INSTALL'] = '0' # some crates have a rust-toolchain.toml: rustup would download what it names
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
A = None

# --- directives of compiletest
DIRECTIVE = re.compile(r'^[ \t]*//@[ \t]*(?:\[([^\]\n]*)\][ \t]*)?([\w-]+)(?:[ \t]*:[ \t]*(.*?)|[ \t]+(.*?))?[ \t\r]*$', re.M)
class Test: pass
def words(v):
    """The options in `v`; single quotes keep blanks together, as in compiletest."""
    return [x.replace("'", '') for x in re.findall(r"(?:'[^']*'|\S)+", v)]

def facts(target):
    if 'darwin' in target: return {'macos', 'apple', 'unix', '64bit', 'aarch64', target}
    if 'wasm' in target: return {'wasm', 'wasm32', '32bit', 'wasi', target}
    return {'linux', 'unix', 'gnu', '64bit', 'x86_64', 'elf', target}
NEEDS_OK = {'needs-subprocess', 'needs-threads', 'needs-run-enabled', 'needs-target-std', 'needs-deterministic-layouts', 'needs-unwind', 'needs-dynamic-linking', 'needs-typical-atomics', 'needs-symlink', 'needs-backends'}
IGNORE_OK = ('ignore-compare-mode', 'ignore-parallel-frontend', 'ignore-backends', 'ignore-stage', 'ignore-nightly', 'ignore-rustc', 'ignore-std', 'ignore-llvm', 'ignore-gdb', 'ignore-lldb', 'ignore-cdb', 'ignore-coverage', 'ignore-cross', 'ignore-remote', 'ignore-pass', 'ignore-tidy')
FLAG_OK = re.compile(r'-O|-g|-[AWDF]\S*|--(allow|warn|deny|forbid|force-warn|cap-lints|check-cfg|error-format|diagnostic-width|color|json|remap-path\S*|edition|test-threads|verbose)\b.*|-v|-C(opt-level|debuginfo|codegen-units|strip|metadata|inline|incremental|prefer-dynamic|linker|link-arg|link-args|lto|embed-bitcode|save-temps|rpath|no-prepopulate|extra-filename|symbol-mangling|split-debuginfo|relocation-model|force-frame|default-linker|target-cpu)\S*|'
    r'-Z(unstable-options|next-solver|ui-testing|deduplicate|mir-opt|inline|validate-mir|verify|threads|write-long|polonius|print-type|trait-solver|no-codegen|lint-mir|lint-llvm|emit-stack|span|macro-backtrace|teach|simulate|track|cross-crate|mir-enable|thir|always-encode|share-generics|fewer|identify|time|self-profile|merge|plt|incremental|query-dep|dump|no-|tiny|treat|allow-features|internal|link|borrowck|miri|parse|location-detail|random|flatten|eagerly|human|panic-in|maximal|saturating|binary|precise|coherence|translate|extra|call-metadata|mutable|relax|unpretty=normal)\S*')

def load(path, name, rev=None):
    """What compiletest knows about a test in one revision."""
    t = Test(); t.path, t.name, t.rev = path, name + ('#' + rev if rev else ''), rev
    t.src = open(path, encoding='utf-8', errors='surrogateescape', newline='').read()
    t.mode, t.edition, t.flags, t.skip, t.revs, t.d = None, '2015', [], None, [], collections.defaultdict(list)
    fx = facts(A.target)
    for m in DIRECTIVE.finditer(t.src) if '//@' in t.src else ():
        revs, k, v = m.group(1), m.group(2), m.group(3) if m.group(3) is not None else m.group(4) or ''
        if k == 'revisions': t.revs += v.split(); continue
        if revs and rev not in [r.strip() for r in revs.split(',')]: continue
        t.d[k].append(v)
        if k in ('run-pass', 'build-pass', 'check-pass', 'run-fail', 'run-crash', 'run-fail-or-crash', 'check-fail', 'build-fail'): t.mode = k
        elif k == 'edition': t.edition = '2015' if v.startswith('..') else v.split('..')[0].strip() or '2015'
        elif k == 'compile-flags': t.flags += words(v.replace('{{src-base}}', os.path.join(A.rust, 'tests/ui')))
        elif k in ('ignore-test', 'ignore-auxiliary', 'ignore-tidy', 'should-fail', 'known-bug', 'add-minicore', 'pp-exact', 'incremental', 'ignore-pass'):
            if k != 'ignore-tidy' and k != 'ignore-pass': t.skip = {'ignore-test': 'switched off upstream', 'ignore-auxiliary': 'part of another test', 'should-fail': 'test of compiletest', 'known-bug': 'known bug of rustc', 'add-minicore': 'nightly: no_core with minicore', 'pp-exact': 'rustc output', 'incremental': 'incremental compilation'}[k]
        elif k.startswith('ignore-') and k[7:] in fx: t.skip = 'not for this target'
        elif k.startswith('only-') and k[5:] not in fx and k != 'only-nightly': t.skip = 'other targets'
        elif k.startswith('needs-') and k not in NEEDS_OK:
            if k != 'needs-crate-type' or set(v.replace(',', ' ').split()) - {'bin', 'lib', 'rlib'}: t.skip = 'needs LLVM, asm, sanitizers ..: ' + k
    if path.endswith('lto/thin-lto-inlines2.rs'): t.skip = 'tests the optimiser'
    if path.endswith('compiletest-self-test/rustc-env.rs'): t.skip = 'test of compiletest'
    return t

LINTS = re.compile(r'-[AWDF]|--(allow|warn|deny|forbid|force-warn|cap-lints)=')
def unwinds(): return 'wasm' not in (A.target or '')
def flags(t):
    """Arguments for derust; sets skip or need."""
    out, i, l = [], 0, t.flags
    while i < len(l):
        x = l[i]
        if x in ('-C', '-Z', '-l', '-L', '-A', '-W', '-D', '-F', '--cfg', '--crate-type', '--target', '--check-cfg', '--extern', '--emit', '--print', '--cap-lints', '--crate-name', '--error-format', '--diagnostic-width', '--color', '--edition', '--allow', '--warn', '--deny', '--forbid', '--force-warn', '--remap-path-prefix', '--explain') and i + 1 < len(l):
            i += 1; x += ('' if len(x) == 2 else '=') + l[i]
        i += 1
        if x.startswith('--cfg'): out += ['--cfg', x[6:].strip("'").replace("\\\"", '"')]
        elif x.startswith('--crate-type'):
            if x[13:] in ('lib', 'rlib'): out += ['--crate-type', 'lib']
            elif x[13:] in ('proc-macro', 'sdylib'): out += ['--crate-type', x[13:]]
            elif x[13:] != 'bin': t.need.add('crate type ' + x[13:])
        elif x.startswith('--extern') and (t.d['aux-build'] or t.d['aux-crate'] or t.d['proc-macro']): pass # `auxiliary` names them all
        elif x.startswith('--crate-name') or LINTS.match(x): out.append(x)
        elif x.startswith(('-Cmetadata', '--remap-path', '--check-cfg')): out.append(x)
        elif x in ('--test', '-Ztiny-const-eval-limit', '-Zunstable-options'): out.append(x)
        elif x.startswith('--target'): t.skip = 'other targets'
        elif x == '-Zpolonius=legacy': t.skip = 'the first Polonius'
        elif re.match(r'-C(overflow-checks|debug-assertions|panic=abort)', x) or x == '-Cpanic=unwind' and unwinds(): out.append(x)
        elif x.startswith('-Cpanic') and x[8:] not in ('=unwind', '=immediate-abort'): out.append(x) # a wrong one
        elif x.startswith('-Cpanic') or x in ('-Zub-checks', '-Zpanic-abort-tests'): t.need.add('flag ' + x.split('=')[0])
        elif not FLAG_OK.fullmatch(x): t.skip = 'flag ' + re.split('[=: ]', x)[0]
    # Unlike ours, rustc has assertions and checks off when it optimises.
    if any(re.fullmatch('-O|-Copt-level=[123sz]', x) for x in ' '.join(l).replace('-C ', '-C').split()): out.insert(0, '-Cdebug-assertions=off')
    # The verdicts of rustc 1.100 are those of NLL, unless the test asks for more; ours are those of Polonius.
    if borrowcheck.ON and not re.search(r'-Z ?polonius(?!=off)', ' '.join(l)): out.append('-Cborrowck=nll')
    if t.rev: out += ['--cfg', t.rev.replace('-', '_')]
    # As compiletest does: any such option has the names and values of all others checked too.
    if 'no-auto-check-cfg' not in t.d: out.append(f"--check-cfg=cfg({','.join(['test', 'FALSE', *(r.replace('-', '_') for r in t.revs)])})")
    return out

# --- unstable features
def features():
    lang = lambda f, kinds: set(re.findall(r'^    \((?:' + kinds + r'), ([a-z0-9_]+)', open(os.path.join(A.rust, 'compiler/rustc_feature/src', f)).read(), re.M))
    un, acc, std = lang('unstable.rs', 'unstable|incomplete|internal'), lang('accepted.rs', 'accepted'), set()
    for c in ('core', 'alloc', 'std'):
        std |= set(re.findall(r'feature\(([a-z0-9_]+)\)', open(os.path.join(A.rust, 'library', c, 'src/lib.rs')).read()))
    return un, acc, std & un
def gates(t, un, acc, std):
    for m in re.finditer(r'#!\s*\[\s*(?:cfg_attr\s*\((.*?),\s*)?feature\s*\(([^)]*)\)', t.src, re.S):
        if m.group(1) and t.rev and m.group(1).strip() != t.rev and re.fullmatch(r'\w+', m.group(1).strip()): continue
        for x in re.findall(r'\w+', re.sub(r'//[^\n]*', '', m.group(2))):
            if x in acc: continue
            if x in ('specialization', 'coroutines', 'gen_blocks', 'yield_expr', 'associated_type_defaults'): continue # derust has them
            if x in std: t.need.add('nightly, used by the real std: ' + x)
            elif x in un: t.skip = t.skip or 'nightly: ' + x
            else: t.need.add('unstable library')

# --- what rustc says
BORROWCK = set('E0161 E0373 E0381 E0382 E0384 E0499 E0500 E0501 E0502 E0503 E0505 E0506 E0507 E0508 E0509 E0510 E0515 E0521 E0524 E0594 E0596 E0597 E0626 E0712 E0713 E0716 ' # compiler/rustc_borrowck
    'E0309 E0310 E0311 E0312 E0477 E0478 E0482 E0490 E0491 E0495 E0621 E0623 E0759'.split())                      # regions
REGION = re.compile(r'lifetime may not live long enough|borrowed data escapes|does not live long enough|captured variable cannot escape|higher-ranked (lifetime|subtype) error|is not general enough|lifetime errors were found|cannot infer an appropriate lifetime|cannot borrow|cannot assign to|cannot move out|use of (moved|borrowed)|may outlive borrowed|hidden type for .* captures lifetime')
def expected(t):
    """[(class, code, message)] from the .stderr, classes: borrowck, lint, gate, error."""
    base = t.path[:-3]; r = []
    for p in ([f'{base}.{t.rev}.stderr', f'{base}.{t.rev}.64bit.stderr'] if t.rev else []) + [base + '.stderr', base + '.64bit.stderr']:
        if os.path.exists(p): break
    else: return None
    for b in re.split(r'\n(?=(?:error|warning)(?:\[|:))', '\n' + open(p, errors='replace').read()):
        m = re.match(r'\n?error(?:\[(E\d+)\])?: (.*)', b)
        if not m or 'aborting due to' in m.group(2): continue
        code, msg = m.group(1) or '', m.group(2)
        c = 'gate' if code in ('E0658', 'E0554') else 'borrowck' if code in BORROWCK or not code and REGION.search(msg) else \
            'lint' if not code and re.search(r'#\[(deny|forbid|warn)\(|requested on the command line|implied by `-|lint level is defined here', b) else 'error'
        r.append((c, code, msg))
    # Only the first error of a lint says that it is one.
    if any(c == 'lint' for c, _, _ in r) and re.search(r'(deny|forbid)\s*\(', t.src): r = [('lint', c, m) if not c and k == 'error' else (k, c, m) for k, c, m in r]
    return r
CLI = re.compile(r'invalid `--|^incorrect value `|^unknown (crate type|unstable option|codegen option|lint level)|^argument for `|^`-[ZC]|^options `-|`--json`|codegen option|^unstable option `|invalid character .* in crate name|RUST_MIN_STACK|LLVM|dynamic linking when')
# SPEC 10: accepted but not checked, by decision. Names of lifetimes, exhaustiveness, unsafe, visibility, Copy of fields.
UNCHECKED = set('E0106 E0261 E0262 E0263 E0496 E0581 E0582 E0637 E0726 E0195 E0133 E0603 E0616 E0624 E0451 E0364 E0365 E0204'.split())
ANNOT = re.compile(r'//(?:\[([\w\-,]+)\])?~(\?|\||[v^]*)\s*([A-Za-z]*)(.*)')
def annotations(src, rev):
    """Lines with an ERROR, and the texts of the errors without a line."""
    lines, free, last = {}, [], None
    if '~' not in src: return lines, free
    for n, l in enumerate(src.split('\n'), 1):
        m = ANNOT.search(l)
        if not m or m.group(1) and (not rev or rev not in m.group(1).split(',')): continue
        a = m.group(2)
        if a == '|': at = last
        elif a == '?': at = None
        else: at = last = n + (len(a) if a.startswith('v') else -len(a))
        if m.group(3).upper() == 'ERROR':
            if at is None: free.append(re.sub(r'^\[?E\d{4}\]?:?\s*', '', m.group(4).strip(' :')))
            else: lines.setdefault(at, []).append(m.group(4).strip(' :'))
    return lines, free

# --- running
LIMIT = ['/bin/sh', '-c', 'echo 0 > /proc/self/coredump_filter; ulimit -t "$0" -f 131072; exec "$@"'] if sys.platform == 'linux' else ['/bin/sh', '-c', 'ulimit -t "$0"; ulimit -f 131072; exec "$@"']
if sys.platform == 'linux': LIMIT[2] = LIMIT[2].replace('ulimit -t "$0" -f 131072', 'ulimit -t "$0"; ulimit -f 131072') # dash; the filter: a core dump of the compiler's reserved memory takes minutes
def run(cmd, cwd, sec, env=None):
    """(exit code, negative for signals, None for a hang; stdout; stderr)"""
    sec *= getattr(A, 'patience', 1)
    o, e = os.path.join(A.dir, 'stdout'), os.path.join(A.dir, 'stderr')
    with open(o, 'wb') as fo, open(e, 'wb') as fe:
        p = subprocess.Popen(LIMIT + [str(sec)] + cmd, cwd=cwd, stdin=subprocess.DEVNULL, stdout=fo, stderr=fe, env=env, start_new_session=True)
        try: r = p.wait(sec + 2)
        except subprocess.TimeoutExpired: r = None
        try: os.killpg(p.pid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError): pass
        if r is None: p.wait()
    if r in (-signal.SIGXCPU, -signal.SIGKILL): r = None
    rd = lambda f: open(f, 'rb').read(1 << 20)
    return r, rd(o), rd(e)

def variables(t, directive):
    """The environment that `NAME=VALUE` after `rustc-env` or `exec-env` gives, without the names after `unset-..`."""
    unset = {name.strip() for name in t.d['unset-' + directive]}
    pairs = [x.partition('=') for x in t.d[directive]]
    return {name.strip(): value for name, _, value in pairs if name.strip() not in unset}

ERROR = re.compile(r'^error(?:\[E\d+\])?: ')
def compile_(t, src, args, sec=10, out=None):
    """('ok' | 'error' | 'crash' | 'hang', message, line or None, column, file)"""
    out = out or os.path.join(A.dir, 'prog')
    try: os.remove(out)
    except FileNotFoundError: pass
    env = None
    if t and t.d['rustc-env']:
        env = dict(os.environ)
        env.update(variables(t, 'rustc-env'))
    r, o, e = run([A.cc, src, '-o', out, '-j', '1'] + (['--target', A.target] if A.cross else []) + ['--edition', '2021' if not t else t.edition if t.edition in ('2015', '2018', '2021') else '2024'] + A.cc_args + A.lib + args, os.path.dirname(src), sec, env)
    e = e.decode('utf-8', 'replace'); t and setattr(t, 'said', e); l = e.strip().split('\n'); first = next((x for x in l if ERROR.match(x)), l[0]) # macros may have printed something before
    if r is None: return 'hang', 'overflowed its stack, then ' * ('overflowed its stack' in e) + 'no end', None, 0, ''
    if r == 0: return 'ok', '', None, 0, ''
    beside = re.search(r'the compiler crashed while it looked for other errors.*', e) # after errors that are right, perhaps
    if beside: return 'crash', beside.group()[:200], None, 0, ''
    if r == 1 and ERROR.match(first) and 'internal' not in first[:20]:
        m = re.search(r'^ *--> (.*):(\d+):(\d+)$', e, re.M)
        return 'error', ERROR.sub('', first), int(m.group(2)) if m else None, int(m.group(3)) if m else 0, m.group(1) if m else ''
    m = re.search(r'overflowed its stack|panicked at .*\n.*|internal.*', e)
    return 'crash', (f'signal {-r}: ' if r < 0 else f'exit {r}: ') + (m.group().replace('\n', ' ') if m else first)[:200], None, 0, ''

DANGER = re.compile(r'\bstd\s*::\s*net\b|\bTcp(Listener|Stream)\b|\bUdpSocket\b|\bCommand\s*::\s*new\b|\bfork\s*\(|\bexecv|\bkill\s*\(|std::fs|\bsetrlimit\b|\bremove_dir')
SYNTAX = re.compile(r'^(expected(?! `Fn\w*\(.*signature, found| .* to .*, but it )|unexpected|unclosed|mismatched closing|unterminated|unknown (literal|escape)|bad |invalid (integer|left)|pattern without|break or continue)')
# Not about syntax, though they begin like that: our message, rustc's codes for the same.
SAME = [(re.compile(a), set(b.split())) for a, b in (('break or continue', 'E0267 E0268 E0767'), ('invalid left', 'E0067 E0070 E0368'), ('expected pattern', 'E0532'), ('expected fields in pattern', 'E0533 E0769'),
    ('expected outer doc comment', 'E0753'), ('expected struct', 'E0532 E0533 E0574 E0164 E0071'), ('expected trait, found', 'E0404'), ('expected function', 'E0618'), ('expected an array or slice', 'E0529'), ('expected constant in pattern', 'E0532 E0533'), ('expected tuple', 'E0532'), ('expected generic', 'E0792'))]
MISSING = re.compile(r'^unsupported|^calls are not allowed in const|^expected ABI string|^expected scalar value|cannot be compared$|^unsupported operation in constant')
def how_named(t, x, crate):
    """The options of `--extern` for `crate`, which directive `x` asks for, as `noprelude,nounused:`. Compiletest gives a crate of
    `aux-build` by its folder alone, so that only an `extern crate` finds it."""
    given = x.split(':')[0].split(',') if ':' in x else []
    options = [o for o in ('priv', 'noprelude', 'nounused') if o in given]
    named = {f.split('=')[0].split(':')[-1].replace('-', '_') for f in words(' '.join(t.d['compile-flags'])) if f != '--extern'}
    if crate in named: options = [o for o in options if o != 'noprelude']
    elif x in t.d['aux-build']: options.append('noprelude')
    return ','.join(options) + ':' if options else ''
def auxiliary(t):
    """Builds the crates that a test needs. (their options, None) or (None, (status, message))"""
    d = os.path.join(A.dir, 'aux'); shutil.rmtree(d, ignore_errors=True); os.mkdir(d)
    done, gone = {}, set()
    def build(t, top):
        out = []
        for x in t.d['aux-build'] + t.d['aux-crate'] + t.d['proc-macro']:
            alias, _, f = x.rpartition('='); alias = alias.split(':')[-1]; f = f.split(':')[-1] # `priv:`, `noprelude:` before it
            p = os.path.normpath(os.path.join(top, f.strip()))
            if p not in done:
                done[p] = None; u = load(p, f, t.rev if t.rev and re.search(r'//@\s*revisions:.*\b' + re.escape(t.rev) + r'\b', open(p, errors='replace').read()) else None); u.need = set(); args = flags(u)
                macro = x in t.d['proc-macro'] or re.search(r'crate_type\s*=\s*"proc-macro"', u.src)
                types = ['proc-macro', '--extern', 'proc_macro'] if macro else ['lib']
                if u.skip: return ('skip', u.skip)
                m = re.search(r'^\s*#!\[crate_name\s*=\s*"(\w+)"', u.src, re.M); name = m.group(1) if m else os.path.basename(p)[:-3].replace('-', '_')
                deps = build(u, top)
                if isinstance(deps, tuple): return deps
                # rustc finds those built before in the same directory, if they are named
                before = [x for x in done.values() if x and x[0] != name and re.search(rf'\b{x[0]}\b', u.src)]
                deps = sum((['--extern', '='.join(x)] for x in before if x[1] not in gone), []) + deps
                src = p
                lib = os.path.join(d, f'{len(done)}-{name}')
                kind, msg, line, *_ = compile_(u, src, args + ['--crate-type', *types, '--crate-name', name] + deps, out=lib)
                if kind != 'ok': return ('gap' if kind == 'error' else 'wrong-' + kind, f'in {os.path.basename(p)}: {msg}')
                # rustc writes it over one of the same name, if no option makes the file's name another
                if 'extra-filename' not in u.src:
                    for old in [o for o, v in done.items() if v and v[0] == name]: gone.add(done[old][1])
                done[p] = (name, lib)
            if done[p] is None: return ('gap', 'crates in a circle')
            out += ['--extern', f'{how_named(t, x, alias or done[p][0])}{alias or done[p][0]}={done[p][1]}']
        return [y for i in range(0, len(out), 2) if out[i + 1].split('=')[1] not in gone for y in out[i:i + 2]]
    try: r = build(t, os.path.join(os.path.dirname(t.path), 'auxiliary'))
    except (OSError, IndexError) as e: return None, ('gap', f'other crates: {e}')
    return (None, r) if isinstance(r, tuple) else (r, None)
# They assert sizes of futures with the drop flags that rustc saves for unwinding; ours are smaller (SPEC 11.7). Relevant and not passed, under a name of their own.
KNOWN_SIZE = ('async-await/async-fn-size', 'async-await/async-fn-size-moved-locals', 'async-await/async-fn-size-uninit-locals')

def other_stdout(t, o):
    """Did it print something else than the file next to the test says?"""
    if 'check-run-results' not in t.d: return False
    p = next((p for p in ([f'{t.path[:-3]}.{t.rev}.run.stdout'] if t.rev else []) + [t.path[:-3] + '.run.stdout'] if os.path.exists(p)), None)
    if not p: return False
    o = o.replace(os.path.dirname(t.path).encode(), b'$DIR')
    for x in t.d['normalize-stdout']:
        x = re.fullmatch(r'"(.*)"\s*->\s*"(.*)"', x)
        if x: o = re.sub(x[1].encode(), lambda _, s=x[2].replace('$$', '$').encode(): s, o)
    # Not of the program: the number of the thread.
    thread = lambda s: re.sub(rb"(?m)^(thread '[^\n]*') \((?:\d+|\$TID)\) panicked", rb'\1 panicked', s)
    return thread(open(p, 'rb').read()) != thread(o)
def told_somewhere(msg, texts, errors):
    """Is `msg` an error that has no line? Either it has the text behind a `//~? ERROR` in it, as compiletest wants, or it begins with an error of the .stderr.
    An annotation without a text tells nothing here; for compiletest any error fits it, but that also compares the whole .stderr."""
    return any(x and x in msg for x in texts) or any(m and msg.startswith(m) for _, _, m in errors)
def stderr_text(t):
    """The .stderr of the test, or a picture of it in colours, or ''."""
    base = t.path[:-3]
    for path in ([f'{base}.{t.rev}.stderr', f'{base}.{t.rev}.svg'] if t.rev else []) + [base + '.stderr', base + '.svg']:
        if os.path.exists(path): return open(path, errors='replace').read()
    return ''
def without_a_line(t):
    """The texts of the errors in the .stderr that point to no place."""
    blocks = re.split(r'\n(?=(?:error|warning|note|help)\b)', stderr_text(t))
    return [m.group(1) for b in blocks if '-->' not in b and (m := re.match(r'error(?:\[E\d+\])?: ([^\n]+)', b)) and not m.group(1).startswith('aborting')]
def lines_in_stderr(t, file=None):
    """The lines of the test, or of `file`, that errors in the .stderr are about, in each of its formats: with an arrow, `short` and `json`."""
    name, found = re.escape(os.path.basename(file or t.path)), set()
    for block in re.split(r'\n(?=(?:error|warning|note|help)\b)', stderr_text(t)):
        m = re.match(r'error\b[^\n]*(?:\n[^\n]*?)??' + name + r':(\d+):', block)
        if m: found.add(int(m.group(1)))
    found.update(int(n) for n in re.findall(name + r':(\d+):\d+: error', stderr_text(t)))
    found.update(int(n) for n in re.findall(r'--&gt; [^\n<]*?' + name + r':(\d+):', stderr_text(t)))
    for line in stderr_text(t).split('\n'):
        if not line.startswith('{'): continue
        try: said = json.loads(line)
        except ValueError: continue
        if said.get('level') == 'error': found.update(x['line_start'] for x in said['spans'] if x['is_primary'])
    return found
OF_LINKING = re.compile(r'undefined symbol: |symbol `.*` is already defined|this (arithmetic )?operation will ')
ENDLESS = re.compile(r'^(recursive type|cycle (detected|in)|overflow evaluating|reached the recursion limit)')
def judge(t, src, args):
    """(status, message)"""
    if t.d['aux-build'] or t.d['aux-crate'] or t.d['proc-macro']:
        ext, bad = auxiliary(t)
        if bad: t.where = (None, 0); return bad
        args = args + ext
    kind, msg, line, col, file = compile_(t, src, args)
    # Of these compiletest makes only the metadata, so what a linker would miss, or what rustc finds while it makes code, is no fault. What else we cannot compile is one, though a check doesn't find it.
    if kind == 'error' and t.mode == 'check-pass' and OF_LINKING.match(msg): kind, msg, line, col, file = compile_(t, src, args + ['--emit=metadata'])
    if msg: msg = msg.replace(os.path.dirname(t.path), '$DIR')
    t.where = (line, col)
    if kind == 'crash': return 'wrong-crash', msg
    if kind == 'hang': return 'wrong-hang', msg
    if t.mode in ('check-fail', 'build-fail'):
        ex = expected(t); lines, free = annotations(t.src, t.rev)
        late = {c for c, _, _ in ex or []}
        errors = [x for x in ex or [] if x[0] == 'error' and not x[2].startswith('aborting')]
        if any(CLI.search(m) or c in ('E0602',) for _, c, m in ex or []): return 'skip', 'command line of rustc'
        if kind == 'ok':
            codes = ' '.join(sorted({c or m for k, c, m in ex or [] if k == 'error'}))[:160]
            if not ex: # no .stderr: by the annotations
                l = sum(lines.values(), []); codes = '; '.join(l)[:160]
                return ('late-borrowck' if l and all(REGION.search(x) or any(c in x for c in BORROWCK) for x in l) else 'wrong-accept'), codes
            if 'error' in late: return ('late-check' if all(c in UNCHECKED for k, c, _ in ex if k == 'error') else 'wrong-accept'), codes
            return ('late-' + ('borrowck' if 'borrowck' in late else 'gate' if 'gate' in late else 'lint'), ' '.join(sorted({c or m for _, c, m in ex}))[:160])
        if file and os.path.basename(file) != os.path.basename(src):
            try: lines, free = annotations(open(file, errors='replace').read(), t.rev)
            except OSError: lines = {}
        if line in lines:
            if MISSING.search(msg): return 'weak', msg
            code = re.compile('|'.join(re.escape(c) for c in {c for _, c, _ in ex or [] if c}) or '$^')
            said = ' '.join(lines[line])
            # rustc's syntax errors have no code: a syntax error of ours where rustc complains about something with a code is a feature we lack
            if any(msg == m for _, _, m in errors): return 'pass', msg
            if any(a.match(msg) and any(c in b for _, c, _ in ex or []) for a, b in SAME): return 'pass', msg
            if SYNTAX.search(msg) and ex and all(c for _, c, _ in ex) and not re.search('E0782|E0178|E0586|E0765|E0762|E0763|E0766|E0758|E0748|E0768|E0585|E0584|E0777|E0525', ' '.join(c for _, c, _ in ex)): return 'weak', msg
            return 'pass', msg
        # Found where an instance is compiled, far from the line that rustc names: the same error.
        if 'the recursion limit while instantiating' in msg and any(c in ('E0275', 'E0320') or 'the recursion limit while' in m for _, c, m in ex or []): return 'pass', msg
        # Types or impls that lead back to themselves: which one of the circle is named differs.
        if ENDLESS.search(msg) and errors and all(c in ('E0072', 'E0275', 'E0391') or ENDLESS.search(m) for _, c, m in errors): return 'pass', msg
        # The only thing wrong is a type that nothing tells; which of the places without it is named differs.
        if msg.startswith('type annotations needed') and ex and all(c in ('E0282', 'E0283', 'E0284') for k, c, _ in ex if k == 'error' and not _.startswith('aborting')) and any(k == 'error' for k, _, _ in ex): return 'pass', msg
        # Tests of the formats of messages have no marked lines. That a macro of the test panicked is no error that rustc tells.
        if not lines and not free and 'it panicked: ' not in msg and line in lines_in_stderr(t): return ('weak' if MISSING.search(msg) else 'pass'), msg
        # The first line and the place of an error of rustc, whose annotation is at another part of it.
        if line in lines_in_stderr(t, file) and any(msg == m for _, _, m in errors): return 'pass', msg
        if any(msg.startswith(x) for x in without_a_line(t)): return 'pass', msg
        if free or not lines: return 'pass' if told_somewhere(msg, free, ex or []) else 'weak', msg
        return 'gap', msg
    if kind == 'error': return 'gap', msg
    if t.mode in ('check-pass', 'build-pass'): return 'pass', ''
    if A.cross: return 'pass', 'only compiled'
    if DANGER.search(t.src): return 'pass', 'only compiled'
    d = os.path.join(A.dir, 'run'); shutil.rmtree(d, ignore_errors=True); os.mkdir(d)
    env = dict(PATH='/usr/bin:/bin', HOME=d, TMPDIR=d, LANG='C.UTF-8')
    if 'only-nightly' in t.d: env['RUSTC_BOOTSTRAP'] = '1' # the real `test` crate takes it for a nightly one then
    env.update(variables(t, 'exec-env'))
    r, o, e = run([os.path.join(A.dir, 'prog')] + ' '.join(t.d['run-flags']).split(), d, 10, env)
    # Threads that wait by turning round use up the seconds that `LIMIT` gives sooner than time goes by.
    if r is None or t.mode != 'run-crash' and r in (-signal.SIGXCPU, -signal.SIGKILL): return 'wrong-run', 'hang'
    how = f'signal {-r}' if r < 0 else f'exit {r}'
    if t.mode == 'run-pass':
        if r: return 'wrong-run', how + ' ' + e.decode('utf-8', 'replace')[:100].replace('\n', ' ')
        if other_stdout(t, o): return 'wrong-run', 'stdout differs'
        if getattr(t, 'output', '') and not re.match(t.output.replace('\\r', '\r').replace('\\n', '\n'), o.decode('utf-8', 'replace')): return 'wrong-run', 'stdout differs: ' + repr(o[:60])
        return 'pass', ''
    want = int((t.d['failure-status'] or ['101'])[0])
    ok = r < 0 if t.mode == 'run-crash' else r == want if t.mode == 'run-fail' else r != 0
    if ok and other_stdout(t, o): return 'wrong-run', 'stdout differs'
    return ('pass', '') if ok else ('wrong-run', how)

def one(a):
    path, name = a
    if A.mutate: return mutant(path, name)
    try: revs = load(path, name).revs or [None]
    except Exception as e: return [(name, 'skip', f'cannot be read: {e}', None, [], None, None, None)]
    return [case(path, name, r) for r in revs]
UN = None
def mutant(path, name):
    """The test with a few tokens removed, doubled, swapped or replaced, or cut off: must end in a program or an error."""
    import random
    src = open(path, encoding='utf-8', errors='surrogateescape', newline='').read(); rnd = random.Random(f'{A.mutate} {name}')
    if len(src) > 100000: return []
    w = [t[1] for t in uf.tokens(src)]
    if len(w) < 3: return []
    for _ in range(rnd.choice((1, 1, 2, 4))):
        i, j, k = rnd.randrange(len(w)), rnd.randrange(len(w)), rnd.randrange(6)
        if k == 0: w[i] = ''
        elif k == 1: w[i] += ' ' + w[i]
        elif k == 2: w[i], w[j] = w[j], w[i]
        elif k == 3: w[i] = w[j]
        elif k == 4: w[i] = rnd.choice('( ) { } [ ] < > :: , ; = & * ! ? . .. | || => -> # $ - fn impl mut let match if self Self 0 1 _ \'a "s"'.split())
        elif rnd.random() < .2: w = w[:i + 1]
        else: w[min(i, j):min(i, j) + abs(i - j) % 9] = []
        if not w: return []
    text = ' '.join(w)
    p = os.path.join(A.dir, 'mutant.rs'); open(p, 'w', encoding='utf-8', errors='surrogateescape', newline='').write(text)
    kind, msg, line, *_ = compile_(None, p, [])
    if kind in ('crash', 'hang') and A.keep: shutil.copy(p, os.path.join(A.keep, name.replace('/', '_') + '.rs'))
    return [(name, {'ok': 'pass', 'error': 'pass', 'crash': 'wrong-crash', 'hang': 'wrong-hang'}[kind], msg, line, [], 'any', None, None)]
def case(path, name, rev):
    global UN
    UN = UN or features()
    t = load(path, name, rev)
    if A.kind == 'ui': t.mode = t.mode or 'check-fail'
    elif A.kind == 'crashes': t.mode = 'any'
    elif A.kind == 'dg': gcc(t)
    else:
        t.mode = t.mode or 'run-pass'; t.edition = '2021'
        if A.kind == 'miri': t.flags += ['--cfg', 'miri']
    t.need = set(); args = flags(t); gates(t, *UN)
    if t.mode == 'check-fail' and not any('--emit' in x for x in t.d['compile-flags']): args.append('--emit=metadata') # as compiletest does
    if t.d['aux-bin'] or t.d['aux-codegen-backend']: t.need.add('other crates (aux-build)')
    if 'needs-unwind' in t.d and not unwinds(): t.need.add('unwinding (catch_unwind, drops after a panic)')
    if t.mode == 'any':
        kind, msg, line, *_ = compile_(t, path, args)
        return t.name, {'ok': 'pass', 'error': 'pass', 'crash': 'wrong-crash', 'hang': 'wrong-hang'}[kind], msg, line, [], t.mode, t.edition, None
    if t.skip:
        # Any input must end in a program or an error: only that is checked.
        kind, msg, line, *_ = compile_(t, path, args)
        return (t.name, 'wrong-' + kind, msg, None, [], t.mode, t.edition, None) if kind in ('crash', 'hang') else (t.name, 'skip', t.skip, None, [], t.mode, t.edition, None)
    try: t.need |= uf.needs(t.src)
    except Exception as e: t.need.add(f'cannot be read: {e!r}')
    if not t.path.endswith('mod.rs') and re.search(r'^\s*(pub(\([^)]*\))? )?mod \w+;', t.src, re.M): t.need.add('modules in files')
    if any(x.startswith('flag ') for x in t.need): # not what the test is about without the flag
        kind, msg, line, *_ = compile_(t, path, args); t.where = (line, 0)
        st, msg = ('wrong-' + kind, msg) if kind in ('crash', 'hang') else ('gap', 'no such flag: ' + ' '.join(x for x in t.need if x.startswith('flag ')))
    else: st, msg = judge(t, path, args)
    both = messages.of_test(t, getattr(t, 'said', '')) if t.mode in ('check-fail', 'build-fail') and st != 'skip' else None
    if both and A.said: messages.keep(t, getattr(t, 'said', ''), os.path.join(A.said, t.name.replace('/', '.')))
    return t.name, st, msg, t.where[0], sorted(t.need), t.mode, t.edition, both

def gcc(t):
    """gccrs: DejaGnu comments."""
    s = t.src; t.edition = '2021'; do = re.search(r'dg-do\s+(\w+)', s)
    t.mode = 'check-fail' if re.search(r'dg-(error|excess-errors)|xfail', s) else 'run-pass' if do and do.group(1) == 'run' or '/execute/' in t.path else 'check-pass'
    m = re.search(r'dg-shouldfail', s); t.mode = 'run-fail' if m else t.mode
    m = re.search(r'dg-(?:additional-)?options\s+"([^"]*)"', s)
    if m and '-frust-compile-until' in m.group(1): t.skip = 'stops after a phase of gccrs'
    if 'xfail' in s and 'dg-error' not in s: t.skip = 'expected failure of gccrs'
    s2 = [];
    for n, l in enumerate(s.split('\n'), 1):
        for x in re.finditer(r'dg-error\s+"((?:[^"\\]|\\.)*)"(?:\s+"[^"]*"\s*(?:\{[^}]*(?:\{[^}]*\}[^}]*)*\})?\s*(\.?-?\d+|0))?', l):
            at = x.group(2); at = n if not at else n + int(at[1:]) if at.startswith('.') else int(at)
            s2.append((at, x.group(1)))
    out = re.findall(r'dg-output\s+"((?:[^"\\]|\\.)*)"', s); t.output = ''.join(out)
    global annotations; annotations = lambda src, rev, l=s2: ({a: [m for b, m in l if b == a] for a, _ in l if a > 0}, any(a <= 0 for a, _ in l))

def start(a):
    global A
    A = a; A.dir = os.path.join(A.tmp, f'w{os.getpid()}'); os.makedirs(A.dir, exist_ok=True)
    sys.dont_write_bytecode = True

# --- reports
def baseline_write(p, res, head):
    by = collections.defaultdict(lambda: collections.defaultdict(list))
    for n, st, *_ in res:
        if st != 'skip': d, _, f = n.rpartition('/'); by[st][d].append(f)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, 'w') as f:
        f.write(head)
        for st in sorted(by):
            f.write(f'= {st}\n')
            for d in sorted(by[st]): f.write(f'{d or "."}: {" ".join(sorted(by[st][d]))}\n')
def baseline_read(p):
    r, st = {}, None
    for l in open(p):
        if l.startswith('= '): st = l[2:].strip()
        elif l[0] != '#': d, _, fs = l.strip().partition(': '); r.update({(f'{d}/' if d != '.' else '') + f: st for f in fs.split()})
    return r

def bugs(a):
    start(a); k, bad, n = '', 0, 0
    for l in open(os.path.join(a.baseline, 'bugs.txt')):
        if l[0] == '=': k = l[2:].strip()
        if l[0] in '#=': continue
        name, want, code = l.rstrip('\n').split(' | ', 2); p = os.path.join(A.dir, name + '.rs'); open(p, 'w').write(code.replace('\\n', '\n')); n += 1
        got, msg, *_ = compile_(None, p, [])
        if got == 'ok' and not A.cross: r, *_ = run([os.path.join(A.dir, 'prog')], A.dir, 10); got = 'run' if r == 0 else f'exit {r}'
        got = {'error': 'rej', 'ok': 'run'}.get(got, got)
        if got != want: bad += 1; print(f'{k}: {name}: wanted {want}, got {got} {msg}')
    print(f'{n - bad} of {n} are right now')

def probes():
    """The features whose probe the compiler rejects."""
    miss, why = set(), {}
    for name, group, _, probe in uf.F:
        if probe is None: miss.add(name); why[name] = 'no probe'; continue
        p = os.path.join(A.dir, 'probe.rs'); open(p, 'w').write(probe)
        k, msg, *_ = compile_(None, p, [])
        if k == 'ok' and not A.cross:
            r, *_ = run([os.path.join(A.dir, 'prog')], A.dir, 10)
            if r != 0: k, msg = 'bad', f'exit {r}'
        if k != 'ok': miss.add(name); why[name] = f'{k}: {msg}'
    return miss, why

def greedy(tests, miss, n, title, free=()):
    """In which order to do the missing features so that most tests become possible early. Counts tests, all of whose needs are there."""
    group = {x[0]: x[1] for x in uf.F}
    left = [frozenset(x for x in t if (x in miss or x not in uf.KNOWN) and x not in free) for t in tests]
    done, out = set(), []; ready = sum(not s for s in left); alone = collections.Counter(next(iter(s)) for s in left if len(s) == 1); some = collections.Counter(x for s in left for x in s)
    print(f'\n{title}: {len(left)} tests, {ready} need nothing that is missing\n  step  +tests  total  alone  used by  feature')
    while len(out) < n:
        gain = collections.Counter()
        for s in left:
            s = s - done
            if s: gain_ = 1.0 / len(s) ** 3; [gain.update({x: gain_}) for x in s]
        if not gain: break
        b = gain.most_common(1)[0][0]; done.add(b); now = sum(not (s - done) for s in left); out.append(b)
        print(f'  {len(out):4}  {now - ready:6}  {now:5}  {alone[b]:5}  {some[b]:7}  {b} [{group.get(b, "-")}]'); ready = now
    return out

def main():
    global A
    p = argparse.ArgumentParser(formatter_class=argparse.RawDescriptionHelpFormatter, description=__doc__, usage=argparse.SUPPRESS)
    p.add_argument('--cc', required=True); p.add_argument('--cc-args', default=''); p.add_argument('--rust', default=None)
    p.add_argument('-j', type=int, default=4 if sys.platform == 'darwin' else 16); p.add_argument('--suite', default='ui'); p.add_argument('--target'); p.add_argument('--tmp', default=os.path.join(ROOT, 'target/upstream/tmp'))
    for x in ('update', 'next', 'rustc', 'bugs'): p.add_argument('--' + x, action='store_true')
    p.add_argument('--show', action='append', default=[]); p.add_argument('--json'); p.add_argument('--said', help='a directory for what our compiler says of each test that is compared with rustc, in the form of the .stderr'); p.add_argument('--mutate'); p.add_argument('--keep'); p.add_argument('--baseline', default=os.path.join(ROOT, 'tests/upstream')); p.add_argument('--steps', type=int, default=40); p.add_argument('filter', nargs='*')
    a = p.parse_args(); a.rust = a.rust or tests_of_rustc(); a.cc, a.tmp, a.rust, a.cc_args = os.path.abspath(a.cc), os.path.abspath(a.tmp), os.path.abspath(a.rust), a.cc_args.split()
    if a.keep: a.keep = os.path.abspath(a.keep); os.makedirs(a.keep, exist_ok=True)
    a.cross = bool(a.target); a.target = a.target or ('aarch64-apple-darwin' if sys.platform == 'darwin' else 'x86_64-unknown-linux-gnu')
    a.tmp = os.path.join(a.tmp, f'run{os.getpid()}')
    try:
        a.lib = helpers(a)
        images(a)
        if a.bugs: return bugs(a)
        for s in a.suite.split(','): suite(a, s)
    finally: shutil.rmtree(a.tmp, ignore_errors=True)

MACRO_CRATE = """#![feature(proc_macro_quote)]
extern crate proc_macro;
#[proc_macro]
pub fn a(_: proc_macro::TokenStream) -> proc_macro::TokenStream { proc_macro::quote!(1) }
"""

def images(a):
    """Has the compiler make its images of the real library now.

    They are larger than what a test may write, and take longer than one may run.
    """
    folder = os.path.join(a.tmp, 'images')
    os.makedirs(folder, exist_ok=True)
    source = os.path.join(folder, 'a.rs')
    target = ['--target', a.target] if a.cross else []
    # Each kind of program needs images that the others do not.
    kinds = [
        ([], 'fn main() {}'),
        (['-O'], 'fn main() {}'),
        (['--test'], ''),
        (['--crate-type', 'proc-macro'], MACRO_CRATE),
    ]
    for args, text in kinds:
        with open(source, 'w') as f:
            f.write(text)
        command = [a.cc, source, '-o', os.path.join(folder, 'a')] + target + a.cc_args + args
        r = subprocess.run(command, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, timeout=300)
        if r.returncode:
            message = r.stderr.decode('utf-8', 'replace')[:300]
            print('images of the real library:', args, message, file=sys.stderr)

def examples(a, top):
    """The examples in Markdown files (the Reference), as rustdoc tests them, written to files of their own."""
    out = os.path.join(a.tmp, 'examples')
    for p in glob.glob(glob.escape(top) + '/**/*.md', recursive=True):
        for n, m in enumerate(re.finditer(r'^( *)(?:> )?```rust([^\n]*)\n(.*?)^ *(?:> )?```', open(p, errors='replace').read(), re.M | re.S)):
            how = set(re.findall(r'\w+', m.group(2)))
            if 'ignore' in how: continue
            code = [re.sub(r'^\s*#(?: |$)', '', re.sub('^> ?', '', l[len(m.group(1)):])).replace('##', '#', 1) for l in m.group(3).split('\n')]
            head = [l for l in code if l.startswith('#![')]; code = '\n'.join(l for l in code if not l.startswith('#!['))
            if not re.search(r'\bfn\s+main\b', code): code = 'fn main() {\n' + code + '\n}\n'
            f = os.path.join(out, os.path.relpath(p, top)[:-3], f'{n:03}.rs'); os.makedirs(os.path.dirname(f), exist_ok=True)
            open(f, 'w').write('\n'.join([f'//@ {"check-fail" if "compile_fail" in how else "check-pass" if "no_run" in how else "run-fail" if "should_panic" in how else "run-pass"}'] + head) + '\n' + code)
    return out

LOG = 'time commit commit_time branch source system suite options files tests relevant pass percent wrong_accept wrong_run wrong_crash gap weak filter'.split()

def log(a, label, files, tests, count, rel, ok):
    """Adds a line for this run to $UPSTREAM_LOG or upstream-runs.tsv in the main checkout, see tools/upstream_log.py. $UPSTREAM_COMMIT: `HASH TIME BRANCH` of
    the compiler, if it was not made from this tree. A hash with `+`: from a tree with changes."""
    git = lambda *c: subprocess.run(['git', '-C', ROOT, *c], capture_output=True, text=True, check=True).stdout.strip()
    if a.mutate: return
    sha, when, branch = (os.environ.get('UPSTREAM_COMMIT') or '').split(' ') if os.environ.get('UPSTREAM_COMMIT') else (git('rev-parse', 'HEAD')[:12] + ('+' if git('status', '--porcelain', '--untracked-files=no', 'core') else ''), git('log', '-1', '--format=%cI'), git('rev-parse', '--abbrev-ref', 'HEAD'))
    p = os.environ.get('UPSTREAM_LOG') or os.path.join(os.path.dirname(git('rev-parse', '--path-format=absolute', '--git-common-dir')), 'upstream-runs.tsv')
    row = [re.sub(r'(\d\d)$', r':\1', time.strftime('%Y-%m-%dT%H:%M:%S%z')), sha, when, branch, 'run', sys.platform, label, options(a), files, tests, rel, ok, f'{100 * ok / max(1, rel):.2f}', count['wrong-accept'], count['wrong-run'], count['wrong-crash'], count['gap'], count['weak'], ','.join(a.filter) or '-']
    new = not os.path.exists(p)
    # One write: runs at the same time do not mix their lines.
    with open(p, 'a') as f: f.write(('\t'.join(LOG) + '\n' if new else '') + '\t'.join(map(str, row)) + '\n')

# How `judge` decides, for the chart: with the same compiler, other rules give other numbers. 2: places of errors without one place (E0282.., recursion limit), codes for some
# syntax errors, no files of `compiletest-ignore-dir`; 3: tests with `--test` run, and what a test prints is compared after its `normalize-stdout`; 4, with the real library: tests with crates of macros are built;
# 5, with either library: an error without a place, or in a test without marked lines, counts if its message is one of rustc's (39 tests more), and options with levels of lints are passed on;
# 6: a crate that a test needs gets those built before it only if it names them, and one of the same name as an earlier one replaces that;
# 7: an error without a place counts if it has the text of a `//~? ERROR` in it or begins with a message of rustc's, before it had to be equal; codes for two more of our messages about paths;
# 8: the code E0753 for our message about inner doc comments.
# 9: in a test, or a revision of it, without marked lines, one that an error of its .stderr names.
# 10: an error of ours at a place, where the test names it without one (`without_a_line`), counts.
RULES = 'rules10'


def tests_of_rustc():
    """The folder with the tests of the version of rustc that we compare with."""
    command = [sys.executable, os.path.join(ROOT, 'tools/rusttests.py')]
    return subprocess.run(command, capture_output=True, text=True, check=True).stdout.strip()


def tests_version(a):
    """For the log: `tests-1.100.1` from a folder `1.100.1` or `rust-1.100.1`."""
    return 'tests-' + os.path.basename(a.rust).removeprefix('rust-')


def options(a): return ','.join(['std-real'] + ['helpers'] * bool(a.lib) + [RULES, tests_version(a)])

def helpers(a):
    """Options for `librust_test_helpers.a`, the C fns that tests of extern fns call, made with the C compiler that is there."""
    c, d = os.path.join(a.rust, 'tests/auxiliary/rust_test_helpers.c'), os.path.join(a.tmp, 'lib')
    if a.cross or not os.path.exists(c) or not shutil.which('cc'): return []
    os.makedirs(d); o = os.path.join(d, 'helpers.o')
    ok = subprocess.run(['cc', '-O1', '-w', '-c', c, '-o', o], capture_output=True).returncode == 0 and subprocess.run(['ar', 'rcs', os.path.join(d, 'librust_test_helpers.a'), o], capture_output=True).returncode == 0
    return ['-L', 'native=' + d] if ok else []
def warm(a):
    """The images of the real std are made here, before the tests: one that has to make them runs into `LIMIT`, and each after it, and what they leave fills the disk."""
    os.makedirs(a.tmp, exist_ok=True); f = os.path.join(a.tmp, 'warm.rs'); open(f, 'w').write('fn main() {}\n')
    for o in [], ['-O']:
        r = subprocess.run([a.cc, *a.cc_args, *o, f, '-o', f[:-3]], capture_output=True, text=True, timeout=300)
        if r.returncode: sys.exit(f'upstream.py: no images of the real std, {a.cc} ended with {r.returncode} (below 0: killed by that signal): ' + r.stderr[:600])
def hung(result):
    return result[1] == 'wrong-hang' or result[1] == 'wrong-run' and result[2].endswith('hang')
def again(a, files, results):
    """Tests that ran out of time once more, one after the other and with ten times the limit: a machine that is busy does not change the counts."""
    names = {r[0].partition('#')[0] for r in results if hung(r)}
    if not names: return results
    patient = argparse.Namespace(**{**vars(a), 'patience': 10})
    with multiprocessing.get_context('fork').Pool(1, start, (patient,)) as pool:
        second = {r[0]: r for l in pool.map(one, [f for f in files if f[1] in names]) for r in l}
    print(f'  out of time: {sum(map(hung, results))}, alone and with more time still: {sum(hung(second[r[0]]) for r in results if hung(r))}')
    return [second[r[0]] if hung(r) else r for r in results]
def suite(a, s):
    places = dict(ui='tests/ui', crashes='tests/crashes', miri='src/tools/miri/tests/pass', cranelift='compiler/rustc_codegen_cranelift/example', gcc='compiler/rustc_codegen_gcc/tests/run')
    top = os.path.join(a.rust, places[s]) if s in places else os.path.abspath(s); a.kind = s if s in ('ui', 'crashes', 'miri') else 'run' if s in places else 'dg'
    label = s if s in places else 'gccrs' if 'gcc/testsuite' in top else 'reference' if glob.glob(top + '/**/*.md', recursive=True) else os.path.basename(top)
    if label == 'reference': top, a.kind = examples(a, top), 'run'
    fs = sorted((p, os.path.relpath(p, top)[:-3]) for p in glob.glob(glob.escape(top) + '/**/*.rs', recursive=True) if '/auxiliary/' not in p)
    # As compiletest does: files of modules that other tests load.
    off = tuple(os.path.dirname(p) + '/' for p in glob.glob(glob.escape(top) + '/**/compiletest-ignore-dir', recursive=True))
    fs = [f for f in fs if not f[0].startswith(off)]
    fs = [f for f in fs if not a.filter or any(x in f[1] for x in a.filter)]
    warm(a)
    t0 = time.time()
    with multiprocessing.get_context('fork').Pool(a.j, start, (a,)) as pool:
        res = sorted((x for l in pool.imap_unordered(one, fs, 16) for x in l), key=lambda x: x[0])
        miss, why = pool.apply(probes)
    res = again(a, fs, res)
    # `gap` without a missing feature in sight
    res = [(n, 'reject' if st == 'gap' and mode not in ('check-fail', 'build-fail') and not any(x in miss or x not in uf.KNOWN for x in need) else st, msg, line, need, mode, ed, both) for n, st, msg, line, need, mode, ed, both in res]
    res = [(r[0], 'known-size', *r[2:]) if r[0] in KNOWN_SIZE and r[1] == 'wrong-run' and '101' in r[2] else r for r in res]
    count = collections.Counter(r[1] for r in res)
    print(f'{label}: {len(fs)} files, {len(res)} tests in {time.time() - t0:.0f} s')
    good = ('run-pass', 'build-pass', 'check-pass', 'run-fail', 'run-crash', 'run-fail-or-crash')
    cols = collections.Counter((r[1], 'must compile' if r[5] in good else 'must be rejected' if r[5] else '') for r in res)
    print(f'  {"":14} {"all":>6} {"must compile":>13} {"must be rejected":>17}')
    for st, n in sorted(count.items()): print(f'  {st:14} {n:6} {cols[st, "must compile"]:13} {cols[st, "must be rejected"]:17}')
    rel = [r for r in res if r[1] != 'skip']; ok = sum(r[1] == 'pass' for r in rel)
    print(f'  relevant {len(rel)}, pass {ok} = {100 * ok / max(1, len(rel)):.1f}%')
    if s == 'ui' and not (a.filter or a.cc_args or a.cross or a.mutate):
        for measure, rows in ('ui', rel), ('ui-valid', [r for r in rel if r[5] in good]), ('ui-refused', [r for r in rel if r[5] and r[5] not in good]):
            scoreboard.tell(a.cc, measure, sum(r[1] == 'pass' for r in rows), len(rows))
    try: log(a, label, len(fs), len(res), count, len(rel), ok)
    except Exception as e: print(f'not written to the log: {e}', file=sys.stderr) # the results matter more
    scores = message_scores(s, res)
    if scores: print('  ' + messages.report(scores))
    norm = lambda m: re.sub(r'`[^`]*`', '`..`', m)
    if not a.show:
        for st, title in (('skip', 'not relevant'), ('gap', 'messages of missing features'), ('reject', 'rejected, reason unknown')):
            c = collections.Counter((re.sub(r'(nightly): .*', r'\1 feature', r[2]) if st == 'skip' else norm(r[2].split('  || ')[-1])) for r in res if r[1] == st)
            print(f'\n{title}:'); [print(f'  {n:6}  {m}') for m, n in c.most_common(25)]
    for r in res:
        if any(r[1].startswith(x) for x in a.show):
            extra = rustc(a, top, r) if a.rustc and r[1].startswith('wrong') else ''
            print(f'{r[1]:12} {r[0]}:{r[3] or ""}  {r[2]}{extra}' + (f'  needs {[x for x in r[4] if x in miss or x not in uf.KNOWN]}' if r[1] == 'gap' else ''))
    if a.next:
        good_ = [(r[4], r) for r in res if r[5] in good and r[1] != 'skip']
        print(f'\n{len(miss)} of {len(uf.F)} known features are missing.')
        wrongly = collections.Counter(x for r in res if r[1] == 'pass' and r[5] in good for x in r[4] if x in miss)
        if wrongly: print('  seen in tests that pass, so the pattern or the probe is too coarse:', dict(wrongly.most_common(12)))
        lib = {x[0] for x in uf.F if x[1] in ('lib', 'macro') or x[0].startswith('derive(')}
        greedy([t for t, r in good_ if r[5].startswith('run')], miss, a.steps, 'Tests that run')
        greedy([t for t, _ in good_], miss, a.steps, 'All that must compile')
        greedy([t for t, _ in good_], miss, a.steps, 'The same, if the whole library were there', lib)
    if a.json: json.dump(dict(results=res, missing=why), open(a.json, 'w'))
    if a.mutate: return
    p = os.path.join(a.baseline, label + '-real.txt') # with the real library, unlike those before it
    if a.update:
        baseline_write(p, res, f'# {label}: status of each test for tools/upstream.py, written by --update{" with helpers" if a.lib else ""} {RULES}, {tests_version(a)}, target {a.target}. Tests that are not here are not relevant (skip).\n# {dict(sorted(count.items()))}\n'); print('written', p)
    elif os.path.exists(p):
        old, rank = baseline_read(p), {'pass': 2, 'weak': 1}
        said = re.search(r'\btests-[\w.]+\w', open(p).readline())
        if said and said.group() != tests_version(a): print(f'\nThe baseline is from {said.group()}, these are {tests_version(a)}: tests that rustc changed differ, too (tools/newrust.py VERSION --ui tells them apart).')
        for title, f in (('worse', lambda x, y: rank.get(y, 0) < rank.get(x, 0) or y.startswith('wrong') and not x.startswith('wrong')), ('better', lambda x, y: rank.get(y, 0) > rank.get(x, 0) or x.startswith('wrong') and not y.startswith('wrong'))):
            l = [(r[0], old.get(r[0], 'gap'), r[1], r[2]) for r in res if f(old.get(r[0], 'gap'), r[1])]
            print(f'\n{title} than the baseline: {len(l)}'); [print(f'  {n}: {x} -> {y}  {m[:120]}') for n, x, y, m in l[:300]]

    if scores: compare_messages(a, os.path.join(a.baseline, label + '-messages.txt'), scores)

def message_scores(suite_name, res):
    """{test: how close our errors are to rustc's}, without the tests that are not for us."""
    if suite_name != 'ui': return {}
    import triage
    ignored = set().union(*(c.tests for c in triage.read_file(triage.FILE).values() if c.verdict == 'ignore'))
    return {r[0]: messages.score(*r[7]) for r in res if r[7] and r[0] not in ignored}
def compare_messages(a, path, scores):
    if a.update:
        head = f'# How much of our errors is as in rustc\'s .stderr, tools/messages.py, written by --update {tests_version(a)}.\n# {messages.report(scores)}\n'
        baseline_write(path, scores.items(), head); print('written', path)
    elif os.path.exists(path):
        lost, won = messages.changes(baseline_read(path), scores)
        print(f'\nmessages less like rustc\'s: {len(lost)}, more: {len(won)}')
        for test, old, new in lost[:100]: print(f'  {test}: {old} -> {new}')

def rustc(a, top, r):
    name, _, rev = r[0].partition('#'); f = os.path.join(top, name + '.rs'); d = os.path.join(a.tmp, 'rustc'); os.makedirs(d, exist_ok=True)
    for ed in dict.fromkeys(['2021', r[6] or '2021']):
        p = subprocess.run(['timeout', '30', 'rustc', '--edition', ed, '-Awarnings', '-o', d + '/x'] + (['--cfg', rev.replace('-', '_')] if rev else []) + [f], capture_output=True, text=True, cwd=d, env=dict(os.environ, RUSTC_BOOTSTRAP='1'))
        m = re.search(r'^error.*', p.stderr, re.M)
        said = f'   [rustc {ed}: ' + (m.group()[:140] if m else 'accepts' if p.returncode == 0 else f'exit {p.returncode}')
        if m is None: break
    return said + ']'

if __name__ == '__main__': main()
