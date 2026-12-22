"""hot.py counts.txt.. : from step.c counts, instructions executed and the code bytes (4 per distinct instruction) that cover 90%, 99% and all of them."""
import sys
for f in sys.argv[1:]:
    c=sorted((int(l.split()[1]) for l in open(f).read().splitlines()[1:] if l[0]!='L'),reverse=True); t=sum(c); r=[]; s=0; w=[.9,.99,1]
    for i,n in enumerate(c):
        s+=n
        while w and s>=t*w[0]-.5: r.append((i+1)*4); w.pop(0)
    print(f"{f.split('/')[-1]:28} executed {t/75829:.0f}/token  bytes for 90% {r[0]}  99% {r[1]}  all {r[2]}")
