#!/usr/bin/env python3
"""skipcheck.py COMPILER [-v] : what `cfg` cuts out must be skipped exactly. Puts some 500 statements, items, arms, fields, variants .. behind
`#[cfg(off)]` in several places, each in a program of its own (1,900), and compares with rustc: 2.5 minutes. -v: which of them rustc rejects.
skipcheck.py COMPILER --upstream [FILTER] : takes the tests of rustc in tests/ui instead, puts all but the attributes of the crate into a module that a `cfg` cuts out, and
compares the verdicts with rustc: 5 minutes with 16 cores. Most syntax that needs a feature is there. Wrong ones that we take are listed in
tests/upstream/cut-accepted.txt; --write writes that list anew.
Both end with exit code 1 if a valid program is refused, or a wrong one that is not known is accepted, or a known one no longer is.
skipcheck.py COMPILER --write FILE : one program with all that rustc takes; tests/run_cfg/off_forms.rs is made this way."""
import glob,re,subprocess,sys,os,tempfile
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow
cc=sys.argv[1]; d=tempfile.mkdtemp()
H='extern "C" { fn putchar(c: i32) -> i32; }\nfn p(n: i32) { unsafe { putchar(48 + n); } }\n'
exprs='''1; a.b.c(1, 2); f(|a, b| a + b); |a, b| a + b; |a: V<A, B>, c| -> M<A, B> { x }; move |a, b| (a, b); || {}; x = |a, b| a; a::<A, B>(1); V::<A, B>::new(); <V<A, B> as T<C, D>>::f(1); <A>::f(); x as V; x as fn(A, B) -> C; x < y; x <= y && z; x as u8 >> 1; a << 2; (a, b).0; [a, b][0]; S { a, b: 1, ..c }; S {}; return |a, b| a; return; break; continue; { a } ; { a }; if a { b } else { c }; if a { b } else if c { d } else { e }; if let Some(x) = y { z }; if let A { a, b } = c && d { e }; match x { A { a, b } | C(a, b) => |x, y| x, _ if a < b => { 1 } _ => 2 }; match S { _ => 1 }; match x { _ => 1 }.foo(); if a { b } else { c }.foo(); match x { _ => 1 }?; loop { break 1, }; while a < b { c }; while let Some(x) = y { }; for (a, b) in c..d { e }; for x in 0..n { }; 'a: loop { break 'a; }; 'a: { break 'a 1 }; unsafe { a }; unsafe { a }.b; a?; a?.b?; -a; !a; *a = b; a += 1; a <<= 2; a >>= 2; a..b; ..b; a..; ..; a..=b; &a; &mut a; &&a; m!(a, b, c); m! { a, b }; m![a; b]; a::m!(x, y); m! { a }.foo(); m! { a }?; crate::x; self.x; Self::X; Self { a }; super::x(); 'a'; "a, b"; b"a"; b'a'; a.0.1; a.await; async { a }; async move { a }; const { a }; const { 1 }; a as V<A, B>; x as &'static str; x as *const u8; (|a, b| a)(1, 2); break 'a |a, b| c; let; f::<{ 1 }, A>(); a::<-1, 2>(); f(a)(b)[c].d::<E, F>(); if (S { a: 1 }).a { }; match (a, b) { (x, y) if let Some(z) = w => 1, _ => 2 }; true; _ = a; (a, _) = b; A { a, .. } = b; [a, .., b] = c; x == y; x == |a, b| c; yield_(a); return a..b; &raw const a; unsafe { &raw mut a }; a.b = |x, y| z; { 1 } - 1; -{ 1 }; *{ a } = 1; if a { } else { } ; ({ a }) as V'''.split('; ')
exprs+=['x as V<A, B>','x as V<V<A, B>, C>','loop { }','{ }','loop { break |a, b| a }','a.b::<fn(A, B) -> C>()','a::<dyn Fn(A, B) -> C + D>()','a::<T<X = Y>, Z>()','a::<[u8; { N }]>()','x as [u8; 3]',"a::<'a, B>()",'|&(a, b), ref c, mut d, _| e','|A { a, b }: A<X, Y>, [c, d]| e','|| -> V<A, B> { c }','||| a | b','a || b','a | b','|a| |b, c| d','&|a, b| c','!|a, b| c','x.y(|a| b, |c, d| e).z','if let A | B = c { }','if a == (S {}) { }','while a.b(|x, y| z) { }','for a in b.c(|x, y| { z }) { }','match a { b @ 1..=5 | b @ -1 => {} c => (), }','match a { }','match a { x => {}, }','match a { x => {} }','match a { x => { } y => z, }','match a { &x if y => {} &z => {} }',"match a { 'a'..='z' | '0' => 1, _ => 2 }"]
stmts=[e+';' for e in exprs]+[e for e in exprs if e[0]=='{' or e.split()[0] in('if','match','loop','while','for',"'a:",'unsafe') and e.endswith('}')]+['m! { a, b }','a::m! { a }']+'''let a;|let a = 1;|let a: V<A, B> = c;|let (a, b) = c;|let A { a, b } = c;|let Some(x) = y else { return; };|let Some(x) = y else { return };|let a = |b, c| d;|let a = { b };|let a = if b { c } else { d };|let a = b < c;|let a: [u8; { 3 }] = b;|let a = m! { x } ;|let a = match b { _ => |x, y| z };|let mut a = b;|let &mut a = b;|let A | B = c;|let a: fn(A, B) -> C = d;|let a: &dyn Fn(A, B) = d;|let _ = a;|let a: <A as B<C, D>>::E;|let _: V<{ 1 }> = a;|let a = b as V<A, B>;'''.split('|let ')
stmts=[s if not k or s.startswith('let') else s for k,s in enumerate(stmts)]
stmts=[('let '+s if s.endswith(';') and s.split(' ')[0].rstrip(';:,') in('a','(a','A','Some(x)','mut','&mut','_') and '=' in s and not s.startswith(('_ = a','(a, _)','A { a, .. } =')) and s not in [e+';' for e in exprs] else s) for s in stmts]
items='''fn f() {}|fn f<A, B>(a: A, b: B) -> V<A, B> where A: T<B>, { a }|fn f() where V<{ 1 }>: T { }|fn f(a: V<{ 1 }>) -> V<{ N > 1 }> { a }|fn f<const N: usize>() -> [u8; { N }] { [0; N] }|const fn f() {}|unsafe fn f() {}|extern "C" fn f() {}|unsafe extern "C" fn f() {}|const unsafe extern "C" fn f() {}|async fn f() {}|pub fn f() {}|pub(crate) fn f() {}|pub(in crate::a) fn f() {}|struct S;|struct S {}|struct S { a: V<A, B>, b: fn(A, B) -> C }|struct S(A, V<A, B>);|struct S<T>(T) where T: X<{ 1 }>;|struct S<const N: usize = { 1 }>;|struct S<T = V<{ 1 }>>(T);|struct S<T>(T) where T: X, T: Y<{ 2 }>;|struct S<T> where T: X, { a: T }|enum E {}|enum E { A, B(u8, V<A, B>), C { a: u8 }, D = 5 }|enum E<T> where T: X, { A(T) }|union U { a: u8, b: i8 }|pub union U { a: u8 }|impl A {}|impl<T> A<T> { fn f() {} }|impl A<{ 1 }> { fn f() {} }|impl A<{ 1 }> for B<{ 2 }> {}|impl<T, const N: usize> A<T, { N }> for [T; { N }] where T: X<{ 3 }>, { }|unsafe impl A for B {}|impl !A for B {}|impl A for [u8; { 3 }] {}|impl A for fn(B, C) -> D {}|impl<T: Fn(A) -> B> C for T {}|trait A {}|pub trait A: B + C<{ 1 }> where D: E, { fn f(); const X: u8 = 1; type T; }|unsafe trait A {}|auto trait A {}|trait A<T = B<{ 3 }>> {}|trait A<T = u8>: B {}|const A: u8 = 1;|const A: V<{ 1 }> = V { a: { 1 } };|const _: () = { fn f() {} };|const A: usize = { 1 } + { 2 };|static A: u8 = 1;|static mut A: V<A, B> = { 1 };|type A = B;|type A<T> = V<T, { 1 }>;|type A = [u8; { 1 }];|use a::b;|use a::{b, c::{d, e}};|use a::*;|pub use a::b as c;|mod a {}|mod a { mod b { fn f() {} } }|pub mod a { }|extern "C" {}|unsafe extern "C" { fn f(); }|extern "C" { fn f(a: u8, ...); static X: u8; }|extern {}|extern crate a;|extern crate a as b;|macro_rules! m { () => {} }|macro_rules! m ( () => { 1 } );|macro_rules! m [ () => {}; ];|pub const fn f() -> u8 { 1 }|extern fn f() {}|m! { a, b }|m!(a, b);|m![];|a::m! { a }|crate::m!(x);'''.split('|')
arms='''1 => a,|1 | 2 => a,|1 => { a }|1 => { a },|1 => |a, b| a,|1 => move |a, b| { a },|1 if a => b,|1 if a < b => c,|1 if let Some(x) = a => c,|1 if |a, b| c => d,|A { a, .. } => b,|A(a, b) => { c }|A::<B, C>(a) => d,|<A as B<C, D>>::E => f,|1..=5 => a,|..=5 => a,|-1 => a,|a @ (1 | 2) => b,|_ => if a { b } else { c }|_ => if a { b } else { c },|_ => if a { b },|_ => match a { b => c, }|_ => match a { b => c }.d,|_ => { a }.b,|_ => loop { }|_ => { }|_ => unsafe { a }|_ => unsafe { a }.b(),|_ => 'a: loop { }|_ => 'a: { a }|_ => return,|_ => return a,|_ => break,|_ => a = b,|_ => a += b,|_ => a::<B, C>(),|_ => m!(a, b),|_ => m! { a },|_ => a as V<A, B>,|_ => S { a, b },|_ => (a, b),|_ => |a: V<A, B>| -> V<A, B> { c },|&a => b,|&mut (a, b) => c,|ref a => b,|ref mut a => b,|(1, _) => a,|[a, .., b] => c,|m!(a, b) => c,|"a" => b,|'a' => b,|a::B => c,|true => a,|\\| 1 \\| 2 => a,|_ => x < y,|_ => a == |b, c| d,|_ => while a { b }|_ => for a in b { c }|_ => { 1 } - 1,'''.replace('\\|','\0').split('|')
arms=[a.replace('\0','|') for a in arms]
fields=['a: u8','pub a: u8','pub(crate) a: V<A, B>','a: fn(A, B) -> C','a: [u8; { 1 }]','a: V<{ 1 }, B>','a: V<V<A, B>, C>','a: &\'static dyn Fn(A, B) -> C','a: <A as B<C, D>>::E','a: V<V<V<A, B>>>','a: (A, B)','a: *const V<A, B>',"a: V<'a, B>",'a: impl_','a: dyn T<A, B = C>','a: [V<A, B>; 3]','a: V<{ N > 1 }, 2>','a: V<-1, 2>','a: V<Fn(A) -> B, C>','a: unsafe extern "C" fn(A, B)','a: m!(A, B)','a: V<m![A, B], C>']
tfields=[f.split(': ',1)[1] for f in fields if not f.startswith('pub')]+['pub V<A, B>','pub(crate) V<A, B>','pub (A, B)']
variants=['A','A(u8, V<A, B>)','A { a: V<A, B> }','A = 1','A = { 1 }','A = f::<A, B>()','A = B::<A, B>::C','A = 1 as V','A(u8) = 5','A = (1, 2).0','A = -1','A = <A as B<C, D>>::E','A = |a, b| c','A = x as V<A, B>','A = match 1 { _ => 2 }','A = if a { b } else { c }','A = 1 < 2','A = f(1, 2) + 3 << 4']
timpl=['fn f() {}','fn f(&self) -> V<{ 1 }> { a }','const C: V<{ 1 }> = V { a };','const C: u8 = 1;','type T = V<{ 1 }, B>;','m! { a, b }','m!(a);','unsafe fn f<T: A<{ 1 }>>() where T: B<{ 2 }> { }','pub fn f() {}','const fn f() {}']
ttr=['fn f();','fn f() {}','const C: u8;','const C: V<{ 1 }> = { 1 };','type T;','type T: A<{ 1 }> + B;','type T: A where Self: B<{ 1 }>;','m! { a }','m!(a);',"type T<'a> where Self: 'a;",'unsafe fn f() -> [u8; { 1 }];','const fn f();','async fn f();']
ext=['fn f();','fn f(a: V<{ 1 }>) -> u8;','pub fn f(a: u8, ...);','static X: u8;','static mut X: V<{ 1 }>;','type T;','m! { a }','safe fn f();','unsafe fn f();']
P=[]
O='#[cfg(off)] '
for s in stmts+items+[e for e in exprs]:
    for q,post in(('follow',' p(1);'),('two',' '+O+'x; p(1);'),('tail',''),):
        if s in exprs and s not in stmts and q!='tail': continue
        P.append(f'fn main() {{ p(2); {O}{s}{post} }}')
        if q=='follow': P.append(f'fn g() -> i32 {{ {O}{s} 7 }} fn main() {{ p(g()); }}')
for i in items: P.append(f'{O}{i} fn main() {{ p(1); }}'); P.append(f'mod z {{ {O}{i} }} fn main() {{ p(1); }}')
for a in arms: P.append(f'fn main() {{ p(match 3 {{ {O}{a} 3 => 4, _ => 5 }}); }}'); P.append(f'fn main() {{ p(match 3 {{ 3 => 4, _ => 5, {O}{a} }}); }}'); P.append(f'fn main() {{ p(match 3 {{ 3 => 4, _ => 5, {O}{a.rstrip(",")} }}); }}')
for f in fields:
    P.append(f'struct S {{ {O}{f}, b: i32 }} fn main() {{ p(S {{ b: 3 }}.b); }}'); P.append(f'struct S {{ b: i32, {O}{f} }} fn main() {{ p(S {{ b: 3 }}.b); }}')
    P.append(f'enum E {{ A {{ {O}{f}, b: i32 }}, B }} fn main() {{ p(match (E::A {{ b: 3 }}) {{ E::A {{ b }} => b, E::B => 0 }}); }}')
for f in tfields: P.append(f'struct S({O}{f}, i32); fn main() {{ p(S(3).0); }}'); P.append(f'struct S(i32, {O}{f}); fn main() {{ p(S(3).0); }}')
for v in variants: P.append(f'enum E {{ {O}{v}, B, C }} fn main() {{ p(E::C as i32); }}'); P.append(f'enum E {{ B, C, {O}{v} }} fn main() {{ p(E::C as i32); }}')
for x in timpl: P.append(f'struct S; impl S {{ {O}{x} fn g() -> i32 {{ 3 }} }} fn main() {{ p(S::g()); }}'); P.append(f'struct S; trait T {{ fn g() -> i32; }} impl T for S {{ fn g() -> i32 {{ 3 }} {O}{x} }} fn main() {{ p(S::g()); }}')
for x in ttr: P.append(f'struct S; trait T {{ {O}{x} fn g() -> i32 {{ 3 }} {O}{x} }} impl T for S {{}} fn main() {{ p(S::g()); }}')
for x in ext: P.append(f'extern "C" {{ {O}{x} fn abs(x: i32) -> i32; {O}{x} }} fn main() {{ p(unsafe {{ abs(-3) }}); }}')
# Statements that rustc rejects also where they are cut out, and we do not, with a part of its message.
GAPS={'if let A { a, b } = c && d { e }':'let chains are only allowed in Rust 2024','..b':'attributes are not allowed on range expressions','..':'attributes are not allowed on range expressions',
    'let A | B = c;':'`let` bindings require top-level or-patterns'}
def gap(program,error):
    """The statement of GAPS that `program` has, if that is what rustc says of it."""
    return next((s for s in GAPS if re.search(re.escape(O+s)+r'( |;|$)',program) and GAPS[s] in error),None)
def one(i):
    f=f'{d}/{i}.rs'; open(f,'w').write(H+P[i]+'\n')
    def run(c,o):
        r=subprocess.run(c,capture_output=True,text=True,timeout=30)
        if r.returncode: return 'ERR '+r.stderr[:400].replace('\n',' ')
        q=subprocess.run([o],capture_output=True,text=True,timeout=10); return q.stdout+str(q.returncode)
    a=run(['rustc','--edition','2021','-Awarnings','-Cpanic=abort','-Copt-level=0','-Cdebuginfo=0',f,'-o',f+'.a'],f+'.a'); b=run([cc,f,'-o',f+'.b','-j','1'],f+'.b')
    for e in '.a','.b':
        if os.path.exists(f+e): os.remove(f+e)
    return i,a,b
# Those that rustc takes when they are cut out, and derust does not, with the reason.
VALID={'rfcs/rfc-2565-param-attrs/param-attrs-builtin-attrs.rs':'the lexer refuses comments with `///` where nothing can have them, also there',
    'feature-gates/feature-gate-stmt_expr_attributes.rs':'the same','lint/unused/useless-comment.rs':'the same',
    'self/self_type_macro_name.rs':'`Self!()`','span/macro-ty-params.rs':'`foo::<T>!()`',
    'pattern/mut_preserve_binding_mode_2021.rs':'the feature is not supported','pattern/mut_preserve_binding_mode_2024.rs':'the same','pattern/skipped-ref-pats-issue-125058.rs':'the same',
    'pattern/rfc-3627-match-ergonomics-2024/experimental/cannot-mutably-deref-shared-ref.rs#classic2024':'the same','pattern/rfc-3627-match-ergonomics-2024/experimental/cannot-mutably-deref-shared-ref.rs#structural2024':'the same'}
def cut_tests(folder, filter):
    """(name, program) for each file of tests/ui that is a crate of its own: only the attributes at its start stay outside of what is cut out."""
    top=re.compile(r'(?:\s|//[^\n]*\n|/\*.*?\*/|#!\[(?:[^\[\]"]|"[^"]*"|\[[^\[\]]*\])*\])*',re.S)
    for path in sorted(glob.glob(f'{folder}/tests/ui/**/*.rs',recursive=True)):
        name=os.path.relpath(path,folder+'/tests/ui')
        if filter not in name or '/auxiliary/' in path: continue
        text=open(path,encoding='utf-8',errors='surrogateescape').read()
        head=top.match(text).end()
        # What decides about the whole crate, or is no matter of syntax, must not get in the way.
        attributes=[a for a in re.findall(r'#!\[(?:feature|register_\w*tool)\([^()]*\)\]',text[:head])]
        edition=re.search(r'//@ *edition: *(\d+)',text)
        year=edition[1] if edition else '2015'; body='\n#[cfg(any())] mod cut {\n'+text[head:]+'\n}\nfn main() {}\n'
        yield name,year,'\n'.join(attributes)+body
        # A revision that asks for a feature by `cfg_attr` is a test of its own.
        asked={}
        for revision,feature in re.findall(r'#!\[cfg_attr\((\w+), *(feature\([^()]*\))\)\]',text[:head]): asked.setdefault(revision,[]).append(f'#![{feature}]')
        for revision,more in asked.items(): yield f'{name}#{revision}',year,'\n'.join(attributes+more)+body
def cut_verdicts(job):
    k,(name,edition,text)=job
    f=f'{d}/u{k}.rs'; open(f,'w',encoding='utf-8',errors='surrogateescape').write(text)
    env=dict(os.environ,RUSTC_BOOTSTRAP='1'); said=[]
    for c in (['rustc','--emit=metadata'],[cc,'-j','1']):
        try: r=subprocess.run(c+['--edition',edition,'-Awarnings',f,'-o',f+'.out'],capture_output=True,text=True,errors='replace',timeout=60,env=env)
        except subprocess.TimeoutExpired: said.append('hangs'); continue
        said.append('' if r.returncode==0 else (re.search(r'^error.*',r.stderr,re.M) or [f'exit code {r.returncode}'])[0])
    for x in (f,f+'.out'):
        if os.path.exists(x): os.remove(x)
    return name,*said
if '--upstream' in sys.argv:
    folder=subprocess.run([sys.executable,os.path.dirname(os.path.abspath(__file__))+'/rusttests.py'],capture_output=True,text=True,check=True).stdout.strip()
    jobs=list(cut_tests(folder,sys.argv[-1] if sys.argv[-1] not in('--upstream','--write') else ''))
    listed=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))+'/tests/upstream/cut-accepted.txt'; write='--write' in sys.argv
    gaps=set() if write or not os.path.exists(listed) else set(open(listed).read().split('\n'))-{''}
    refused=known=new=0; taken=[]
    with ThreadPoolExecutor(int(os.environ.get('CORES',6))) as ex:
        for name,theirs,ours in ex.map(cut_verdicts,enumerate(jobs)):
            if bool(theirs)==bool(ours) or re.search('unknown feature|-Znext-solver',theirs): continue
            if name in VALID: known+=1; continue
            if theirs: taken.append(name)
            if theirs and (write or name in gaps): continue
            refused+=not theirs; new+=bool(theirs)
            print('wrongly refused: ' if ours else 'wrongly accepted:',name,'|',ours or theirs)
    print(len(jobs),'tests',refused,'wrongly refused, beside',known,'known ones;',len(taken),'wrongly accepted,',new,'of them not known')
    if write: open(listed,'w').write(''.join(n+'\n' for n in taken))
    # With a filter not all have been tried.
    closed=sorted(gaps-set(taken)) if len(jobs)>15000 else []
    for name in closed: print('no longer accepted, take it off the list:',name)
    sys.exit(refused+new+len(closed)!=0)
n=bad=0; seen=set()
if '--write' not in sys.argv:
  with ThreadPoolExecutor(6) as ex:
    for i,a,b in ex.map(one,range(len(P))):
        if a.startswith('ERR') and '-v' in sys.argv: print('invalid:',P[i],'|',a)
        if a.startswith('ERR'):
            if b.startswith('ERR'): continue
            if g:=gap(P[i],a): seen.add(g)
            else: n+=1; print('accepted:',P[i],'|',a)
            continue
        if a!=b: bad+=1; print(P[i],'|',a,'|',b)
  for s in GAPS:
      if s not in seen: print('no longer accepted, take it off GAPS:',s)
  print(len(P),'programs',bad,'bad;',n,'that rustc rejects are accepted, beside',len(seen),'known statements')
  sys.exit(bad+n+len(GAPS.keys()-seen)!=0)
if '--write' in sys.argv:
    ok=lambda body: subprocess.run(['rustc','--edition','2021','-Awarnings','--emit=metadata','-o',d+'/m','-'],input=H+body,capture_output=True,text=True).returncode==0
    def keep(l,f):
        with ThreadPoolExecutor(6) as ex: return [s for s,k in zip(l,ex.map(lambda s: ok(f(s)),l)) if k]
    seen=lambda l: list(dict.fromkeys(l))
    st=keep(seen(stmts),lambda s:f'fn main() {{ {O}{s} p(1); }}'); ta=keep(seen(exprs),lambda s:f'fn main() {{ p(1); {O}{s} }}'); it=keep(seen(items),lambda s:f'{O}{s} fn main() {{}}'); ar=keep(seen(arms),lambda a:f'fn main() {{ match 3 {{ {O}{a} _ => 5 }}; }}')
    va=keep(variants,lambda v:f'enum E {{ {O}{v}, B }} fn main() {{}}')
    n=[0]
    def k(): n[0]+=1; return n[0]%10
    o=['// Everything that can be cut out, each followed by something that must stay. Made by tools/skipcheck.py --write.',H.strip()]
    for a in range(0,len(st),40): o.append(f'fn s{a}() {{\n'+''.join(f'    {O}{s} p({k()});\n' for s in st[a:a+40])+'}')
    o.append('fn tails() {\n'+''.join(f'    {{ p({k()}); {O}{s} }}\n' for s in ta)+'}')
    o.append('fn inner() {\n'+''.join(f'    {O}{s} p({k()});\n' for s in it)+'}')
    o.append('mod items {\n    use super::p;\n'+''.join(f'    {O}{s} pub fn i{i}() {{ p({k()}); }}\n' for i,s in enumerate(it))+f'    pub fn all() {{ {" ".join(f"i{i}();" for i in range(len(it)))} }}\n}}')
    o.append('fn arms(x: i32) -> i32 {\n    match x {\n'+''.join(f'        {O}{s} {i} => {k()},\n' for i,s in enumerate(ar))+'        _ => 0,\n    }\n}')
    o.append('struct F {\n'+''.join(f'    {O}{f}, f{i}: i32,\n' for i,f in enumerate(fields))+'}')
    o.append('struct T('+', '.join(f'{O}{f}, i32' for f in tfields)+');')
    o.append('enum E {\n'+''.join(f'    {O}{v}, V{i},\n' for i,v in enumerate(va))+'}')
    o.append('struct I;\nimpl I {\n'+''.join(f'    {O}{x} fn f{i}() {{ p({k()}); }}\n' for i,x in enumerate(timpl))+'}')
    o.append('trait Tr {\n'+''.join(f'    {O}{x} fn t{i}() {{ p({k()}); }}\n' for i,x in enumerate(ttr))+'}\nimpl Tr for I {\n'+''.join(f'    {O}{x} fn t{i}() {{ p({k()}); }}\n' for i,x in enumerate(timpl[:3]))+'}')
    o.append('extern "C" {\n'+''.join(f'    {O}{x}\n' for x in ext)+'    fn abs(x: i32) -> i32;\n}')
    o.append('fn main() {\n    '+' '.join(f's{a}();' for a in range(0,len(st),40))+' tails(); inner(); items::all();\n    let mut i = 0; while i < %d { p(arms(i)); i += 1; }\n'%len(ar)
      +'    let f = F { '+', '.join(f'f{i}: {i%10}' for i in range(len(fields)))+' }; '+' '.join(f'p(f.f{i});' for i in range(len(fields)))+'\n    let t = T('+', '.join(str(i%10) for i in range(len(tfields)))+'); '+' '.join(f'p(t.{i});' for i in range(len(tfields)))
      +'\n    '+' '.join(f'p(E::V{i} as i32 % 10);' for i in range(len(va)))+'\n    '+' '.join(f'I::f{i}();' for i in range(len(timpl)))+' '+' '.join(f'I::t{i}();' for i in range(len(ttr)))+' p(unsafe { abs(-3) });\n}')
    open(sys.argv[sys.argv.index('--write')+1],'w').write('\n'.join(o)+'\n')
