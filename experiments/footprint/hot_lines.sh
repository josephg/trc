#!/bin/bash
# hot.sh bin : hot-footprint statistics from instruction samples
cd ~/src/derust/target/fp; b=$1; T=../tmp/hot.$b; : > $T
for p in 99991 100003 100019 100043 100049 100057 100069 100103 100109 100129; do taskset -c 2 perf record -q -c $p -e instructions:u -o $T.p bin/$b ../bench/m1.rs -o ../tmp/pp -j 1 >/dev/null 2>&1; perf script -i $T.p -F ip,sym,symoff 2>/dev/null >> $T; done
nm -S bin/$b | awk "\$3~/[tT]/" > $T.nm
python3 - $T <<"P"
import sys,re,collections as C
T=sys.argv[1]; ad={}; sz={}
for l in open(T+".nm"):
    p=l.split()
    if len(p)==4: ad[p[3]]=int(p[0],16); sz[p[3]]=int(p[1],16)
s=[]
for l in open(T):
    x=l.split()[1]; f,_,o=x.partition("+")
    if f in ad: s.append((ad[f]+int(o,16),f))
n=len(s); L=C.Counter(a>>6 for a,_ in s); tot=0; out=[]; k=0
marks=[.5,.8,.9,.95,.99,.999]
for i,(l,c) in enumerate(L.most_common()):
    tot+=c
    while k<len(marks) and tot>=marks[k]*n: out.append("%g%%: %.1fKB"%(marks[k]*100,(i+1)*64/1024)); k+=1
print(n,"samples; lines",len(L),"=%.0fKB |"%(len(L)/16)," ".join(out))
F=C.defaultdict(set); W=C.Counter()
for a,f in s: F[f].add(a>>6); W[f]+=1
r=sorted(F,key=lambda f:-len(F[f]))[:32]
import os
for f in r: print("  %-30s size %6d touched %6d  insns %.2f%%"%(re.sub(r"^_R.*6derust","",f),sz.get(f,0),len(F[f])*64,W[f]*100/n))
P
