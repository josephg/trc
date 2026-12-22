#!/usr/bin/env python3
"""cat.py bin file.. : M-cycles per run by purpose (8 runs, sampled every 20011 cycles, user+kernel). Run under the lock."""
import subprocess as sp,re,collections,sys,os
T='../tmp/cat.%d'%os.getpid(); R=8
def cat(n):
    if n=='[kernel]': return 'kernel'
    m=n
    if re.search(r'(_int_malloc|malloc|_int_free|cfree|realloc|unlink_chunk|sysmalloc|RawVec|raw_vec|consolidate)',m) and 'derust' not in m: return 'malloc'
    if re.search(r'mem(move|cpy|set|cmp)',m): return 'memcpy'
    d=re.sub(r'^.*?6derust','',m)
    if d.startswith('3lex') : return 'lex'
    if re.search(r'instances0|instantiate|2ir',d): return 'instantiate'
    if d.startswith('7compiles') : return 'keep+driver'
    if re.search(r'11intern_list|5subst|2Fx4inst|2Fx4norm|2Fx5unify|2Fx2lk|5remod|Small|8app_args|2Fx5fresh|2Fx6newvar|ptr_to|6intern|10intern_app|2Fx2sh|8instance|2Fx9targ_list|14compute_layout|9field_off|Fx5apply|2Fx8generics|11intern_tuple',m): return 'types'
    if re.search(r'2cg|glob3res',d) : return 'codegen'
    if '2Fx' in d or '2fx' in d: return 'fx'
    if '5macho' in d or '3sha' in d: return 'link'
    return 'other'
o={}
fs=sys.argv[2:]
for f in fs:
    c=collections.Counter()
    for r in range(R):
        sp.run(['taskset','-c','2','perf','record','-q','-c','20011','-e','cycles','-o',T,'bin/'+sys.argv[1],f,'-o',T+'.o','-j','1'],stderr=sp.DEVNULL)
        for l in sp.run(['perf','script','-i',T,'-F','ip,sym'],capture_output=True,text=True).stdout.splitlines():
            p=l.split(None,1)
            if p: c[cat('[kernel]' if int(p[0],16)>>63 else (p[1] if len(p)>1 else '?'))]+=1
    o[f]=c
K=['lex','fx','types','malloc','memcpy','keep+driver','instantiate','codegen','link','kernel','other']
print('%-22s'%sys.argv[1],' '.join('%11s'%k for k in K),'     total')
for f in fs: print('%-22s'%os.path.basename(f),' '.join('%11.2f'%(o[f][k]*.020011/R) for k in K),'%10.2f'%(sum(o[f].values())*.020011/R))
for x in (T,T+'.o',T+'.old'):
    if os.path.exists(x): os.remove(x)
