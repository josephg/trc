#!/usr/bin/env python3
"""purpose.py [-v] tokens=N ir=N words=N body=N counts.json samples.json : instructions and cycle share by phase and purpose."""
import sys,json,re,collections
v='-v' in sys.argv; a=[x for x in sys.argv[1:] if x!='-v']; kv={x.split('=')[0]:float(x.split('=')[1]) for x in a if '=' in x}; fs=[x for x in a if '=' not in x]
def last(m):
    if not m.startswith('_R'): return re.sub(r'<.*','',m)
    m=re.sub(r'B[0-9A-Za-z]*_','|',m); m=re.sub(r'Cs[0-9A-Za-z]+_','C|',m); m=re.sub(r's[0-9A-Z]*_','|',m); i=2; out=[]
    while i<len(m):
        if m[i].isdigit() and m[i]!='0':
            j=i
            while j<len(m) and m[j].isdigit(): j+=1
            n=int(m[i:j]); s=m[j:j+n]
            if len(s)==n and re.match(r'^[A-Za-z_]\w*$',s): out.append(s.lstrip('_') if m[j]=='_' else s); i=j+n; continue
        i+=1
    out=[o for o in out if o not in('derust',)]
    if 'link' in out and out[0]=='macho': return 'link'
    out=[o for o in out if o not in('Cg','Fx','G','Collect','Body')]
    return out[-1] if out else m
F=collections.OrderedDict()
def cat(c,names): 
    for n in names.split(): F[n]=c
cat('b1 token access, lookahead scans','t peek eat want tok at_end has_postfix stmt_end is_tail is_blocklike skip_to group_skip lazy_base ident guarded_alts skip_angles close_gt close')
cat('b2 grammar walk, dispatch','expr binary binary_from unary postfix primary path_expr block let_ if_ cond match_ looplike pattern pat1 paren array struct_lit ty body range_or_lit at_pat init finit enter_loop exit_loop scrut scrut_tag unary_lit patlit')
cat('b3 calls and methods','call method arg arg1 push_arg push_mem bind_targs')
cat('b4 name lookup','path lookup cached first member assoc find get push_var pop_scope bindname lookup_globs prim tdef dk di path_pat_const')
cat('b5 types: resolve, unify, classify','sh unify norm cls kind must is_var is_param lk lk_any layout intern_tuple coerce conc hasp deref_ty is_fat newvar newlt inst adt_of mods is_ptr remod ptr_to telem intty need_int array_ptr is_int is_cenum app_args mkslice ctor tagty tn need_int_or_char is_unit fresh apply')
cat('b6 values and places','pre rv s put place addr_of field fplace sub boolv hz hzv const_place aggdst settle storage deref autoderef index memlocal poison unit never discard merge join merged mw tag ret_ strip')
cat('b7 IR building','raw u use_local e1 e2 set load store label bind jmp br newlocal imm make_cross cross_local copy_ pos unless when alias not lref addr bin arith cast assign chk cval test wrap fold rk ri mk')
cat('b8 per function: reset, params, finish','func1 func reset finish generics clear')
CG={}
def cg(c,names):
    for n in names.split(): CG[n]=c
cg('c1 local register assignment (homes)','homes res')
cg('c2 temporaries: allocate, look up, release','alloc slot release done reg lreg base dst fin clob unlazy cross drop_ops drop1 rk ri')
cg('c3 select and encode','value cmp address copy fill call mem movi addi mov w rrr sf ext cc logimm trap_if objaddr k wrap cval')
cg('c4 driver loop, labels, patching','go label branch patch skip func at')
cg('c5 prologue, params','params saves sp param_mem')
def classify(ch):
    """innermost frame whose file is in core/src decides; the file gives the phase."""
    names=[(last(f),l) for f,l in ch]; outer=names[-1][0]
    core=[(n,l) for n,l in names if re.match(r'(main|lex|glob|fx|ir|cg|macho|util|sha|ceval)\.rs:',l)]
    files=[l.split(':')[0] for _,l in names]
    vec=any(re.match(r'(mod|raw_vec.*|vec.*|index|non_null|mut_ptr|const_ptr|unique|alloc|layout|uint_macros|int_macros|num|cmp|ops|slice.*|iter.*)\.rs',f) for f in files[:1]) and core and names[0]!=core[0]
    if not core: return 'z other','?'
    f0=core[-1][1].split(':')[0]  # file of the out-of-line function
    n,l=core[0]; fi,ln=l.split(':'); ln=int(ln)
    if any(x[1].startswith('lex.rs') and x[0]=='lex' for x in core):
        if fi=='lex.rs' and n in('classify','{closure#0}','{closure#1}','{closure#2}','{closure#3}') : return 'lex',('l1 SIMD bitmaps')
        if n in('intern','key_of','rd8','mix','set','slots'): return 'lex','l2 names: key, table'
        l0=[int(x[1].split(':')[1]) for x in core if x[1].startswith('lex.rs') and x[0]=='lex'][0]
        return 'lex',LEX(l0)
    if 'cg.rs' in [x[1].split(':')[0] for x in core] and not any(x[1].startswith('fx.rs') for x in core):
        for n,l in core:
            if n in CG: return 'body: codegen',CG[n]
        return 'body: codegen','c9 other: '+core[0][0]
    if any(x[1].startswith('fx.rs') for x in core):
        for n,l in core:
            if n in F: return 'body: front',F[n]
            if n=='intern' : return 'body: front','b5 types: resolve, unify, classify'
        return 'body: front','b9 other: '+core[0][0]
    if f0=='macho.rs' or f0=='sha.rs' or outer=='link': return 'link',core[-1][0] if f0!='macho.rs' else 'link'
    if f0=='glob.rs':
        if core[-1][0] in F and core[-1][0] not in('func','use_tree','item','ident','vis','attrs'): return 'body: front',F[core[-1][0]]
        return 'items, names, imports',core[-1][0]
    if f0=='main.rs':
        n=core[-1][0]
        if any(x[0] in('resolve_imports','items','item','func','define','use_tree') for x in core): return 'items, names, imports',[x[0] for x in core if x[0] in('resolve_imports','items','item','func','define','use_tree')][0]
        return 'main.rs: '+n,core[0][0]
    return 'z other',core[-1][0]+' '+f0
src=open('core/src/lex.rs').read().splitlines()
def LEX(l):
    s=src[l-1]
    if 190<=l<=1000:
        if re.search(r'open\.(push|pop)|\*ot|let Some\(o\)|ot = ',s): return 'l5 brackets'
        if re.search(r'is_ascii_digit|k::INT',s): return 'l4 numbers'
        if re.search(r'let key|let id = syms',s): return 'l2 names: key, table'
        if re.search(r'classify|block!|macro_rules! block|let prev|b = Bits|\$from',s): return 'l1 SIMD bitmaps'
        if re.search(r"Line comment|trailing_zeros\(\); tail|let m = b\.nl",s): return 'l6 comments'
    return 'l3 token loop and dispatch'
D=[json.load(open(f)) for f in fs]; tabs=[]
for d in D:
    t=collections.defaultdict(collections.Counter); det=collections.Counter()
    for x in d['main']:
        p,q=classify(x[5]); t[p][q]+=x[1]; 
        if v: det[(p,q,last(x[5][0][0]) if x[5][0][1] else '')]+=x[1]
    for k,n in d['lib']: t['library'][str(k) if isinstance(k,str) else 'memmove, bzero, malloc..']+=n
    tabs.append((t,sum(sum(c.values()) for c in t.values())))
t0,T0=tabs[0]; t1,T1=tabs[1] if len(tabs)>1 else ({},1)
def kind(op,arg):
    sp='[sp' in arg or re.search(r'\[x29',arg)
    if op in('stp','ldp','str','ldr','stur','ldur','strb','ldrb','strh','ldrh'): return ('stack save/restore, spill, by-memory values' if sp else ('load' if op[0]=='l' else 'store'))
    if op in('mov','movk','movn','fmov'): return 'move, constant'
    if op[0]=='b' and op[:3] not in('bfi','bfx','bic') or op in('cbz','cbnz','tbz','tbnz','ret'): return 'call, return' if op in('bl','blr','ret') else 'branch'
    if op in('cmp','cmn','tst','ccmp','ccmn'): return 'compare'
    return 'arithmetic, address, SIMD'
X=collections.defaultdict(collections.Counter)
for x in D[0]['main']: X[classify(x[5])[0]][kind(x[3],x[4])]+=x[1]
print('What the instructions do, per token:'); ks=['stack save/restore, spill, by-memory values','load','store','move, constant','compare','branch','call, return','arithmetic, address, SIMD']
for p in ('lex','body: front','body: codegen'):
    print(f'  {p:14}',', '.join(f'{k}: {X[p][k]/kv["tokens"]:.1f}' for k in ks))
print(f"{'':52}{'instr':>10} {'%ins':>6} {'/token':>7} | {'%cyc':>6}")
for p in sorted(t0,key=lambda p:-sum(t0[p].values())):
    if sum(t0[p].values())<T0*.004: continue
    s=sum(t0[p].values()); c=sum(t1.get(p,{}).values()); print(f"{p:52}{s:10} {100*s/T0:6.1f} {s/kv['tokens']:7.1f} | {100*c/T1:6.1f}")
    for q,n in sorted(t0[p].items(),key=lambda x:-x[1])[:14 if p.startswith('body') or p=='lex' else 5]: print(f"    {q:48}{n:10} {100*n/T0:6.1f} {n/kv['tokens']:7.1f} {n/kv.get('ir',1e99):6.1f}/ir {n/kv.get('words',1e99):6.1f}/w | {100*t1.get(p,{}).get(q,0)/T1:6.1f}")
