import re,sys,collections
T=collections.OrderedDict(); N=collections.OrderedDict(); cur=None
for l in open(sys.argv[1]):
    if l.startswith('=='): cur=l.split()[1]; T[cur]=collections.Counter(); N[cur]=collections.Counter(); continue
    m=re.match(r'\s*(\d+)\s+(.*\S)',l)
    if not m: continue
    n,s=int(m[1]),m[2]; N[cur][s]+=n
    p='lex' if '3lex' in s else 'cg' if '2cg' in s else 'fx' if '2fx' in s or re.search(r'G(6lookup|12lookup_globs|14compute_layout|6layout|11field_off)',s) else 'link/sha' if '5macho' in s or '3sha' in s or '4sort' in s else 'items/names' if '4glob' in s or 'compile' in s or 'sig' in s or '5ceval' in s else 'libc/alloc' if re.search(r'mem|alloc|free|RawVec|raw_vec|int_',s) else 'other'
    T[cur][p]+=n
ks=['lex','fx','cg','items/names','link/sha','libc/alloc','other']; t=float(sys.argv[2])
print(f"{'per token':40}"+''.join(f'{k:>12}' for k in ks)+'       total')
for e,c in T.items(): print(f'{e[:40]:40}'+''.join(f'{c[k]/t:12.3f}' for k in ks)+f'{sum(c.values())/t:12.3f}')
if len(sys.argv)>3:
    for e in N:
        print(e); 
        for s,n in N[e].most_common(14): print(f'   {n/t:.3f} {s[-60:]}')
