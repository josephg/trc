import re,sys,collections
tr=collections.Counter(); head=collections.Counter(); blanket=collections.Counter(); inh=0; nf=0; nt=0
INT='u8 u16 u32 u64 u128 usize i8 i16 i32 i64 i128 isize f16 f32 f64 f128'.split()
for fn in sys.argv[1:]:
    s=open(fn).read()
    toks=re.findall(r'//[^\n]*|/\*.*?\*/|r(#*)".*?"\1|b?"(?:\\.|[^"\\])*"|b?\'(?:\\.[^\']*|[^\'\\])\'|\'\w+|\w+|->|::|.',s,re.S) if 0 else [m.group() for m in re.finditer(r'//[^\n]*|/\*.*?\*/|b?c?r(?P<h>#*)".*?"(?P=h)|[bc]?"(?:\\.|[^"\\])*"|b?\'(?:\\[^\n]*?|[^\'\\])\'|\'\w+|\w+|->|::|=>|\S',s,re.S)]
    toks=[t for t in toks if not t.startswith(('//','/*'))]
    nt+=len(toks); nf+=sum(1 for a,b in zip(toks,toks[1:]) if a=='fn' and re.match(r'\w',b))
    i=0;n=len(toks)
    def ang(i):
        d=0
        while True:
            if toks[i]=='<': d+=1
            elif toks[i]=='>': d-=1
            i+=1
            if d==0: return i
    while i<n:
        if toks[i]=='impl' and toks[i-1] in ('}',';',']','{','unsafe','const','default'):
            j=i+1; gp=set()
            if toks[j]=='<':
                k=ang(j); d=0
                for x in range(j,k):
                    if toks[x] in '<([': d+=1
                    elif toks[x] in '>)]': d-=1
                    elif d==1 and toks[x-1] in('<',',') and toks[x][0]!="'" and toks[x]!='const': gp.add(toks[x])
                j=k
            # up to { or where
            k=j;d=0;f=None
            while not(d==0 and toks[k] in('{','where',';')):
                if toks[k] in('<','(','['): d+=1
                elif toks[k] in('>',')',']'): d-=1
                elif d==0 and toks[k]=='for' : f=f or k
                k+=1
            if f is None: inh+=1
            else:
                neg=toks[j]=='!'
                p=[]; d=0
                for x in range(j,f):
                    if toks[x]=='<':d+=1
                    elif toks[x]=='>':d-=1
                    elif d==0 and re.match(r'\w',toks[x]) and toks[x] not in('const',): p.append(toks[x])
                t=p[-1]; x=f+1
                if toks[x]=='&': x+=1; x+= toks[x][0]=="'"; h='&mut' if toks[x]=='mut' else '&'
                elif toks[x] in('(', '['): h=toks[x]
                elif toks[x]=='*': h='*'+toks[x+1]
                elif toks[x] in('fn','extern','unsafe','dyn'): h=toks[x]
                else:
                    y=x
                    while toks[y+1]=='::': y+=2
                    h=toks[y]
                    if y==x and h in gp: h='ANY'; blanket[t]+=1
                tr[t]+=1; head[t,h]+=1
            i=k
        i+=1
print('tokens',nt,'fns',nf,'trait impls',sum(tr.values()),'inherent',inh,'traits with impls',len(tr))
print('impls per trait:',tr.most_common(14))
c=sorted(head.values(),reverse=True); print('chains (trait, head):',len(c),'length 1:',sum(x==1 for x in c),'2-4:',sum(2<=x<=4 for x in c),'5-16:',sum(5<=x<=16 for x in c),'>16:',sum(x>16 for x in c))
print(head.most_common(14)); print('blanket',sum(blanket.values()),blanket.most_common(12))
for t in 'From PartialEq Add Clone Into Iterator Debug'.split(): print(t,[(h,n) for (a,h),n in head.most_common() if a==t][:6])
