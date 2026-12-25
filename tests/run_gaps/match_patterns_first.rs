// The type of what is matched comes from the pattern of a later arm, before the guard of the first asks for it.
#[derive(Default)]
struct P { a: u8, b: String }
struct S;
impl S { fn no(&self) -> bool { false } }
fn get<T: Default>() -> T { T::default() }
fn lent<T>() -> Option<&'static T> { None }
fn main() {
    match get() { x if x.checked_add(1u8) == Some(1) => println!("one {x}"), 5u8 => println!("5"), _ => {} }
    match get() { x if x.b.len() == 1 => println!("p {}", x.a), P { a: 1, .. } => println!("a"), P { b, .. } => println!("b {b:?}") }
    match get() { x if x.is_some() => println!("some"), Some(1u8) => println!("1"), None => println!("none"), Some(_) => {} }
    match lent() { x if x.is_some_and(|s| s.no()) => println!("yes"), Some(&S) => println!("S"), None => println!("nothing") }
    more();
}
struct G(Vec<u8>);
#[allow(dead_code)]
fn more() {
    match lent() { None => {} Some(x) if x.0.len() > 1 => println!("long"), Some(G(v)) => println!("{v:?}") }
    let f = |c: Cell| match get() { (n, x) if c.0 < n && x.a == 0 => println!("in a closure"), (0u8, P { a, .. }) => println!("{a} {}", c.0), _ => {} };
    f(Cell(0));
}
struct Cell(u8);
