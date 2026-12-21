#!/bin/bash
# prof.sh compiler file [threads] [lines|funcs] : self-time profile via samply
T=$(mktemp -d); samply record --save-only --unstable-presymbolicate -r 10000 -o $T/p.json -- "$1" "$2" -o $T/out -j ${3:-1} --reps ${REPS:-6} >/dev/null 2>&1
python3 -I - "$T" "${4:-funcs}" "$1" <<'P'
import json,sys,collections,bisect,subprocess
d,mode,exe=sys.argv[1:]
p=json.load(open(d+'/p.json')); 
import glob
sy=json.load(open(glob.glob(d+'/p*.syms.json')[0])); st=sy['string_table']
tabs={x['debug_name']:x for x in sy['data']}
c=collections.Counter(); addr=collections.Counter()
for t in p['threads']:
    ft,fn,res=t['frameTable'],t['funcTable'],t['resourceTable']
    sa=t['samples']; stk=t['stackTable']
    for i,s in enumerate(sa['stack']):
        if s is None: continue
        f=stk['frame'][s]; a=ft['address'][f]; r=fn['resource'][ft['func'][f]]
        if r is None or r<0: c['?']+=1; continue
        lib=p['libs'][res['lib'][r]]; n=lib['debugName']
        tb=tabs.get(n); name=n
        if tb:
            ss=tb['symbol_table']; k=bisect.bisect_right([x['rva'] for x in ss],a) if 'ks' not in tb else bisect.bisect_right(tb['ks'],a)
            tb.setdefault('ks',[x['rva'] for x in ss])
            if k: name=n+' '+st[ss[k-1]['symbol']]
        c[name]+=1
        if n=='derust': addr[a]+=1
tot=sum(c.values())
if mode=='funcs':
    for k,v in c.most_common(32): print(f'{100*v/tot:5.1f}% {k[:110]}')
else:
    as_=[a for a,_ in addr.most_common(6000)]
    o=subprocess.run(['atos','-o',exe,'-l','0x100000000','-i']+[hex(0x100000000+a) for a in as_],capture_output=True,text=True).stdout
    blocks=o.strip().split('\n\n'); L=collections.Counter()
    for a,b in zip(as_,blocks): L[b.split('\n')[0].split(' (in')[0][:50]+' '+b.split('\n')[0].split('(')[-1].rstrip(')')]+=addr[a]
    for k,v in L.most_common(60): print(f'{100*v/tot:5.2f}% {k}')
P
rm -rf $T
