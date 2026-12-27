"""units.py MINIGEN OUT N LINES : N generated units of about LINES lines: OUT/one.rs has them as modules, OUT/plan as crates. Each unit also uses the 3 before it."""
import sys,re,os,subprocess
gen,out,n,lines=sys.argv[1],sys.argv[2],int(sys.argv[3]),sys.argv[4]; J='\x1f'; os.makedirs(out+'/o',exist_ok=True)
U=[]
for i in range(n):
    t=subprocess.run([gen,'--profile','real','--seed',str(100+i),'--lines',lines],capture_output=True,text=True,check=True).stdout
    assert re.search(r'^(?:pub )?fn main\(\)',t,re.M); t=re.sub(r'^(?:pub )?fn main\(\)','pub fn run()',t,flags=re.M); U.append(t)
up=(lambda i:sorted({max(0,(i-d)//4) for d in(1,2,3) if i>=d})) if len(sys.argv)>5 else (lambda i:[i-d for d in(1,2,3) if i>=d])
def link(i,p): return f'\npub fn chain(x: u64) -> u64 {{ x ^ {i}'+''.join(f' ^ {p}u{k}::hide({k}).wrapping_add(if x > 1 << 60 {{ {p}u{k}::chain(x >> 1) }} else {{ 0 }})' for k in up(i))+' }\n'
# one crate
def inner(t,i): return re.sub(r'\bcrate::',f'crate::u{i}::',t)
main='fn main() {'+''.join(f' {{p}}u{i}::run(); {{p}}print_({{p}}u{i}::chain({i}));' for i in range(n))+' }\n'
pr='fn print_(x: u64) { println!("{x}") }\n'
one='#![allow(warnings)]\n'+''.join(f'pub mod u{i} {{\n{inner(t,i)}{link(i,"crate::")}}}\n' for i,t in enumerate(U))+pr+main.replace('{p}','').replace('{{','{').replace('}}','}')
open(out+'/one.rs','w').write(one)
def call(k,needs,name,f,lib,ex): return J.join([k,' '.join(map(str,needs)),'--crate-name',name,'--edition=2021',f,'--crate-type','lib' if lib else 'bin','--emit=metadata,link' if lib else '--emit=link','--out-dir',out+'/o','-C','metadata='+name,*(['-C','extra-filename=-'+name] if lib else []),*[a for e in ex for a in('--extern',f'{e}={out}/o/lib{e}-{e}.rmeta')],'\x1d'+out])+'\n'
def put(name,t): os.makedirs(f'{out}/{name}',exist_ok=True); open(f'{out}/{name}/lib.rs','w').write(t); return f'{out}/{name}/lib.rs'
P=[call('L',up(i),f'u{i}',put(f'u{i}','#![allow(warnings)]\n'+t+link(i,'')),True,[f'u{k}' for k in up(i)]) for i,t in enumerate(U)]
P.append(call('P',range(n),'prog',put('prog','#![allow(warnings)]\n'+pr+main.replace('{p}','').replace('{{','{').replace('}}','}')),False,[f'u{i}' for i in range(n)]))
open(out+'/plan','w').write(''.join(P)); open(out+'/plan1','w').write(call('P',[],'one',put('one','') and out+'/one.rs',False,[]))
print(n,'units,',len(one),'bytes,',one.count('\n'),'lines')
