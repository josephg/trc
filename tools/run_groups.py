"""run_groups.py COMPILER [DIR..]: compiles and runs the tests in tests/run*/ (or in these folders) and groups what goes wrong by its first
words, the largest group first, each with the names of its tests and one backtrace. A quick look while much is broken, no gate: outputs are not
compared, and flags that a test asks for are not given (tests/target.sh does both). Programs go to ./o. J: how many at once; NAMES: how many
names of each group (4), 0 for all; BT: lines of the backtrace (7)."""
import sys,os,glob,subprocess,collections,re
from concurrent.futures import ThreadPoolExecutor
cc=os.path.abspath(sys.argv[1]); dirs=sys.argv[2:] or [d for d in sorted(glob.glob('tests/run*')) if 'freebsd' not in d and 'files' not in d and d!='tests/run_c']
fs=[f for d in dirs for f in sorted(glob.glob(d+'/*.rs'))]
env=dict(os.environ,RUST_BACKTRACE='1',RUSTC_BOOTSTRAP='1')
def one(f):
    out='o/'+f.replace('/','_')[:-3]
    try: r=subprocess.run([cc,f,'--edition','2021','-o',out],capture_output=True,text=True,errors='replace',env=env,timeout=60)
    except subprocess.TimeoutExpired: return f,'compiler hangs',''
    if r.returncode: 
        m=re.search(r'^(error.*|.*panicked at.*\n.*|internal.*)',r.stderr,re.M); return f,'compile: '+(m[0] if m else r.stderr[:200]),r.stderr
    exp=re.search(r'should.panic|//@? *exit',open(f).read(3000))
    try: r=subprocess.run([out],capture_output=True,text=True,errors='replace',env=env,timeout=30)
    except subprocess.TimeoutExpired: return f,'program hangs',''
    if r.returncode and not exp:
        m=re.search(r"derust can't compile this yet.*|panicked at.*\n.*",r.stderr); return f,'run: %d '%r.returncode+(m[0] if m else r.stderr[:100]),r.stderr
    return f,None,''
os.makedirs('o',exist_ok=True)
with ThreadPoolExecutor(int(os.environ.get('J','8'))) as ex: res=list(ex.map(one,fs))
bad=[r for r in res if r[1]]
print(f"{len(fs)} tests, {len(bad)} bad")
g=collections.defaultdict(list)
for f,w,e in bad: g[re.sub(r"`[^`]*`|\d+",'_',w)[:150]].append((f,w,e))
for k,l in sorted(g.items(),key=lambda x:-len(x[1])):
    print(f"\n{len(l)} {l[0][1][:260]}".replace('\n',' | ')); print('   ',' '.join(x[0][6:] for x in l[:int(os.environ.get('NAMES','4')) or None]))
    bt=[x for x in l[0][2].split('\n') if re.match(r' +\d+: ',x) and not re.search(r'core::ops|std::panick|internal|core::panicking|closure#|std::sys|guard|heap::|rust_begin|do_call|catch_unwind|call_once|unwind_safe',x)]
    print('\n'.join('       '+x.strip()[:110] for x in bt[:int(os.environ.get('BT','7'))]))
    if not bt: print('\n'.join('       '+x[:150] for x in l[0][2].split('\n')[1:7]))
