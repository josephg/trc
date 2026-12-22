// Where values and temporaries are dropped: each line shows makes (m) and drops, and `|` for the end of the statement.
extern "C" { fn putchar(c: i32) -> i32; }
fn w(s: &str) { let mut i = 0; while i < s.len() { unsafe { putchar(s.as_bytes()[i] as i32); } i += 1; } }
fn num(n: i32) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + n % 10); } }
fn yes() -> bool { true }
struct D(i32);
impl Drop for D { fn drop(&mut self) { {num(self.0);w(" ")}; } }
impl D { fn v(&self)->i32{self.0} fn id(&self)->&D{self} }
struct W<'a>(&'a D); struct N<'a>{f:&'a D, n:i32}
enum O<'a>{S(&'a D),Z}
struct P{a:D,b:D}
fn mk(n:i32)->D{{w("m");num(n);w(" ")};D(n)}
fn mp(n:i32)->P{P{a:D(n),b:D(n+1)}}
fn take(_d:D){} fn two(_a:D,_b:D){} fn use2(_a:&D,_b:&D)->i32{0}
fn t<F:FnOnce()>(name:&str,f:F){{w(name);w(": ")};f();w("\n");}
fn tail()->i32{let _l=D(1);mk(2).v()}
fn args(_a:D,(_b,_):(D,D),_c:D){let _l=D(9);}
fn early(c:bool)->i32{let _l=D(1); two(mk(2), if c {return use2(&mk(3),&mk(4))} else {mk(5)}); 0}
fn main(){
 let c=yes();
 t("ctorcall",||{let _x=W(&mk(1));{w("| ")};});
 t("enumctor",||{let _x=O::S(&mk(1));{w("| ")};});
 t("structlit",||{let _x=N{f:&mk(1),n:mk(2).v()};{w("| ")};});
 t("tuple",||{let _x=(&mk(1),mk(2).v());{w("| ")};});
 t("array",||{let _x=[&mk(1),&mk(2)];{w("| ")};});
 t("block",||{let _x={let _i=D(7);&mk(1)};{w("| ")};});
 t("if",||{let _x=if c {&mk(1)} else {&mk(2)};{w("| ")};});
 t("match",||{let _x=match c {true=>&mk(1),_=>&mk(2)};{w("| ")};});
 t("field",||{let _x=&mp(1).a;{w("| ")};});
 t("fieldmove",||{let _x=mp(1).a;{w("| ")};});
 t("meth",||{let _x=&mk(1).v();{w("| ")};});
 t("paren",||{let _x=&(mk(1));{w("| ")};});
 t("reftemp",||{let _x=&&mk(1);{w("| ")};});
 t("cast",||{let _x=&mk(1) as *const D;{w("| ")};});
 t("derefamp",||{let _x=&*&mk(1);{w("| ")};});
 t("refpat",||{let ref _x=mk(1);{w("| ")};});
 t("refpat2",||{let P{ref a,..}=mp(1);{w("| ")};let _=a;});
 t("refpat3",||{let (a,ref b)=(mk(1),mk(2));{w("| ")};let _=(&a,b);});
 t("pat",||{let P{a,..}=mp(1);{w("| ")};let _=&a;});
 t("wild",||{let _=mk(1);{w("| ")};});
 t("wildplace",||{let x=mk(1);let _=x;{w("| ")};});
 t("iflet",||{if let 1=mk(1).v(){{w("then ")};}else{{w("else ")};}{w("| ")};});
 t("iflet2",||{if let 2=mk(1).v(){{w("then ")};}else{{w("else ")};}{w("| ")};});
 t("if",||{if mk(1).v()==1{{w("then ")};}{w("| ")};});
 t("elseif",||{if c&&false{}else if let 1=mk(1).v(){{w("then ")};}{w("| ")};});
 t("andand",||{let r=mk(1).v()==1&&mk(2).v()==2&&{{w("x ")};true};{w("| ");num(r as i32)};});
 t("matcht",||{let _r=match mk(1).v(){1=>{{w("arm ")};use2(&mk(2),&mk(3))}_=>0};{w("| ")};});
 t("whilelet",||{let mut i=0;while let 0..=1=mk(i).v(){{w("b ")};i+=1;}{w("| ")};});
 t("while",||{let mut i=0;while mk(i).v()<2{{w("b ")};i+=1;}{w("| ")};});
 t("tail",||{tail();});
 t("args",||{args(D(1),(D(2),D(3)),D(4));});
 t("early",||{early(true);{w("| ")};early(false);});
 t("assign",||{let mut p=mp(1);take(p.a);p.a=mk(5);p.b=mk(6);{w("| ")};});
 t("letuninit",||{let x;let _y=D(2);x=D(1);let _=&x;});
 t("base",||{let _p=P{a:mk(5),..mp(1)};{w("| ")};});
 t("base2",||{let q=mp(1);let _p=P{a:mk(5),..q};{w("| ")};});
 t("stmtorder",||{use2(&mk(1),&mk(2));{w("| ")};mk(3).id().id();{w("|")};});
 t("loopbrk",||{let _r=loop{let _a=D(1);break mk(2).v();};{w("| ")};});
 t("forrange",||{for i in mk(0).v()..mk(2).v(){{w("b");num(i);w(" ")};}{w("| ")};});
 t("guard",||{match mk(1){d if mk(2).v()==3=>{let _=&d;}d=>{{w("arm ")};let _=&d;}}{w("| ")};});
 t("exprplace",||{let x=mk(1);x;{w("| ")};});
 t("brkarg",||{loop{let _l=D(1);two(mk(2),if c{let _q=D(8);break}else{mk(3)});}{w("| ")};});
 t("tailscope",||{let _a=D(1);let _b={let _l=D(2);use2(&mk(3),if c {return}else{&_l})};});
 t("idx",||{let mut a=[D(1),D(2)];a[{{w("i ")};1}]=mk(3);{w("| ")};});
 t("mvclo",||{let p=mp(1);let f=move||{let _=&p.b;};f();{w("| ")};});
 t("clocap",||{let a=D(1);let b=D(2);let p=mp(3);let f=move||{let _=(&b,&p.b,&p.a,&a);};f();{w("| ")};});
 t("cloonce",||{let a=D(1);let b=D(2);let f=move|_c:D|{let _=&b;take(a);{w("e ")};};f(D(3));{w("| ")};});
 t("arrrep",||{let _x=[mk(1);1];let _y:[D;0]=[mk(2);0];{w("| ")};});
}
