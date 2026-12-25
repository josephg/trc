// The type of what a `match` looks at may come from the pattern of a later arm than the one whose guard or body needs it.
#[derive(Clone, Copy)]
struct S(u8);
impl S { fn big(&self) -> bool { self.0 > 3 } }
#[derive(Debug, Default, PartialEq)]
enum E { #[default] A, B(String) }
impl E { fn len(&self) -> usize { match self { E::A => 0, E::B(s) => s.len() } } }
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn make<T: Default>() -> T { T::default() }
fn pick<T>(l: Vec<T>) -> T { l.into_iter().next().unwrap() }
impl Default for S { fn default() -> S { S(4) } }
impl Default for D { fn default() -> D { D(9) } }

fn main() {
    let r = match make() { x if x.big() => 1, S(n) => n };
    println!("{r}");
    let r = match make() {
        #[cfg(any())]
        Gone => 1,
        x if x.len() > 0 => format!("long {x:?}"),
        E::B(s) | E::B(s) if s.is_empty() => s,
        E::A => "none".to_string(),
        _ => unreachable!(),
    };
    println!("{r}");
    match make() { x if x.0 == 1 => println!("one"), x if x.0 == 9 => println!("nine {}", x.0), D(_) => println!("other") }
    // The pattern that tells it leaves something open itself.
    let v = match pick(vec![Default::default()]) { Some(x) => Some(x), None::<u16> => None };
    println!("{v:?}");
    match pick(vec![(Default::default(), 1)]) { x if x.1 > 1 => {} (Some(y), _) => { let z: String = y; println!("{z}") } (None, n) => println!("no {n}") }
    let f = |x: &str| match x.parse() { Ok(n) if n > 3 => n, Ok(0u8) => 100, Ok(n) => n + 1, Err(_) => 0 };
    println!("{} {} {} {}", f("7"), f("0"), f("2"), f("x"));
    let r = match pick(vec![Default::default()]) { Some(x) if x.big() => 1, Some(S(n)) => n, None => 0 };
    println!("{r}");
    let r = match Default::default() { x => { let y: i64 = x; y + 1 } };
    println!("{r}");
}
