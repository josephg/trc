// Patterns on variables of a closure that get other values.
struct Node { v: Option<(String, u32)>, next: Option<Box<Node>> }
struct P { a: (String, u32), b: (String, u32) }
fn main() {
    let n = Node { v: Some(("a".into(), 1)), next: Some(Box::new(Node { v: None, next: Some(Box::new(Node { v: Some(("abc".into(), 5)), next: None })) })) };
    // The assignment comes behind the use.
    let f = || { let mut c = &n; let mut k = 0; loop { if let Some((s, x)) = &c.v { k = k * 10 + s.len() + *x as usize; } match &c.next { Some(b) => c = b, None => return k } } };
    println!("{}", f());
    let p = P { a: ("one".into(), 1), b: ("three".into(), 2) };
    let g = |t: bool| { let mut c = &p.a; if t { c = &p.b; } let (s, x) = c; format!("{s}{x}") };
    println!("{} {}", g(true), g(false));
    let h = || { let mut c = &p.a; let mut o = String::new(); for i in 0..3 { let (s, x) = c; o += &format!("{s}{x}{i} "); c = &p.b; } o };
    println!("{}", h());
}
