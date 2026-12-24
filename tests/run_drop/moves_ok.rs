// Moves and late initialisation that the borrow checker has to accept.
#[derive(Debug, Clone)]
struct P { a: String, b: Vec<u32>, c: u8 }
enum E { A(String), B { x: Box<P>, y: u32 }, C }
fn eat(s: String) -> usize { s.len() }
fn two(p: P) -> P { let a = p.a; let q = P { a: String::new(), ..p }; eat(a); q }
fn pick(e: E) -> String {
    match e {
        E::A(s) if s.len() > 3 => s,
        E::A(s) if s.is_empty() => s,
        E::B { x, y } => { let p = *x; format!("{}{}{y}", p.a, p.b.len()) }
        E::A(_) => "short".into(),
        E::C => String::new(),
    }
}
fn late(f: bool) -> i32 { let x; if f { x = 1; } else { x = 2; } let y: i32; loop { if f { y = 3; break; } else { return 0; } } x + y }
fn lp(v: Vec<String>) -> usize {
    let mut n = 0;
    let mut cur = String::new();
    for s in v { if s.is_empty() { continue; } let t = cur; n += t.len(); cur = s; }
    let mut o = Some(cur);
    while let Some(x) = o.take() { n += eat(x); }
    n
}
fn re(m: &mut Vec<u32>) { let a = m; a.push(1); let b = &mut *a; b.push(2); a.push(3); push(a); push(a); }
fn push(m: &mut Vec<u32>) { m.push(9) }
fn clo() -> usize {
    let s = String::from("x"); let t = String::from("yy"); let mut n = 0;
    let f = move || s.len(); let mut g = || { n += t.len(); }; g(); g();
    let u = t; f() + n + u.len()
}
struct D { hp: u32, name: String }
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.name); } }
fn copied() { let d = D { hp: 5, name: "d".into() }; let c = move || println!("{}", d.hp); c(); println!("{}", d.name); }
fn never(x: Result<u32, std::convert::Infallible>) -> u32 { match x { Ok(z) => z, Err(y) => match y {} } }
fn ends(f: bool) -> u32 { let s = String::from("e"); let n; if f { n = s.len() as u32; } else { drop(s); std::process::exit(3) } n }
fn chain(f: bool) -> u32 { let z; if f && { z = 3; true } && z == 3 { return z; } let o; if !f || { o = 1; o == 2 } { 0 } else { 7 } }
fn array(a: [String; 3]) -> usize { let [x, .., y] = a; x.len() + y.len() }
fn split(a: [String; 3]) -> String { let [_, _, z] = a; let [x, y, _] = a; x + &y + &z }
union U { a: u32, b: f32 }
fn un() -> u32 { let mut u = U { b: 1.0 }; u.a = 2; let v = u; unsafe { v.a } }
fn whole(mut p: P) -> P { let a = p.a; p.a = a + "!"; p }
fn again(v: Vec<String>) -> Vec<String> { let mut v = v; for i in 0..2 { let w = v; v = w; v.push(i.to_string()); } v }
fn main() {
    copied(); println!("{} {} {}", never(Ok(4)), ends(true), chain(true));
    let l = ["a".to_string(), "bc".into(), "def".into()]; println!("{} {}", array(l.clone()), split(l));
    println!("{} {:?} {:?}", un(), whole(P { a: "w".into(), b: vec![], c: 1 }), again(vec![]));
    let p = P { a: "a".into(), b: vec![1], c: 3 };
    let q = two(p.clone()); println!("{:?} {q:?} {}", p, q.c);
    println!("{}", pick(E::B { x: Box::new(p), y: 1 }));
    println!("{} {}", pick(E::A("long".into())), late(true));
    println!("{}", lp(vec!["a".into(), "".into()]));
    let mut v = vec![]; re(&mut v); println!("{v:?} {}", clo());
    let (a, b); (a, b) = (1, 2); println!("{}", a + b); let _ = pick(E::C);
}
