use std::collections::{BTreeMap,HashSet};
use proc_macro2::{TokenStream,TokenTree,Spacing};
use quote::ToTokens;
use syn::{visit::{self,Visit},*,punctuated::Punctuated,spanned::Spanned};
#[derive(Default)]
struct S{ c:BTreeMap<String,u64>, d:BTreeMap<&'static str,Vec<u32>>, idents:HashSet<String>, blk:u32, ty:u32, infn:u32, cur:Vec<F>, }
#[derive(Default,Clone)] struct F{exprs:u32,calls:u32,locals:u32,stmts:u32,maxblk:u32,base:u32}
impl S{ fn a(&mut self,k:&str,n:u64){*self.c.entry(k.to_string()).or_default()+=n} fn i(&mut self,k:&str){self.a(k,1)} fn p(&mut self,k:&'static str,v:usize){self.d.entry(k).or_default().push(v as u32)} }
const O3:&[&str]=&["<<=",">>=","...","..="];
const O2:&[&str]=&["&&","||","==","!=","<=",">=","+=","-=","*=","/=","%=","^=","&=","|=","<<",">>","->","=>","::",".."];
fn toks(ts:TokenStream,s:&mut S,lines:&mut HashSet<usize>,count:bool)->u64{
  let mut n=0; let v:Vec<TokenTree>=ts.into_iter().collect(); let mut i=0;
  while i<v.len(){
    match &v[i]{
      TokenTree::Punct(p)=>{
        if p.as_char()=='#'{ let j=if i+1<v.len() && matches!(&v[i+1],TokenTree::Punct(q) if q.as_char()=='!'){i+2}else{i+1};
          if let Some(TokenTree::Group(g))=v.get(j){ if g.stream().to_string().starts_with("doc ="){i=j+1;continue;} } }
        let mut st=String::from(p.as_char()); let mut j=i; let mut joint=p.spacing()==Spacing::Joint;
        while joint&&st.len()<3{ if let Some(TokenTree::Punct(q))=v.get(j+1){st.push(q.as_char());j+=1;joint=q.spacing()==Spacing::Joint}else{break} }
        let l=if st.len()>=3&&O3.contains(&&st[..3]){3}else if st.len()>=2&&O2.contains(&&st[..2]){2}else{1};
        if p.as_char()=='\''{ // lifetime
          if count{s.i("tok_lifetime")} lines.insert(p.span().start().line); n+=1;i+=2;continue; }
        if count{s.i("tok_punct"); s.i(&format!("p {}",&st[..l]))}
        lines.insert(p.span().start().line); n+=1;i+=l;continue; }
      TokenTree::Ident(id)=>{ n+=1; lines.insert(id.span().start().line); if count{ let t=id.to_string();
        const KW:&[&str]=&["as","break","const","continue","crate","else","enum","extern","false","fn","for","if","impl","in","let","loop","match","mod","move","mut","pub","ref","return","self","Self","static","struct","super","trait","true","type","unsafe","use","where","while","async","await","dyn"];
        if KW.contains(&t.as_str()){s.i("tok_kw")}else{s.i("tok_ident");s.a("ident_bytes",t.len() as u64);s.idents.insert(t);} } }
      TokenTree::Literal(l)=>{ n+=1; for x in l.span().start().line..=l.span().end().line{lines.insert(x);} if count{s.i("tok_lit")} }
      TokenTree::Group(g)=>{ let d=g.delimiter()!=proc_macro2::Delimiter::None;
        if d{n+=2;lines.insert(g.span_open().start().line);lines.insert(g.span_close().start().line);if count{s.a("tok_delim",2)}}
        n+=toks(g.stream(),s,lines,count); }
    } i+=1; } n }
fn is_test(a:&[Attribute])->bool{a.iter().any(|a|{let t=a.to_token_stream().to_string(); t=="# [test]"||(t.starts_with("# [cfg")&&t.contains("test"))})}
fn strip(v:&mut Vec<Item>){ v.retain(|i|{let a:&[Attribute]=match i{Item::Mod(m)=>&m.attrs,Item::Fn(m)=>&m.attrs,Item::Impl(m)=>&m.attrs,Item::Use(m)=>&m.attrs,Item::Macro(m)=>&m.attrs,_=>&[]};!is_test(a)});
  for i in v{ if let Item::Mod(m)=i{ if let Some((_,c))=&mut m.content{strip(c)} } } }
impl S{ fn func(&mut self,sig:&Signature,body:&Block,whole:TokenStream,kind:&str){
  self.i("fn");self.i(kind); self.p("params",sig.inputs.len()); if matches!(sig.inputs.first(),Some(FnArg::Receiver(_))){self.i("fn_self")}
  if sig.generics.type_params().next().is_some()||sig.inputs.iter().any(|a|a.to_token_stream().to_string().contains("impl ")){self.i("fn_generic")}
  if matches!(sig.output,ReturnType::Type(..)){self.i("fn_ret")}
  let mut l=HashSet::new(); let t=toks(whole,self,&mut l,false); self.p("fn_lines",l.len());self.p("fn_tokens",t as usize);
  let mut l=HashSet::new(); let t=toks(body.to_token_stream(),self,&mut l,false); self.a("body_tokens",t);self.a("body_lines",l.len() as u64);
  } 
  fn enter(&mut self){let b=self.blk;self.cur.push(F{base:b,..F::default()});}
  fn leave(&mut self){let f=self.cur.pop().unwrap();self.p("fn_exprs",f.exprs as usize);self.p("fn_calls",f.calls as usize);self.p("fn_locals",f.locals as usize);self.p("fn_stmts",f.stmts as usize);self.p("fn_nest",(f.maxblk) as usize);}
  fn gen(&mut self,k:&str,g:&Generics){ if g.type_params().next().is_some(){self.i(&format!("{k}_generic"))} }
}
impl<'a> Visit<'a> for S{
 fn visit_attribute(&mut self,_:&'a Attribute){}
 fn visit_item(&mut self,i:&'a Item){ if self.infn==0{self.i("items");} match i{
   Item::Const(_)=>self.i("const"),Item::Static(_)=>self.i("static"),Item::Use(_)=>self.i("use"),Item::Type(_)=>self.i("type_alias"),Item::Macro(m)=>{if m.ident.is_some(){self.i("macro_rules")}else{self.i("item_macro_call")}},
   Item::Mod(m)=>{self.i("mod"); if m.content.is_some(){self.i("mod_inline")}} Item::Trait(t)=>{self.i("trait");self.p("trait_items",t.items.len())}
   Item::Struct(s)=>{self.i("struct");self.gen("struct",&s.generics);self.p("struct_fields",s.fields.len());}
   Item::Enum(e)=>{self.i("enum");self.gen("enum",&e.generics);self.p("enum_variants",e.variants.len());for v in &e.variants{self.p("variant_fields",v.fields.len());match v.fields{Fields::Named(_)=>self.i("variant_named"),Fields::Unnamed(_)=>self.i("variant_tuple"),_=>self.i("variant_unit")}}}
   Item::Impl(m)=>{self.i(if m.trait_.is_some(){"impl_trait"}else{"impl_inherent"});self.gen("impl",&m.generics);self.p("impl_items",m.items.len());}
   _=>{}} visit::visit_item(self,i) }
 fn visit_item_fn(&mut self,f:&'a ItemFn){self.func(&f.sig,&f.block,f.to_token_stream(),"fn_free");self.enter();self.infn+=1;visit::visit_item_fn(self,f);self.infn-=1;self.leave()}
 fn visit_impl_item_fn(&mut self,f:&'a ImplItemFn){self.func(&f.sig,&f.block,f.to_token_stream(),"fn_impl");self.enter();self.infn+=1;visit::visit_impl_item_fn(self,f);self.infn-=1;self.leave()}
 fn visit_trait_item_fn(&mut self,f:&'a TraitItemFn){ if let Some(b)=&f.default{self.func(&f.sig,b,f.to_token_stream(),"fn_trait_default");self.enter();self.infn+=1;visit::visit_trait_item_fn(self,f);self.infn-=1;self.leave()}else{self.i("trait_sig");visit::visit_trait_item_fn(self,f)}}
 fn visit_block(&mut self,b:&'a Block){self.blk+=1;let k=self.blk;if let Some(f)=self.cur.last_mut(){f.maxblk=f.maxblk.max(k-f.base);} self.p("block_stmts",b.stmts.len()); visit::visit_block(self,b);self.blk-=1}
 fn visit_stmt(&mut self,s:&'a Stmt){ if let Some(f)=self.cur.last_mut(){f.stmts+=1} match s{Stmt::Local(l)=>{self.i("stmt_let"); if matches!(l.pat,Pat::Type(_)){self.i("let_typed")} if let Some(i)=&l.init{if i.diverge.is_some(){self.i("let_else")}}}Stmt::Expr(..)=>self.i("stmt_expr"),Stmt::Macro(m)=>{self.i("stmt_macro");self.mac_(&m.mac)}Stmt::Item(_)=>self.i("stmt_item")} visit::visit_stmt(self,s)}
 fn visit_pat_ident(&mut self,p:&'a PatIdent){if let Some(f)=self.cur.last_mut(){f.locals+=1}visit::visit_pat_ident(self,p)}
 fn visit_pat(&mut self,p:&'a Pat){ self.i("pats"); self.i(match p{Pat::Ident(_)=>"pat_ident",Pat::Wild(_)=>"pat_wild",Pat::Lit(_)=>"pat_lit",Pat::Or(_)=>"pat_or",Pat::Path(_)=>"pat_path",Pat::Range(_)=>"pat_range",Pat::Reference(_)=>"pat_ref",Pat::Slice(_)=>"pat_slice",Pat::Struct(_)=>"pat_struct",Pat::Tuple(_)=>"pat_tuple",Pat::TupleStruct(_)=>"pat_tstruct",Pat::Rest(_)=>"pat_rest",Pat::Type(_)=>"pat_type",_=>"pat_other"}); visit::visit_pat(self,p)}
 fn visit_type(&mut self,t:&'a Type){self.i("types"); self.i(match t{Type::Path(p)=>{if p.path.segments.iter().any(|s|!s.arguments.is_none()){"ty_path_args"}else{"ty_path"}}Type::Reference(_)=>"ty_ref",Type::Slice(_)=>"ty_slice",Type::Array(_)=>"ty_array",Type::Tuple(_)=>"ty_tuple",Type::Ptr(_)=>"ty_ptr",Type::ImplTrait(_)=>"ty_impl",Type::TraitObject(_)=>"ty_dyn",_=>"ty_other"}); visit::visit_type(self,t)}
 fn visit_path(&mut self,p:&'a Path){self.p("path_segs",p.segments.len());visit::visit_path(self,p)}
 fn visit_expr(&mut self,e:&'a Expr){ if self.infn==0{return visit::visit_expr(self,e)}
  self.i("exprs"); if let Some(f)=self.cur.last_mut(){f.exprs+=1; if matches!(e,Expr::Call(_)|Expr::MethodCall(_)){f.calls+=1}}
  let k=match e{Expr::Array(_)|Expr::Repeat(_)=>"e_array",Expr::Assign(_)=>"e_assign",Expr::Binary(b)=>{use BinOp::*;match b.op{Add(_)|Sub(_)|Mul(_)|Div(_)|Rem(_)=>"e_bin_arith",And(_)|Or(_)=>"e_bin_logic",BitXor(_)|BitAnd(_)|BitOr(_)|Shl(_)|Shr(_)=>"e_bin_bit",Eq(_)|Lt(_)|Le(_)|Ne(_)|Ge(_)|Gt(_)=>"e_bin_cmp",_=>"e_opassign"}},Expr::Unary(u)=>if matches!(u.op,UnOp::Deref(_)){"e_deref"}else{"e_unary"},
   Expr::Block(_)=>"e_block",Expr::Unsafe(_)=>"e_unsafe",Expr::Break(_)|Expr::Continue(_)=>"e_break_cont",
   Expr::Call(c)=>{self.p("call_args",c.args.len()); let ctor=matches!(&*c.func,Expr::Path(p) if p.path.segments.last().unwrap().ident.to_string().chars().next().unwrap().is_uppercase()); if ctor{"e_call_ctor"}else{"e_call_fn"}},
   Expr::MethodCall(m)=>{self.p("mcall_args",m.args.len());"e_mcall"},
   Expr::Cast(_)=>"e_cast",Expr::Closure(_)=>"e_closure",Expr::Field(_)=>"e_field",Expr::ForLoop(_)=>"e_for",Expr::While(_)=>"e_while",Expr::Loop(_)=>"e_loop",
   Expr::If(i)=>{ if i.else_branch.is_some(){self.i("if_with_else")} if matches!(&*i.cond,Expr::Let(_)){"e_if_let"}else{"e_if"}},Expr::Let(_)=>"e_let",Expr::Index(_)=>"e_index",Expr::Lit(_)=>"e_lit",Expr::Macro(m)=>{self.mac_(&m.mac);"e_macro"}
   Expr::Match(m)=>{self.p("match_arms",m.arms.len());let g=m.arms.iter().filter(|a|a.guard.is_some()).count();self.a("arm_guards",g as u64);self.a("arms",m.arms.len() as u64);"e_match"}
   Expr::Paren(_)=>"e_paren",Expr::Path(p)=>if p.path.segments.len()==1{"e_path_local"}else{"e_path_qual"},Expr::Range(_)=>"e_range",Expr::Reference(_)=>"e_ref",Expr::Return(_)=>"e_return",Expr::Struct(s)=>{self.p("structlit_fields",s.fields.len());"e_struct"}Expr::Try(_)=>"e_try",Expr::Tuple(_)=>"e_tuple",_=>"e_other"};
  self.i(k); visit::visit_expr(self,e)}
}
impl S{ fn mac_(&mut self,m:&Macro){ self.i("macros"); let mut l=HashSet::new(); let t=toks(m.tokens.clone(),self,&mut l,false); self.a("macro_tokens",t);
  if let Ok(a)=m.parse_body_with(Punctuated::<Expr,Token![,]>::parse_terminated){ self.i("macros_parsed"); for e in &a{ self.visit_expr(unsafe{std::mem::transmute::<&Expr,&'static Expr>(e)}) } } } }
fn walk(p:&std::path::Path,v:&mut Vec<std::path::PathBuf>){ for e in std::fs::read_dir(p).unwrap(){let p=e.unwrap().path(); if p.is_dir(){let n=p.file_name().unwrap().to_str().unwrap().to_string(); if n!="unicode_tables"&&n!="tests"&&n!="benches"&&n!="examples"{walk(&p,v)}}else if p.extension().map_or(false,|x|x=="rs")&&p.file_name().unwrap()!="tests.rs"{v.push(p)}}}
fn main(){ let per=std::env::var("PER").is_ok(); let mut t=S::default();
 std::thread::Builder::new().stack_size(1<<30).spawn(move||{
 for d in std::env::args().skip(1){ let mut f=vec![];walk(&std::path::Path::new(&d).join("src"),&mut f);
  let c0=t.c.clone();
  for p in f{ let Ok(src)=std::fs::read_to_string(&p) else{continue}; let Ok(mut a)=parse_file(&src) else{t.i("parse_fail");continue};
   if src.contains("@generated"){t.i("generated_skipped");continue}
   strip(&mut a.items); if a.items.is_empty(){continue}
   t.i("files"); t.a("raw_lines",src.lines().count() as u64); t.a("raw_bytes",src.len() as u64); t.a("blank_lines",src.lines().filter(|l|l.trim().is_empty()).count() as u64); t.a("comment_lines",src.lines().filter(|l|l.trim().starts_with("//")).count() as u64);
   let mut l=HashSet::new(); let n=toks(a.to_token_stream(),&mut t,&mut l,true); t.a("tokens",n);t.a("code_lines",l.len() as u64);t.p("file_code_lines",l.len());
   let sl:Vec<&str>=src.lines().collect(); let cb:usize=l.iter().filter_map(|&x|sl.get(x-1)).map(|s|s.len()+1).sum(); t.a("code_bytes",cb as u64); let ind:usize=l.iter().filter_map(|&x|sl.get(x-1)).map(|s|s.len()-s.trim_start().len()).sum(); t.a("indent_bytes",ind as u64);
   t.p("items_per_file",a.items.len());
   t.visit_file(&a); }
  if per{ let g=|k:&str|(t.c.get(k).copied().unwrap_or(0)-c0.get(k).copied().unwrap_or(0)) as f64; let kl=g("code_lines")/1000.0; let e=g("exprs"); 
   println!("{:40} code_lines={:7} tok/line={:.2} fn/k={:.1} items/k={:.1} calls/k_expr={:.0} match/k_expr={:.1}",d.rsplit('/').next().unwrap(),g("code_lines"),g("tokens")/g("code_lines"),g("fn")/kl,g("items")/kl,(g("e_call_fn")+g("e_call_ctor")+g("e_mcall"))*1000.0/e,g("e_match")*1000.0/e);}
 }
 let g=|k:&str|t.c.get(k).copied().unwrap_or(0) as f64; let kl=g("code_lines")/1000.0; let ex=g("exprs");
 println!("== totals; distinct idents {}",t.idents.len());
 for (k,v) in &t.c{ if k.starts_with("e_"){println!("{k:20} {v:9} per1000expr {:.1}",*v as f64*1000.0/ex)}else if k.starts_with("p "){}else{println!("{k:20} {v:9} per_kloc {:.2}",*v as f64/kl)} }
 println!("exprs/codeline {:.2} tokens/line {:.2} bytes/codeline {:.1}",ex/g("code_lines"),g("tokens")/g("code_lines"),g("code_bytes")/g("code_lines"));
 for (k,v) in &mut t.d{ v.sort(); let n=v.len(); let q=|p:f64|v[((n-1) as f64*p) as usize]; let m=v.iter().map(|&x|x as f64).sum::<f64>()/n as f64; println!("{k:18} n={n:7} mean={m:.2} p10={} p25={} p50={} p75={} p90={} p95={} p99={} p999={} max={}",q(0.1),q(0.25),q(0.5),q(0.75),q(0.9),q(0.95),q(0.99),q(0.999),v[n-1]); }
 // lines-weighted fn size
 let v=&t.d["fn_lines"]; let tot:u64=v.iter().map(|&x|x as u64).sum(); let mut a=0; for th in [5,10,20,50,100,200,500]{ a=v.iter().filter(|&&x|x<=th).map(|&x|x as u64).sum::<u64>(); println!("lines in fns <= {th}: {:.3}",a as f64/tot as f64);} let _=a;
 }).unwrap().join().unwrap(); }
