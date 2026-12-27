"""merge.py NAME PROGRAM : all crates below a program of a plan, rewritten as modules of a single crate, in /scratch/dbdesign/merged/NAME.
Macro crates stay outside: they are other programs. Prints nothing if all went well; args.json has the flags."""
import sys,os,re,shutil,json,collections
B='/scratch/dbdesign/'; name,prog=sys.argv[1:3]; O=f'{B}merged/{name}/'
C=[]
for l in open(f'{B}world/{name}.plan').read().split('\n'):
    if '--crate-name' not in l: continue
    p=l.split('\x1d'); w=p[0].split('\x1f'); opt=lambda k:[w[i+1] for i,x in enumerate(w) if x==k]
    env=dict(re.findall('(?:^|[\x1e\x1f\x1d])([A-Z][A-Z_0-9]*)=([^\x1d\x1e\x1f]*)',l))
    x=dict(name=opt('--crate-name')[0],types=opt('--crate-type'),cfg=opt('--cfg'),ext=opt('--extern'),src=next(a for a in w if a.endswith('.rs')),w=w,env=env)
    x['meta']=next((a.split('=',1)[1] for a in w if a.startswith('metadata=')),''); x['extra']=next((a.split('=',1)[1] for a in w if 'extra-filename=' in a),'')
    x['ed']=next((a[-4:] for a in w if a.startswith('--edition')),'2015'); x['out']=opt('--out-dir')[0]; x['cwd']=p[1].split('\x1e')[0].split('\x1f')[0]; x['src']=os.path.join(x['cwd'],x['src']); C.append(x)
def find(e):
    d=os.path.dirname(e.split('=',1)[1]) if '=' in e else None
    f=os.path.basename(e)
    return next((x for x in C if x['out']==d and re.match('lib'+x['name']+r'[-.]',f)),None)
main=[x for x in C if x['name']==prog and x['types'] in(['bin'],['proc-macro'])][-1]; PM=main['types']==['proc-macro']
if PM: O=f'{B}merged/{prog}/'
need=[]; macros=[]
def visit(x):
    if x in need: return
    x['deps']={}
    for e in x['ext']:
        d=find(e)
        if d is None: assert e=='proc_macro',e; continue
        x['deps'][e.split('=')[0]]=d
        if 'proc-macro' in d['types']:
            if d not in macros: macros.append(d)
        else: visit(d)
    need.append(x)
visit(main)
seen=collections.Counter()
for x in need: seen[x['name']]+=1; x['mod']='k_'+x['name']+('' if seen[x['name']]==1 else str(seen[x['name']]))
if PM: main['mod']=''
shutil.rmtree(O,ignore_errors=True); os.makedirs(O)
TOK=re.compile(r'''(?P<s>//[^\n]*|/\*(?:[^*]|\*(?!/))*\*/|b?r(\#*)".*?"\2|[bc]?"(?:\\.|[^"\\])*"|b?'(?:\\.[^']*|[^\\'])'(?!\w))|(?P<w>r\#\w+|\$?\w+)|(?P<p>::|\s+|.)''',re.S)
def split(t): return [(m.lastgroup if m.lastgroup!='2' else 's',m.group(0)) for m in TOK.finditer(t)]
for x in need:
    d=os.path.dirname(x['src']); x['dir']=O+(x['mod'] or 'src'); shutil.copytree(d,x['dir'],ignore=lambda a,l:['bin'] if a==d and x['types']!=['bin'] else [])
    if os.path.isdir(x['env'].get('OUT_DIR','')): shutil.copytree(x['env']['OUT_DIR'],x['dir']+'/out_dir'); x['env']['OUT_DIR']=x['dir']+'/out_dir'
    x['files']=[os.path.join(r,f) for r,_,l in os.walk(x['dir']) for f in l if f.endswith('.rs')]
    x['mac']=set(); x['alias']={}
    for f in x['files']:
        for m in re.finditer(r'extern crate (std|alloc|core) as (\w+);',open(f).read()): x['alias'].update({m[2]:m[1]} if m[2]!='std' else {})
        for m in re.finditer(r'#\[macro_export[^\]]*\]\s*(?:#\[[^\n]*\]\s*|//[^\n]*\s*)*macro_rules!\s*(\w+)',open(f).read()): x['mac'].add(m[1])
def rewrite(x,t):
    return rewrite_(x,t).replace('crate::::','crate::').replace('$crate::::','$crate::') if x['mod'] else rewrite_(x,t).replace('crate::::','crate::')
def rewrite_(x,t):
    T=split(t); out=[]; me=x['mod']; st=[]; own=set(re.findall(r'\bmod\s+(\w+)',t))
    def nxt(i,n=1):
        while True:
            i+=1
            if i>=len(T): return i,''
            if T[i][1].isspace() or T[i][0]=='s' and T[i][1][:2] in('//','/*'): continue
            n-=1
            if n==0: return i,T[i][1]
    def prv(k=1):
        for a in reversed(out):
            if a.strip() and a[:2] not in('//','/*'):
                k-=1
                if k==0: return a.strip()
        return ''
    i=0
    while i<len(T):
        k,s=T[i]
        if s=='{': st.append(prv()=='::' or bool(st and st[-1] and prv() in(',','{')))
        if s=='}' and st: st.pop()
        if k=='w' and s=='gen' and x['ed']!='2024': s='r#gen'
        if k=='w' and s in x.get('alias',{}) and prv()!='as': s=x['alias'][s]
        if k=='w':
            j,a=nxt(i)
            if s in('crate','$crate'):
                if a=='::':
                    b=nxt(j)[1]
                    if b=='{':
                        q=nxt(j)[0]; g=''
                        while T[q][1]!='}': q+=1; g+=T[q][1] if T[q][1]!='}' else ''
                        l=[a.strip() for a in g.split(',') if a.strip()]
                        if '{' not in g and any(a in x['mac'] for a in l):
                            if not all(a in x['mac'] for a in l):
                                m=[a for a in l if a in x['mac']]; o=[a for a in l if a not in m]
                                out.append(f'{s}::{{{",".join(m)}, {me}::{{{",".join(o)}}}}}'); i=q+1; continue
                            out.append(s); i+=1; continue
                    out.append(s if b in x['mac'] else f'{s}::{me}')
                elif prv()=='(' or prv()=='extern' or prv()=='in': out.append(s)
                else: out.append(f'{s}::{me}' if me and s=='$crate' or prv() in('use','{',',') else s)
                i+=1; continue
            if s=='feature' and a=='=' :
                q=nxt(j)[0]; out.append(f'feature = "{x["mod"]}/'+T[q][1][1:]); i=q+1; continue
            if s in x['deps'] and not (st and st[-1]) and (s not in own or prv()=='::' or prv()=='crate') and prv() not in('.','fn','mod','let','struct','$','as','for') :
                e=x['deps'][s]; before=prv(); glob= before=='::' and not re.match(r'[\w>]',prv(2) or ' ') or before=='::' and prv(2) in('use','in','pub','as','for','impl','dyn','return','mut','where','unsafe')
                if e in macros: out.append(s); i+=1; continue
                if before=='crate' and prv(2)=='extern':
                    # extern crate a as b;
                    while out[-1].strip()!='extern': out.pop()
                    out.pop(); out.append(f'use crate::{e["mod"]}'+('' if a=='as' else f' as {s}')); i+=1; continue
                if a=='::' and (before!='::' or glob):
                    if glob:
                        while out[-1]!='::': out.pop()
                        out.pop()
                        if out and re.match(r'\w',out[-1][-1:]): out.append(' ')
                    b=nxt(j)[1]; out.append('crate' if b in e['mac'] else f'crate::{e["mod"]}'); i+=1; continue
                if before in('use',) and a in(';','as'): out.append(f'crate::{e["mod"]}'+('' if a=='as' else f' as {s}')); i+=1; continue
        out.append(s); i+=1
    return ''.join(out)
KEEP=re.compile(r'#!\[(?:cfg_attr\((?:[^\[\]]|\[[^\]]*\])*\)|(?:[^\[\]"]|"(?:\\.|[^"\\])*"|\[[^\]]*\])*)\]')
for x in need:
    for f in x['files']:
        t=open(f).read()
        if x['env'].get('OUT_DIR'): t=t.replace('env!("OUT_DIR")',json.dumps(x['env']['OUT_DIR']))
        t=re.sub(r'(?<!option_)env!\("(CARGO_PKG_\w+)"\)',lambda m:json.dumps(x['env'].get(m[1],'')),t)
        t=rewrite(x,t)
        if os.path.basename(f)==os.path.basename(x['src']) and os.path.dirname(f)==x['dir']: t=KEEP.sub('',t) if x['mod'] else re.sub(r'#!\[(?:forbid|deny|warn)[^\]]*\]','',t); t=re.sub(r'^(\s*)mod (\w+)',r'\1pub(crate) mod \2',t,flags=re.M); x['root']=os.path.relpath(f,O); t+=''.join(f'\n#[allow(unused_imports)] pub use crate::{m};' for m in sorted(x['mac']) if re.search(r'\n(?:\s*#\[[^\n]*\n)*#\[macro_export[^\]]*\]\s*(?:#\[[^\n]*\]\s*|//[^\n]*\s*)*macro_rules!\s*'+m+r'\b',''.join(open(g).read() for g in x['files'])))
        t=re.sub(r'(?<!unsafe )\bextern\s+("(?:C|system|C-unwind)")\s*\{',r'unsafe extern \1 {',t)
        # What a derive makes names the crate that it belongs to.
        for n,d in x['deps'].items():
            if d not in macros and any(m in macros for m in d['deps'].values()) and '#[derive(' in t: t=re.sub(r'(?m)^(\s*)use crate::'+d['mod']+'::',lambda m:f'{m[1]}use crate::{d["mod"]} as {n};\n{m[0]}',t,count=1)
        open(f,'w').write(t)
head='#![allow(warnings)]\n'
r='extern crate alloc;\nextern crate core;\n'+('extern crate proc_macro;\n' if PM and 'extern crate proc_macro;' not in open(O+main['root']).read() else '')
for x in need:
    if x['mod']: r+=f'#[path = "{"../" if PM else ""}{x["root"]}"]\npub{"(crate) " if PM else " "}mod {x["mod"]};\n'
if PM:
    t=open(O+main['root']).read(); open(O+'src/main.rs','w').write(head+t+'\n'+r)
else:
    f=main['dir']+'/main.rs'; t=open(f).read(); open(f,'w').write(re.sub(r'^fn main\(',r'pub fn main(',t,flags=re.M))
    r+=f'fn main() {{ let _ = {main["mod"]}::main(); }}\n'; open(O+'main.rs','w').write(head+r)
cfg=[]
for x in need:
    for c in x['cfg']: c=re.sub(r'^feature="',f'feature="{x["mod"]}/',c); c in cfg or cfg.append(c)
json.dump(dict(cfg=cfg,macros=[next(e for x in need for e in x['ext'] if find(e) is m) for m in macros],env={k:v for k,v in main['env'].items() if k!='LD_LIBRARY_PATH'},mods=[(x['mod'],x['ed']) for x in need],opts=[a for a in main['w'] if a.startswith(('opt-level','debuginfo','panic','codegen','target-cpu'))]),open(O+'args.json','w'),indent=1)
print(len(need),'crates merged,',len(macros),'macro crates outside:',[m['name'] for m in macros])
