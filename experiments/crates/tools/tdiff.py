# Splits expanded core at the top-level modules and compares targets by item (text at brace depth of modules/impls), with and without core_arch and core_simd.
import re,sys,collections
T=['aarch64-apple-darwin','x86_64-unknown-linux-gnu','wasm32-unknown-unknown']
def items(fn):
    out=collections.Counter(); path=[]; buf=[]; ind=0
    # rustc's pretty printer indents by 4: a module opens with `mod x {` and closes at the same indent
    for l in open(fn):
        l=l.rstrip('\n')
        if not l.strip(): continue
        n=len(l)-len(l.lstrip())
        while path and n<path[-1][1]+4 and l.strip()=='}' and n==path[-1][1]: 
            if buf: out['::'.join(p[0] for p in path),'\n'.join(buf)]+=1; buf=[]
            path.pop(); l=None; break
        if l is None: continue
        m=re.match(r'\s*(?:pub(?:\([^)]*\))? )?mod (\w+) \{$',l)
        base=path[-1][1]+4 if path else 0
        if n==base:
            if m: 
                if buf: out['::'.join(p[0] for p in path),'\n'.join(buf)]+=1; buf=[]
                path.append((m[1],n)); continue
            if buf and not buf[-1].lstrip().startswith('#[') and l.strip()[0] not in '}{)w': out['::'.join(p[0] for p in path),'\n'.join(buf)]+=1; buf=[]
        buf.append(l)
    return out
I={t:items(f'core.{t}.rs') for t in T}
fns=lambda c: sum(len(re.findall(r'\bfn \w',k[1]))*v for k,v in c.items())
by=lambda c: sum(len(k[1])*v for k,v in c.items())
simd=lambda k: re.search(r'(^|::)core_arch|(^|::)core_simd',k[0])
for name,f in (('all',lambda k:True),('without core_arch',lambda k:not re.search('(^|::)core_arch',k[0])),('core_arch only',lambda k:bool(re.search('(^|::)core_arch',k[0])))):
    J={t:collections.Counter({k:v for k,v in I[t].items() if f(k)}) for t in T}
    com=J[T[0]]&J[T[1]]&J[T[2]]; c2=J[T[0]]&J[T[1]]
    print('==',name)
    for t in T: print(f'  {t:28} items {sum(J[t].values()):6} fns {fns(J[t]):6} MB {by(J[t])/1e6:.2f}')
    print(f'  same in all three: items {sum(com.values())} fns {fns(com)} MB {by(com)/1e6:.2f};  mac and linux: items {sum(c2.values())} fns {fns(c2)} MB {by(c2)/1e6:.2f}')
    if name.startswith('without'):
        for t in T[1:]:
            d=J[t]-J[T[0]]; m=collections.Counter()
            for k,v in d.items(): m['::'.join(k[0].split('::')[:2])]+=v
            print('  differ from mac',t,m.most_common(9))
