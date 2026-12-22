import re,subprocess,random,os
import sys; D=sys.argv[1]
st=[];out=[]
for l in open('big.rs'):
    if l[0] in ' /\n': continue
    s=l.rstrip()
    m=re.match(r'pub mod (\w+) \{',s)
    if s.startswith('pub fn run_all('): out.append('::'.join(x for x in st if x))
    if s.startswith('}'): st.pop()
    if s.endswith('{'): st.append(m[1] if m else '')
random.seed(3); random.shuffle(out); open('mods','w').write('\n'.join(out))
for n in (1,8,20,50,60,70,90):
    open('t.rs','w').write('fn main() { let seed = big::hide(1);\n'+''.join(f'    big::{p}::run_all(seed);\n' for p in out[:n])+'}\n')
    r=subprocess.run([D,'t.rs','-o','t','--dep','libbig.img'],capture_output=True,text=True,env=dict(os.environ,SUBT='1'),timeout=30)
    print(n,[x for x in r.stderr.splitlines() if 'instances,' in x or 'error' in x][:2])
