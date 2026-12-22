#!/usr/bin/env python3
"""samp.py binary file reps out.json : samply self-time samples of a one-thread run, resolved like sym.py (count = samples)."""
import sys,subprocess,json,re,tempfile,collections
exe,src,reps,out=sys.argv[1:5]
T=tempfile.mkdtemp()
subprocess.run(['samply','record','--save-only','-r','10000','-o',T+'/p.json','--',exe,src,'-o',T+'/out','-j','1','--reps',reps],capture_output=True)
p=json.load(open(T+'/p.json')); C=collections.Counter(); lib=collections.Counter()
for t in p['threads']:
    ft,fn,res=t['frameTable'],t['funcTable'],t['resourceTable']; sa=t['samples']; stk=t['stackTable']
    for s in sa['stack']:
        if s is None: continue
        f=stk['frame'][s]; a=ft['address'][f]; r=fn['resource'][ft['func'][f]]
        if r is None or r<0: lib['?']+=1; continue
        n=p['libs'][res['lib'][r]]['debugName']
        if n=='derust': C[a]+=1
        else: lib[n]+=1
with open(out+'.cnt','w') as f:
    print('base 0',file=f)
    for a,n in sorted(C.items()): print(f'{a:x} {n} 0',file=f)
subprocess.run([sys.executable,sys.argv[0].replace('samp.py','sym.py'),out+'.cnt',exe,out],check=True)
d=json.load(open(out)); d['lib']=[[k,v] for k,v in lib.items()]; json.dump(d,open(out,'w'))
print(sum(C.values()),'samples in derust;',dict(lib))
